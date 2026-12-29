//! Explicit global table ownership and additive dependencies in v5 blueprints.

use std::collections::BTreeSet;

use serde::{Deserialize, Deserializer, Serialize};

use super::{ColumnDeclaration, ParseError, TableDeclaration};
use crate::alias::{canonical_alias, canonical_table_name};
use crate::field_type::FieldType;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum SharedTable {
    Base { contract: String },
    Extend { contract: String },
}

impl SharedTable {
    pub fn contract(&self) -> &str {
        match self {
            Self::Base { contract } | Self::Extend { contract } => contract,
        }
    }

    pub fn is_extension(&self) -> bool {
        matches!(self, Self::Extend { .. })
    }
}

// Only omission selects ordinary table semantics. An explicit null is malformed.
pub(super) fn deserialize<'de, D: Deserializer<'de>>(
    input: D,
) -> Result<Option<SharedTable>, D::Error> {
    SharedTable::deserialize(input).map(Some)
}

fn valid_contract(contract: &str) -> bool {
    contract.len() <= 128
        && contract.contains('.')
        && contract.split('.').all(|segment| {
            segment.starts_with(|c: char| c.is_ascii_lowercase())
                && segment.ends_with(|c: char| c.is_ascii_alphanumeric())
                && segment.bytes().all(|c| {
                    c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'_' | b'-')
                })
        })
}

impl ColumnDeclaration {
    /// An optional single value with no additional behavior or constraints.
    pub fn is_shared_extension_column(&self) -> bool {
        use FieldType::*;
        let Some(field_type) = &self.field_type else {
            return false;
        };
        matches!(
            field_type,
            Text | Boolean
                | Numeric
                | Int
                | BigInt
                | Date
                | Instant(_)
                | RawDateTime(_)
                | Time(_)
                | Duration(_)
        ) && self == &Self::new(&self.name, field_type.clone())
    }
}

fn has_table_settings(table: &TableDeclaration) -> bool {
    table.root_table.is_some()
        || table.default_currency.is_some()
        || !table.generated_aliases.is_empty()
        || !table.indexes.is_empty()
        || !table.unique_groups.is_empty()
        || !table.row_display_columns.is_empty()
        || !table.hidden_from_forms.is_empty()
        || !table.option_aliases.is_empty()
        || !table.validations.is_empty()
        || !table.scripts.is_empty()
        || !table.carry.is_empty()
        || !table.interactions.is_empty()
        || !table.lifecycle_policy.is_default()
        || !table.qr_input_config.is_default()
        || !table.ui_helper.is_default()
}

