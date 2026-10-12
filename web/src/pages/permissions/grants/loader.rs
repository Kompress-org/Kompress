//! Builds the grant matrix: every object the selected role could be given,
//! grouped by profile, with each action marked as held, inherited, or not
//! available for this role.

use axum::http::HeaderMap;

use crate::{
    AppState,
    auth::{GrantableObject, ListGrantableObjectsRequest, ListRolePermissionsRequest, Permission},
    pages::permissions::common::{
        loader,
        state::{LoadError, Tabs},
    },
    services::authenticated_request,
    {i18n::Locale, tr},
};

use super::state::{ACTIONS, Cell, GrantsPage, ObjectGroup, ObjectRow, RoleOption, Selection};

pub(crate) async fn load_page(
    state: AppState,
    headers: &HeaderMap,
    selection: Selection,
) -> Result<GrantsPage, LoadError> {
    let mut auth = state.auth;
    let access = loader::access(&mut auth, headers).await?;
    if !access.can_manage_roles {
        return Err(LoadError::Forbidden);
    }

    let roles = loader::roles(&mut auth, headers).await?;
    let editable = loader::manageable(&roles, &access.authorization.role);

    let requested = selection.role.trim();
    let selected = if requested.is_empty() {
        editable.first().cloned()
    } else {
        match editable.iter().find(|role| role.name == requested) {
            Some(role) => Some(role.clone()),
            None => {
                return Err(LoadError::InvalidSelection(tr!(
                    Locale::from_headers(headers),
                    "perm-err-not-editable-role",
                    "role" => requested.to_string(),
                )));
            }
        }
    };
    let locale = Locale::from_headers(headers);

    let (permissions, objects) = match &selected {
        Some(role) => {
            let permissions = auth
                .list_role_permissions(
                    authenticated_request(
                        headers,
                        ListRolePermissionsRequest {
                            role: role.name.clone(),
                        },
                    )
                    .map_err(|_| LoadError::Unauthenticated)?,
                )
                .await
                .map_err(loader::status_error)?
                .into_inner();
            let objects = auth
                .list_grantable_objects(
                    authenticated_request(
                        headers,
                        ListGrantableObjectsRequest {
                            target_role: role.name.clone(),
                        },
                    )
                    .map_err(|_| LoadError::Unauthenticated)?,
                )
                .await
                .map_err(loader::status_error)?
                .into_inner()
                .objects;
            (permissions, objects)
        }
        None => Default::default(),
    };

    Ok(GrantsPage {
        nav: loader::nav(headers, &access),
        tabs: Tabs::new("grants", &access),
        roles: editable
            .into_iter()
            .map(|role| RoleOption {
                name: role.name,
                parent: role.parent,
            })
            .collect(),
        selected_role: selected
            .as_ref()
            .map(|role| role.name.clone())
            .unwrap_or_default(),
        selected_parent: selected
            .as_ref()
            .map(|role| role.parent.clone())
            .unwrap_or_default(),
        selected_is_structural: selected
            .as_ref()
            .is_some_and(|role| role.kind == "structural"),
        groups: group_objects(
            locale,
            &objects,
            &permissions.permissions,
            &permissions.effective_permissions,
        ),
        updated: selection.updated,
    })
}

/// Turns the server's flat object list into one panel per profile, keeping the
/// order it sent: the wildcards that cover everything first, then each profile
/// with its own wildcards ahead of its tables.
fn group_objects(
    locale: Locale,
    objects: &[GrantableObject],
    direct: &[Permission],
    effective: &[Permission],
) -> Vec<ObjectGroup> {
    let mut groups: Vec<ObjectGroup> = Vec::new();

    for object in objects {
        let global = object.profile.is_empty();
        let title = if global {
            tr!(locale, "grants-everything-title")
        } else {
            object.profile.clone()
        };

        let index = match groups.iter().position(|group| group.title == title) {
            Some(index) => index,
            None => {
                groups.push(ObjectGroup {
                    title,
                    global,
                    rows: Vec::new(),
                });
                groups.len() - 1
            }
        };

        let (label, note) = describe(locale, object);
        groups[index].rows.push(ObjectRow {
            wildcard: object.table.is_empty(),
            label,
            note,
            cells: ACTIONS
                .iter()
                .map(|action| {
                    let held = crate::authz::is_direct_permission(direct, &object.object, action);
                    Cell {
                        action: (*action).to_string(),
                        allowed: object
                            .allowed_actions
                            .iter()
                            .any(|allowed| allowed == action),
                        direct: held,
                        inherited: !held
                            && crate::authz::permissions_permit(effective, &object.object, action),
                    }
                })
                .collect(),
            object: object.object.clone(),
        });
    }

    groups
}

/// What each object covers, said in the terms the person granting it thinks in
/// rather than in object strings.
fn describe(locale: Locale, object: &GrantableObject) -> (String, String) {
    match object.kind.as_str() {
        "global_data" => (
            tr!(locale, "grants-label-all-tables"),
            tr!(locale, "grants-note-all-tables"),
        ),
        "global_journal" => (
            tr!(locale, "grants-label-all-journals"),
            tr!(locale, "grants-note-all-journals"),
        ),
        "global_exchange_rates" => (
            tr!(locale, "grants-label-all-rates"),
            tr!(locale, "grants-note-all-rates"),
        ),
        "profile" => (
            tr!(locale, "grants-label-all-tables"),
            tr!(locale, "grants-note-profile-tables"),
        ),
        "journal" => (
            tr!(locale, "grants-label-journal"),
            tr!(locale, "grants-note-journal"),
        ),
        "exchange_rates" => (
            tr!(locale, "grants-label-rates"),
            tr!(locale, "grants-note-rates"),
        ),
        _ => (object.table.clone(), tr!(locale, "grants-note-table")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn object(
        object: &str,
        profile: &str,
        table: &str,
        kind: &str,
        actions: &[&str],
    ) -> GrantableObject {
        GrantableObject {
            object: object.to_string(),
            profile: profile.to_string(),
            table: table.to_string(),
            kind: kind.to_string(),
            allowed_actions: actions.iter().map(|action| (*action).to_string()).collect(),
        }
    }

    fn permission(object: &str, action: &str) -> Permission {
        Permission {
            object: object.to_string(),
            action: action.to_string(),
        }
    }

    #[test]
    fn objects_group_by_profile_and_a_wildcard_grant_shows_as_inherited_on_its_tables() {
        let objects = [
            object("data:*", "", "", "global_data", &["read", "insert"]),
            object("data:acme/*", "acme", "", "profile", &["read", "insert"]),
            object(
                "data:acme/invoices",
                "acme",
                "invoices",
                "table",
                &["read", "insert"],
            ),
        ];
        let direct = [permission("data:acme/*", "read")];
        let effective = [permission("data:acme/*", "read")];

        let groups = group_objects(
            crate::i18n::Locale::default(),
            &objects,
            &direct,
            &effective,
        );
        assert_eq!(groups.len(), 2);
        assert!(groups[0].global);
        assert_eq!(groups[1].title, "acme");
        assert_eq!(groups[1].rows.len(), 2);

        let profile_row = &groups[1].rows[0];
        assert!(profile_row.wildcard);
        assert!(profile_row.cells[0].direct);

        // The table is covered by the profile wildcard, so read reads as
        // inherited rather than as something to grant again.
        let table_row = &groups[1].rows[1];
        assert!(!table_row.wildcard);
        assert!(!table_row.cells[0].direct);
        assert!(table_row.cells[0].inherited);

        // The server offered no delete for this role, so the column is closed.
        assert!(!table_row.cells[3].allowed);
    }
}
