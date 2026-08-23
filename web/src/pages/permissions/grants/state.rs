use crate::{
    pages::permissions::common::state::{Tabs, pair},
    ui::Nav,
};

/// The columns of every grant matrix, in the order the server lists them.
pub(crate) const ACTIONS: [&str; 6] = [
    "read",
    "insert",
    "update",
    "delete",
    "export",
    "import",
];

#[derive(Clone, Debug, Default, serde::Deserialize)]
pub(crate) struct Selection {
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub updated: bool,
}

/// One grant or revoke, however many pairs it covers.
///
/// A single cell and a "full access to this profile" shortcut post the same
/// form; only the list of pairs differs. `return_to` is set by the
/// table-definition workspace, which edits grants without leaving its own page.
#[derive(Clone, Debug, Default, serde::Deserialize)]
pub(crate) struct ApplyForm {
    pub role: String,
    /// `grant` or `revoke`.
    pub mode: String,
    #[serde(default)]
    pub pair: Vec<String>,
    #[serde(default)]
    pub return_to: String,
}

pub(crate) struct GrantsPage {
    pub nav: Nav,
    pub tabs: Tabs,
    pub roles: Vec<RoleOption>,
    pub selected_role: String,
    /// The selected role's parent, whose grants it inherits.
    pub selected_parent: String,
    /// `structural` roles may only ever be granted read, which the matrix shows
    /// by leaving the write columns unavailable; this says why.
    pub selected_is_structural: bool,
    pub groups: Vec<ObjectGroup>,
    pub updated: bool,
}

pub(crate) struct RoleOption {
    pub name: String,
    pub parent: String,
}

/// The objects of one profile, or the wildcards that cover every profile.
pub(crate) struct ObjectGroup {
    pub title: String,
    /// The `data:*` / `journal:*` / `exchange-rates:*` group, which is the one whose
    /// shortcuts mean "everything, including what is created later".
    pub global: bool,
    pub rows: Vec<ObjectRow>,
}

pub(crate) struct ObjectRow {
    pub object: String,
    pub label: String,
    pub note: String,
    /// Whether this object covers a whole profile (or everything) rather than
    /// one table. Group shortcuts use only these, so "full access to this
    /// profile" is one wildcard grant instead of one grant per table — and it
    /// keeps covering tables added later.
    pub wildcard: bool,
    pub cells: Vec<Cell>,
}

pub(crate) struct Cell {
    pub action: String,
    /// Whether this action may be granted on this object for this role at all.
    pub allowed: bool,
    /// Held by the role itself, so revoking it here works.
    pub direct: bool,
    /// Already covered, by the parent role or by a wider object.
    pub inherited: bool,
}

impl GrantsPage {
    pub(crate) fn actions(&self) -> [&'static str; ACTIONS.len()] {
        ACTIONS
    }

    pub(crate) fn selected(&self, role: &str) -> bool {
        self.selected_role == role
    }

    /// Read on every wildcard object: the "let them look at everything" grant.
    pub(crate) fn everything_read_pairs(&self) -> Vec<String> {
        self.global_group()
            .map(|group| group.read_pairs())
            .unwrap_or_default()
    }

    /// Every action the role may hold on every wildcard object.
    pub(crate) fn everything_pairs(&self) -> Vec<String> {
        self.global_group()
            .map(|group| group.all_pairs())
            .unwrap_or_default()
    }

    /// Every grant the role holds directly, which is what "start over" revokes.
    pub(crate) fn direct_pairs(&self) -> Vec<String> {
        self.groups
            .iter()
            .flat_map(|group| group.direct_pairs())
            .collect()
    }

    pub(crate) fn has_direct(&self) -> bool {
        self.groups.iter().any(ObjectGroup::has_direct)
    }

    fn global_group(&self) -> Option<&ObjectGroup> {
        self.groups.iter().find(|group| group.global)
    }
}

impl ObjectGroup {
    /// Every action allowed on this group's wildcard objects.
    pub(crate) fn all_pairs(&self) -> Vec<String> {
        self.wildcards()
            .flat_map(|row| row.all_pairs())
            .collect()
    }

