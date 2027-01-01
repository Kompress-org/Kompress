//! The words permission actions are stored and shown under.
//!
//! The contract carries [`PermissionAction`]. The policy store of the server
//! and the pages of the desktop application name the same actions by word.

use crate::proto::kompress::auth::PermissionAction;

const NAMES: [(PermissionAction, &str); 14] = [
    (PermissionAction::Manage, "manage"),
    (PermissionAction::Read, "read"),
    (PermissionAction::Insert, "insert"),
    (PermissionAction::Update, "update"),
    (PermissionAction::Delete, "delete"),
    (PermissionAction::Export, "export"),
    (PermissionAction::Import, "import"),
    (PermissionAction::CreateDelete, "create_delete"),
    (PermissionAction::DenyRead, "deny_read"),
    (PermissionAction::DenyInsert, "deny_insert"),
    (PermissionAction::DenyUpdate, "deny_update"),
    (PermissionAction::DenyDelete, "deny_delete"),
    (PermissionAction::DenyExport, "deny_export"),
    (PermissionAction::DenyImport, "deny_import"),
];

/// The word of an action, or `None` for an unspecified or unknown number.
pub fn action_name(action: i32) -> Option<&'static str> {
    NAMES
        .iter()
        .find(|(known, _)| *known as i32 == action)
        .map(|(_, name)| *name)
}

pub fn parse_action(name: &str) -> Option<PermissionAction> {
    NAMES
        .iter()
        .find(|(_, known)| *known == name)
        .map(|(action, _)| *action)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_action_of_the_contract_has_one_word() {
        let mut number = 1;
        while let Ok(action) = PermissionAction::try_from(number) {
            let name = action_name(number).expect("an action without a word");
            assert_eq!(parse_action(name), Some(action));
            number += 1;
        }
        assert_eq!(number as usize, NAMES.len() + 1);
        assert_eq!(action_name(PermissionAction::Unspecified as i32), None);
        assert_eq!(action_name(number), None);
        assert_eq!(parse_action("unspecified"), None);
    }
}
