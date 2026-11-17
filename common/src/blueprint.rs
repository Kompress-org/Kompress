//! The profile blueprint file: a profile's tables, reports, modules and
//! settings, saved so another profile can be built from them.
//!
//! The server and the clients read a blueprint with [`parse`]. It checks only
//! the file itself; whether the blueprint fits a destination is the server's
//! decision.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use crate::field_type::FieldType;
use crate::money::MoneyRounding;
use crate::proto::komp_ac::analytics::ReportDefinition;
use crate::proto::komp_ac::table_definition::LinkMode;
use crate::row_currency::RowCurrency;

pub const FORMAT: &str = "komp-ac-profile-blueprint";
/// The current, and only accepted, profile blueprint contract.
pub const VERSION: u32 = 4;
/// The largest blueprint file accepted, in bytes.
pub const MAX_SIZE: usize = 16 * 1024 * 1024;

/// Settings a module adds to a profile or a table, by name. Only the module
/// reading them knows their shape.
pub type BlueprintSettings = BTreeMap<String, Value>;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Blueprint {
    pub format: String,
    pub version: u32,
    pub source_profile: String,
    pub profile: ProfileContract,
    pub tables: Vec<TableContract>,
    pub reports: Vec<ReportContract>,
    pub modules: Vec<String>,
    pub module_tables: Vec<ModuleTableConfiguration>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ProfileContract {
    pub description: Option<String>,
    pub is_active: bool,
    #[serde(flatten, deserialize_with = "deserialize_blueprint_settings")]
    pub settings: BlueprintSettings,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct TableContract {
    pub name: String,
    pub global: bool,
    pub create: bool,
    pub root_table: Option<String>,
    pub columns_json: Value,
    pub indexes_json: Value,
    pub row_display_columns: Vec<String>,
    pub default_currency: Option<String>,
    pub columns: Vec<ColumnContract>,
    pub links: Vec<LinkContract>,
    pub projections: Vec<ProjectionContract>,
    pub conversions: Vec<ConversionContract>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ledger_postings: Vec<LedgerPostingContract>,
    pub validations: Vec<ValidationContract>,
    pub scripts: Vec<ScriptContract>,
    #[serde(flatten, deserialize_with = "deserialize_blueprint_settings")]
    pub settings: BlueprintSettings,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ColumnContract {
    pub ordinal: i32,
    pub physical_name: String,
    pub display_name: String,
    pub field_type: FieldType,
    #[serde(with = "crate::money::rounding_serde")]
    pub rounding: MoneyRounding,
    pub currency: Option<String>,
    #[serde(default)]
    pub row_currency: RowCurrency,
    pub generated_from_physical_column: Option<String>,
    pub generated_role: Option<String>,
    pub hidden_from_forms: bool,
    pub invoice_template_managed: bool,
    pub quantity_ledger: bool,
    pub boolean_ledger: i32,
    pub option_aliases: Vec<OptionAliasContract>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Ord, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OptionAliasContract {
    pub canonical_value: String,
    pub display_alias: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Ord, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LinkContract {
    pub mode: LinkMode,
    pub physical_column: String,
    pub target_global: bool,
    pub target_table: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Ord, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectionContract {
    pub output_physical_column: String,
    pub link_physical_column: String,
    pub source_physical_column: String,
    pub mode: LinkMode,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Ord, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ConversionContract {
    pub amount_physical_column: String,
    pub converted_physical_column: String,
    pub link_physical_column: String,
    pub date_physical_column: String,
}

/// A column posting into a ledger column of the table one of its links
/// points at. The target is named physically within that table.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Ord, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LedgerPostingContract {
    pub source_physical_column: String,
    pub link_physical_column: String,
    pub target_physical_column: String,
    pub date_physical_column: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ValidationContract {
    pub data_key: String,
    pub config: Value,
    pub locked: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ScriptContract {
    pub target_column: String,
    pub target_column_type: FieldType,
    pub script: String,
    pub description: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReportContract {
    pub id: Uuid,
    pub definition: ReportDefinition,
}

/// How a profile presents and processes a table a module owns.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ModuleTableConfiguration {
    pub module: String,
    pub table: String,
    pub columns: Vec<ModuleColumnConfiguration>,
    pub row_display_override: Option<Vec<String>>,
    pub validations: Vec<ValidationContract>,
    pub scripts: Vec<ScriptContract>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ModuleColumnConfiguration {
    pub physical_name: String,
    pub field_type: FieldType,
    pub alias: String,
    pub required_override: Option<bool>,
    pub hidden_from_forms: bool,
    pub option_aliases: Vec<OptionAliasContract>,
}

/// Why a file is not a blueprint this version reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParseError {
    /// Larger than [`MAX_SIZE`].
    TooLarge,
    /// Not JSON, or JSON not shaped like a blueprint. Holds the parser's detail.
    Invalid(String),
    /// Another file kind, or another blueprint version.
    Unsupported { format: String, version: u32 },
}

/// Reads a blueprint file, refusing other kinds and versions and any field
/// the contract does not have.
pub fn parse(json: &str) -> Result<Blueprint, ParseError> {
    if json.len() > MAX_SIZE {
        return Err(ParseError::TooLarge);
    }
    #[derive(Deserialize)]
    struct Header {
        format: String,
        version: u32,
    }
    let header: Header =
        serde_json::from_str(json).map_err(|error| ParseError::Invalid(error.to_string()))?;
    if header.format != FORMAT || header.version != VERSION {
        return Err(ParseError::Unsupported {
            format: header.format,
            version: header.version,
        });
    }
    let blueprint: Blueprint =
        serde_json::from_str(json).map_err(|error| ParseError::Invalid(error.to_string()))?;
    for table in &blueprint.tables {
        check_column_declarations(table)?;
    }
    Ok(blueprint)
}

/// Checks that `columns_json` declares the table's columns in the order of
/// `columns`: one declaration per column, with its name and link mode.
fn check_column_declarations(table: &TableContract) -> Result<(), ParseError> {
    #[derive(Deserialize)]
    struct Declaration {
        name: String,
        link_mode: i32,
    }
    let mismatch = || {
        ParseError::Invalid(format!(
            "table '{}': columns_json does not match columns",
            table.name
        ))
    };
    let declarations =
        Vec::<Declaration>::deserialize(&table.columns_json).map_err(|_| mismatch())?;
    if declarations.len() != table.columns.len() {
        return Err(mismatch());
    }
    for (declaration, column) in declarations.iter().zip(&table.columns) {
        let mode = table
            .links
            .iter()
            .find(|link| link.physical_column == column.physical_name)
            .map_or(LinkMode::Lookup, |link| link.mode);
        if declaration.name != column.display_name
            || LinkMode::try_from(declaration.link_mode).ok() != Some(mode)
        {
            return Err(mismatch());
        }
    }
    Ok(())
}

/// Reads flattened settings, refusing a name given twice.
pub fn deserialize_blueprint_settings<'de, D>(deserializer: D) -> Result<BlueprintSettings, D::Error>
where
    D: serde::Deserializer<'de>,
{
    struct SettingsVisitor;
    impl<'de> serde::de::Visitor<'de> for SettingsVisitor {
        type Value = BlueprintSettings;

        fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            formatter.write_str("unique blueprint setting fields")
        }

        fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
        where
            A: serde::de::MapAccess<'de>,
        {
            let mut settings = BlueprintSettings::new();
            while let Some((key, value)) = map.next_entry::<String, Value>()? {
                if settings.insert(key.clone(), value).is_some() {
                    return Err(serde::de::Error::custom(format!(
                        "duplicate blueprint setting '{key}'"
                    )));
                }
            }
            Ok(settings)
        }
    }
    deserializer.deserialize_map(SettingsVisitor)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn minimal() -> Value {
        serde_json::json!({
            "format": FORMAT,
            "version": VERSION,
            "source_profile": "dev",
            "profile": { "description": null, "is_active": true },
            "tables": [],
            "reports": [],
            "modules": [],
            "module_tables": [],
        })
    }

    #[test]
    fn a_blueprint_round_trips() {
        let blueprint = parse(&minimal().to_string()).unwrap();
        assert_eq!(serde_json::to_value(&blueprint).unwrap(), minimal());
    }

    #[test]
    fn a_real_export_round_trips() {
        let json = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../profile_export1/company_lookup_demo/company_lookup_demo3.komp-ac-profile.json"
        ));
        let blueprint = parse(json).unwrap();
        assert_eq!(parse(&serde_json::to_string(&blueprint).unwrap()).unwrap(), blueprint);
    }

    #[test]
    fn other_kinds_and_versions_are_refused() {
        let mut older = minimal();
        older["version"] = (VERSION - 1).into();
        assert_eq!(
            parse(&older.to_string()),
            Err(ParseError::Unsupported { format: FORMAT.into(), version: VERSION - 1 })
        );
        let mut other = minimal();
        other["format"] = "something-else".into();
        assert!(matches!(parse(&other.to_string()), Err(ParseError::Unsupported { .. })));
        assert!(matches!(parse("{}"), Err(ParseError::Invalid(_))));
        assert!(matches!(parse("not json"), Err(ParseError::Invalid(_))));
    }

    #[test]
    fn unknown_fields_are_refused() {
        let mut extra = minimal();
        extra["extra"] = true.into();
        assert!(matches!(parse(&extra.to_string()), Err(ParseError::Invalid(_))));
        let mut link = minimal();
        link["tables"] = serde_json::json!([{
            "name": "orders", "global": false, "create": true, "root_table": null,
            "columns_json": [], "indexes_json": [], "row_display_columns": [],
            "default_currency": null, "columns": [], "projections": [], "conversions": [],
            "validations": [], "scripts": [],
            "links": [{ "mode": "Lookup", "physical_column": "1", "target_global": false,
                "target_table": "customers", "extra": 1 }],
        }]);
        assert!(matches!(parse(&link.to_string()), Err(ParseError::Invalid(_))));
    }

    #[test]
    fn a_setting_given_twice_is_refused() {
        let json = minimal().to_string().replacen(
            "\"is_active\":true",
            "\"is_active\":true,\"accounting\":1,\"accounting\":2",
            1,
        );
        let Err(ParseError::Invalid(detail)) = parse(&json) else {
            panic!("a duplicate setting was read");
        };
        assert!(detail.contains("duplicate blueprint setting 'accounting'"), "{detail}");
    }

    #[test]
    fn column_declarations_must_match_columns() {
        let table = |declarations: Value| {
            let mut blueprint = minimal();
            blueprint["tables"] = serde_json::json!([{
                "name": "orders", "global": false, "create": true, "root_table": null,
                "columns_json": declarations, "indexes_json": [], "row_display_columns": [],
                "default_currency": null, "projections": [], "conversions": [],
                "validations": [], "scripts": [],
                "columns": [{
                    "ordinal": 1, "physical_name": "1", "display_name": "Customer",
                    "field_type": "link(customers)", "rounding": "none", "currency": null,
                    "generated_from_physical_column": null, "generated_role": null,
                    "hidden_from_forms": false, "invoice_template_managed": false,
                    "quantity_ledger": false, "boolean_ledger": 0, "option_aliases": [],
                }],
                "links": [{ "mode": "Copied", "physical_column": "1", "target_global": false,
                    "target_table": "customers" }],
            }]);
            parse(&blueprint.to_string())
        };
        let declaration = |name: &str, link_mode: Value| {
            serde_json::json!({ "name": name, "link_mode": link_mode })
        };
        assert!(table(serde_json::json!([declaration("Customer", 1.into())])).is_ok());
        for declarations in [
            serde_json::json!([]),
            serde_json::json!([declaration("Customer", 1.into()), declaration("Customer", 1.into())]),
            serde_json::json!([declaration("Client", 1.into())]),
            serde_json::json!([declaration("Customer", 0.into())]),
            serde_json::json!([declaration("Customer", 7.into())]),
            serde_json::json!([declaration("Customer", Value::Null)]),
        ] {
            let Err(ParseError::Invalid(detail)) = table(declarations.clone()) else {
                panic!("{declarations} was read");
            };
            assert!(detail.contains("columns_json does not match columns"), "{detail}");
        }
    }

    #[test]
    fn oversized_files_are_refused() {
        assert_eq!(parse(&" ".repeat(MAX_SIZE + 1)), Err(ParseError::TooLarge));
    }

    #[test]
    fn projections_round_trip_with_their_mode() {
        let value = serde_json::json!({
            "output_physical_column": "3", "link_physical_column": "2", "source_physical_column": "1",
            "mode": "Copied",
        });
        let projection: ProjectionContract = serde_json::from_value(value.clone()).unwrap();
        assert_eq!(serde_json::to_value(projection).unwrap(), value);
    }
}