    /// Read on this group's wildcard objects.
    pub(crate) fn read_pairs(&self) -> Vec<String> {
        self.wildcards()
            .filter_map(|row| row.pair_for("read"))
            .collect()
    }

    /// Everything held directly anywhere in this group, tables included, so
    /// clearing a profile really clears it.
    pub(crate) fn direct_pairs(&self) -> Vec<String> {
        self.rows.iter().flat_map(|row| row.direct_pairs()).collect()
    }

    pub(crate) fn has_direct(&self) -> bool {
        self.rows.iter().any(ObjectRow::has_direct)
    }

    /// Whether this group has anything for its shortcuts to grant. The server
    /// gives every profile its wildcards, so this is only ever false for a
    /// group of bare tables — and a button that would post nothing is not shown
    /// rather than left to fail on submit.
    pub(crate) fn has_wildcards(&self) -> bool {
        self.wildcards().next().is_some()
    }

    fn wildcards(&self) -> impl Iterator<Item = &ObjectRow> {
        self.rows.iter().filter(|row| row.wildcard)
    }
}

impl ObjectRow {
    pub(crate) fn all_pairs(&self) -> Vec<String> {
        self.cells
            .iter()
            .filter(|cell| cell.allowed)
            .map(|cell| pair(&self.object, &cell.action))
            .collect()
    }

    pub(crate) fn direct_pairs(&self) -> Vec<String> {
        self.cells
            .iter()
            .filter(|cell| cell.direct)
            .map(|cell| pair(&self.object, &cell.action))
            .collect()
    }

    pub(crate) fn has_direct(&self) -> bool {
        self.cells.iter().any(|cell| cell.direct)
    }

    /// One cell's pair, as the same list shape every other button posts.
    pub(crate) fn one_pair(&self, action: &str) -> Vec<String> {
        vec![pair(&self.object, action)]
    }

    fn pair_for(&self, action: &str) -> Option<String> {
        self.cells
            .iter()
            .find(|cell| cell.action == action && cell.allowed)
            .map(|cell| pair(&self.object, &cell.action))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cells(allowed: &[&str], direct: &[&str]) -> Vec<Cell> {
        ACTIONS
            .iter()
            .map(|action| Cell {
                action: (*action).to_string(),
                allowed: allowed.contains(action),
                direct: direct.contains(action),
                inherited: false,
            })
            .collect()
    }

    fn group() -> ObjectGroup {
        ObjectGroup {
            title: "acme".to_string(),
            global: false,
            rows: vec![
                ObjectRow {
                    object: "data:acme/*".to_string(),
                    label: "All tables".to_string(),
                    note: String::new(),
                    wildcard: true,
                    cells: cells(&ACTIONS, &["read"]),
                },
                ObjectRow {
                    object: "exchange-rates:acme".to_string(),
                    label: "Exchange rates".to_string(),
                    note: String::new(),
                    wildcard: true,
                    cells: cells(&["read"], &[]),
                },
                ObjectRow {
                    object: "data:acme/invoices".to_string(),
                    label: "invoices".to_string(),
                    note: String::new(),
                    wildcard: false,
                    cells: cells(&ACTIONS, &["delete"]),
                },
            ],
        }
    }

    #[test]
    fn a_profile_shortcut_grants_the_wildcards_and_never_an_action_the_server_refuses() {
        let group = group();
        // The table row is covered by data:acme/*, so it is not granted again,
        // and official rates only ever offer read.
        assert_eq!(
            group.all_pairs(),
            vec![
                "data:acme/*|read",
                "data:acme/*|insert",
                "data:acme/*|update",
                "data:acme/*|delete",
                "data:acme/*|export",
                "data:acme/*|import",
                "exchange-rates:acme|read",
            ]
        );
        assert_eq!(
            group.read_pairs(),
            vec!["data:acme/*|read", "exchange-rates:acme|read"]
        );
    }

    #[test]
    fn clearing_a_profile_covers_grants_made_on_single_tables() {
        let group = group();
        assert!(group.has_direct());
        assert_eq!(
            group.direct_pairs(),
            vec!["data:acme/*|read", "data:acme/invoices|delete"]
        );
    }
}
