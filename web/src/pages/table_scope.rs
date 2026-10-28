//! Which tables a scope holds, decided in one place for every page that asks.
//!
//! Three pages used to answer this for themselves — the admin panel from the
//! table catalog, the table-definition workspace and the Add-table builder from
//! the profile tree — and they did not agree. The tree lists a global table
//! under every profile, so a deployment whose tree has no profiles in it (or a
//! profile the tree does not repeat them under) hid every global table from the
//! two pages that read it, while the admin panel still listed them. Picking one
//! there and acting on it then landed on "No table chosen", because the page
//! being asked to act could not see the table the panel had just offered.
//!
//! So the global scope is the catalog's answer and nothing else, and a
//! profile's own tables are the tree's. Neither is derived from the other.

use crate::definitions::table_definition::ManagedTableKind;
use crate::definitions::table_definition::profile_tree_response::{Profile, Table};

pub(crate) fn table_kind(value: i32) -> Result<ManagedTableKind, String> {
    match ManagedTableKind::try_from(value) {
        Ok(
            kind @ (ManagedTableKind::Dynamic
            | ManagedTableKind::SystemEditable
            | ManagedTableKind::SystemLocked),
        ) => Ok(kind),
        _ => Err(format!("Invalid managed table kind: {value}")),
    }
}

/// The tables of the global scope: the catalog for `profile_name: None`, which
/// is every shared table in the deployment, whether or not any profile exists
/// to repeat it.
pub(crate) fn global_tables(catalog: &[Table]) -> Vec<Table> {
    // The catalog for the global scope reports shared tables only, but the
    // filter is what makes that a property of this function rather than of the
    // call that happened to fill `catalog`.
    catalog
        .iter()
        .filter(|table| table.global)
        .cloned()
        .collect()
}

/// The tables a profile owns. Global tables are shared by every profile and
/// are browsed under the global scope, so they are not a profile's own.
pub(crate) fn profile_owned_tables(profiles: &[Profile], profile_name: &str) -> Vec<Table> {
    profiles
        .iter()
        .find(|profile| profile.name == profile_name)
        .map(|profile| {
            profile
                .tables
                .iter()
                .filter(|table| !table.global)
                .cloned()
                .collect()
        })
        .unwrap_or_default()
}

/// Everything a table in `profile_name` may point a link at: the profile's own
/// tables and the shared ones.
///
/// A profile that does not exist yet still gets the shared tables — they are
/// there to be linked to before the profile holding the new table is created.
pub(crate) fn linkable_tables(
    profiles: &[Profile],
    catalog: &[Table],
    profile_name: &str,
) -> Vec<Table> {
    let mut tables = profile_owned_tables(profiles, profile_name);
    for global in global_tables(catalog) {
        if !tables.iter().any(|table| table.name == global.name) {
            tables.push(global);
        }
    }
    tables
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// What this deployment's server happens to call the shared profile; the
    /// tables carry it, and nothing here composes it.
    const SHARED_PROFILE: &str = "global";

    pub(crate) fn table(name: &str, global: bool) -> Table {
        Table {
            id: 0,
            name: name.to_string(),
            depends_on: Vec::new(),
            row_display_columns: Vec::new(),
            table_kind: ManagedTableKind::Dynamic.into(),
            global,
            profile_name: if global {
                SHARED_PROFILE.to_string()
            } else {
                "test_profile".to_string()
            },
        }
    }

    fn profile(name: &str, tables: Vec<Table>) -> Profile {
        Profile {
            name: name.to_string(),
            tables,
        }
    }

    /// The regression: the admin panel reads the global scope from the catalog,
    /// so every other page has to see the same tables there — including when
    /// the profile tree the other pages used to read has no profiles in it at
    /// all, which left the global scope looking empty and cleared the selection
    /// the panel had just made.
    #[test]
    fn the_global_scope_is_the_catalog_even_with_no_profiles_in_the_tree() {
        let catalog = vec![table("currencies", true), table("countries", true)];

        assert_eq!(
            global_tables(&catalog)
                .iter()
                .map(|table| table.name.as_str())
                .collect::<Vec<_>>(),
            ["currencies", "countries"]
        );
        // And a profile-shaped question about an empty tree is empty, rather
        // than falling back to some other profile's tables.
        assert!(profile_owned_tables(&[], "billing").is_empty());
    }

    #[test]
    fn a_profile_owns_its_own_tables_and_not_another_profiles() {
        let profiles = vec![
            profile(
                "billing",
                vec![table("invoice", false), table("currencies", true)],
            ),
            profile("payroll", vec![table("employee", false)]),
        ];

        assert_eq!(
            profile_owned_tables(&profiles, "billing")
                .iter()
                .map(|table| table.name.as_str())
                .collect::<Vec<_>>(),
            ["invoice"],
            "a global table is browsed under the global scope"
        );
        assert!(profile_owned_tables(&profiles, "unknown").is_empty());
    }

    /// A link may point at a shared table, so the two lists are joined here —
    /// once, without repeating a table the tree already listed under the
    /// profile.
    #[test]
    fn link_targets_are_the_profiles_own_tables_and_the_shared_ones() {
        let profiles = vec![profile(
            "billing",
            vec![table("invoice", false), table("currencies", true)],
        )];
        let catalog = vec![table("currencies", true), table("countries", true)];

        let names = |tables: Vec<Table>| {
            tables
                .iter()
                .map(|table| table.name.clone())
                .collect::<Vec<_>>()
        };

        assert_eq!(
            names(linkable_tables(&profiles, &catalog, "billing")),
            ["invoice", "currencies", "countries"]
        );
        // A profile that does not exist yet can still link to the shared ones.
        assert_eq!(
            names(linkable_tables(&profiles, &catalog, "")),
            ["currencies", "countries"]
        );
    }
}
