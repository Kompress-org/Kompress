use crate::{i18n::Locale, tr};

/// Why a permissions page could not be shown.
pub(crate) enum LoadError {
    Unauthenticated,
    Forbidden,
    InvalidSelection(String),
    Backend(String),
}

/// The section switcher every permissions page carries.
///
/// The three sections answer three different questions — what roles exist, who
/// holds them, and what a role may do — and each is reachable only if the
/// signed-in role manages the area behind it.
#[derive(Clone, Debug)]
pub(crate) struct Tabs {
    /// `"roles"`, `"users"`, or `"grants"`.
    pub active: &'static str,
    pub can_manage_roles: bool,
    pub can_manage_users: bool,
}

impl Tabs {
    pub(crate) fn new(active: &'static str, access: &super::loader::Access) -> Self {
        Self {
            active,
            can_manage_roles: access.can_manage_roles,
            can_manage_users: access.can_manage_users,
        }
    }

    pub(crate) fn is(&self, section: &str) -> bool {
        self.active == section
    }
}

/// One `object|action` pair as it travels through a form.
///
/// Every bulk shortcut posts a list of these, so a button that grants read on
/// three objects and a button that grants one action on one table are the same
/// request with a different list, and the page never has to encode "all" as a
/// rule the server would have to re-derive.
pub(crate) fn pair(object: &str, action: &str) -> String {
    format!("{object}|{action}")
}

/// Splits the pairs a form posted, rejecting anything not shaped like one.
pub(crate) fn parse_pairs(locale: Locale, raw: &[String]) -> Result<Vec<(String, String)>, String> {
    if raw.is_empty() {
        return Err(tr!(locale, "perm-err-nothing-to-change"));
    }
    raw.iter()
        .map(|value| {
            value
                .split_once('|')
                .filter(|(object, action)| !object.is_empty() && !action.is_empty())
                .map(|(object, action)| (object.to_string(), action.to_string()))
                .ok_or_else(|| {
                    tr!(
                        locale,
                        "perm-err-bad-pair",
                        "value" => value.clone(),
                    )
                })
        })
        .collect()
}

/// Where a mutation should send the browser afterwards.
///
/// Grants are edited from the permissions page and from the table-definition
/// workspace, so the form says where it came from. Only a path on this site is
/// accepted, which keeps the field from being turned into an open redirect.
pub(crate) fn return_path(requested: &str, fallback: String) -> String {
    let requested = requested.trim();
    if requested.starts_with('/') && !requested.starts_with("//") {
        requested.to_string()
    } else {
        fallback
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pairs_survive_a_round_trip_and_malformed_ones_are_refused() {
        let encoded = vec![pair("data:acme/*", "read"), pair("journal:*", "insert")];
        assert_eq!(
            parse_pairs(Locale::default(), &encoded).unwrap(),
            vec![
                ("data:acme/*".to_string(), "read".to_string()),
                ("journal:*".to_string(), "insert".to_string()),
            ]
        );

        assert!(parse_pairs(Locale::default(), &[]).is_err());
        assert!(parse_pairs(Locale::default(), &["data:acme/*".to_string()]).is_err());
        assert!(parse_pairs(Locale::default(), &["|read".to_string()]).is_err());
    }

    #[test]
    fn a_return_path_may_only_point_back_at_this_site() {
        let fallback = || "/permissions/grants".to_string();
        assert_eq!(
            return_path("/admin/table-definition", fallback()),
            "/admin/table-definition"
        );
        assert_eq!(
            return_path("https://elsewhere.example", fallback()),
            "/permissions/grants"
        );
        assert_eq!(
            return_path("//elsewhere.example", fallback()),
            "/permissions/grants"
        );
        assert_eq!(return_path("", fallback()), "/permissions/grants");
    }
}