pub(super) fn validate(tables: &[TableDeclaration]) -> Result<(), ParseError> {
    let mut names = BTreeSet::new();
    let mut contracts = BTreeSet::new();
    for table in tables {
        let Some(shared) = &table.shared else {
            continue;
        };
        let invalid =
            |reason: &str| ParseError::Invalid(format!("shared table '{}': {reason}", table.name));
        if !table.global {
            return Err(invalid("must be global"));
        }
        if table.name.is_empty()
            || table.name.trim() != table.name
            || !names.insert(canonical_table_name(&table.name))
        {
            return Err(invalid("invalid or duplicate table name"));
        }
        if !valid_contract(shared.contract()) {
            return Err(invalid(
                "expected a dotted lowercase ASCII contract such as warehouse.contacts.v1 (max 128 bytes)",
            ));
        }
        if !contracts.insert(shared.contract()) {
            return Err(invalid("duplicate contract"));
        }
        if shared.is_extension() {
            if table.create || has_table_settings(table) {
                return Err(invalid(
                    "extensions require create=false and may only declare columns",
                ));
            }
        } else if !table.create || table.columns.is_empty() || table.root_table.is_some() {
            return Err(invalid("a base must create a root table with columns"));
        }

        let mut aliases = BTreeSet::new();
        for column in &table.columns {
            let alias = canonical_alias(&column.name);
            if alias.is_empty() || !aliases.insert(alias) {
                return Err(invalid(&format!(
                    "empty or duplicate column '{}'",
                    column.name
                )));
            }
            if shared.is_extension() && !column.is_shared_extension_column() {
                return Err(invalid(&format!(
                    "extension column '{}' must be a plain optional scalar",
                    column.name
                )));
            }
        }
    }
    // A local declaration also shadows a global during link resolution.
    if !names.is_empty() {
        for table in tables {
            if table.shared.is_none() && names.contains(&canonical_table_name(table.name.trim())) {
                return Err(ParseError::Invalid(format!(
                    "table '{}' shadows a shared table",
                    table.name
                )));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::blueprint::{ParseError, tests::with_tables};
    use serde_json::Value;

    fn extension() -> Value {
        serde_json::json!({
            "name": "Contacts", "global": true, "create": false,
            "shared": { "kind": "extend", "contract": "warehouse.contacts.v1" },
            "columns": [{ "name": "KZ", "field_type": "text" }]
        })
    }

    #[test]
    fn v5_shared_roles_round_trip_without_changing_ordinary_tables() {
        let ordinary = serde_json::json!({
            "name": "Contacts", "global": true,
            "columns": [{ "name": "Name", "field_type": "text", "required": true }],
            "indexes": ["Name"], "row_display_columns": ["Name"]
        });
        let mut base = ordinary.clone();
        base["shared"] = serde_json::json!({ "kind": "base", "contract": "warehouse.contacts.v1" });
        let mut dependency = extension();
        dependency["columns"] = serde_json::json!([]);
        for table in [ordinary.clone(), base, extension(), dependency] {
            let blueprint = with_tables(serde_json::json!([table])).unwrap();
            assert_eq!(blueprint.version, 5);
            assert_eq!(serde_json::to_value(&blueprint.tables[0]).unwrap(), table);
            if let Some(shared) = &blueprint.tables[0].shared {
                assert_eq!(shared.contract(), "warehouse.contacts.v1");
                if !shared.is_extension() {
                    let owner = with_tables(serde_json::json!([ordinary])).unwrap();
                    assert_eq!(
                        blueprint.tables[0].to_request("global"),
                        owner.tables[0].to_request("global")
                    );
                }
            }
        }
    }

    #[test]
    fn shared_contracts_reject_malformed_roles_flags_and_identifiers() {
        use serde_json::json;
        for change in [
            json!({ "global": false }),
            json!({ "create": true }),
            json!({ "shared": null }),
            json!({ "shared": { "kind": "base", "contract": "warehouse.contacts.v1" } }),
            json!({ "shared": { "kind": "extend" } }),
            json!({ "shared": { "kind": "other", "contract": "warehouse.contacts.v1" } }),
            json!({ "shared": { "kind": "extend", "contract": "warehouse.contacts.v1", "extra": true } }),
        ] {
            let mut table = extension();
            table
                .as_object_mut()
                .unwrap()
                .extend(change.as_object().unwrap().clone());
            assert!(
                matches!(with_tables(json!([table])), Err(ParseError::Invalid(_))),
                "{table}"
            );
        }
        let mut child = extension();
        child["create"] = json!(true);
        child["shared"]["kind"] = json!("base");
        child["root_table"] = json!("Root");
        assert!(matches!(
            with_tables(json!([child])),
            Err(ParseError::Invalid(_))
        ));
        for contract in [
            "", " ", "a..b", "foo.", "foo.123", "foo.č", "foo.bar ", "Foo.bar", "a/b.c",
        ] {
            let mut table = extension();
            table["shared"]["contract"] = json!(contract);
            assert!(
                matches!(with_tables(json!([table])), Err(ParseError::Invalid(_))),
                "{contract}"
            );
        }
    }

    #[test]
    fn shared_identities_reject_duplicates_and_local_shadowing() {
        use serde_json::json;
        let mut other = extension();
        other["name"] = json!("Customers");
        let local = json!({ "name": "CONTACTS", "columns": [] });
        let mut duplicate = extension();
        duplicate["columns"]
            .as_array_mut()
            .unwrap()
            .push(json!({ "name": "ｋｚ", "field_type": "text" }));
        for tables in [
            json!([extension(), other]),
            json!([local, extension()]),
            json!([extension(), local]),
            json!([duplicate]),
        ] {
            assert!(matches!(with_tables(tables), Err(ParseError::Invalid(_))));
        }
    }

    #[test]
    fn shared_extensions_reject_table_settings_and_non_plain_columns() {
        use serde_json::json;
        for change in [
            json!({ "root_table": "Other" }),
            json!({ "indexes": ["KZ"] }),
            json!({ "row_display_columns": ["KZ"] }),
            json!({ "default_currency": "EUR" }),
            json!({ "hidden_from_forms": ["KZ"] }),
            json!({ "lifecycle_policy": { "owner_link_column": "KZ" } }),
        ] {
            let mut table = extension();
            table
                .as_object_mut()
                .unwrap()
                .extend(change.as_object().unwrap().clone());
            assert!(
                matches!(with_tables(json!([table])), Err(ParseError::Invalid(_))),
                "{table}"
            );
        }
        for change in [
            json!({ "required": true }),
            json!({ "unique": true }),
            json!({ "default": "x" }),
            json!({ "quantity_ledger": true }),
            json!({ "field_type": "phone" }),
            json!({ "field_type": "money" }),
            json!({ "field_type": "link(Customers)" }),
            json!({ "field_type": null, "linked_value": { "link_column": "A", "source_column": "B" } }),
        ] {
            let mut table = extension();
            table["columns"][0]
                .as_object_mut()
                .unwrap()
                .extend(change.as_object().unwrap().clone());
            assert!(
                matches!(with_tables(json!([table])), Err(ParseError::Invalid(_))),
                "{table}"
            );
        }
    }
}
