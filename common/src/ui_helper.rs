//! Per-table client-side UI helper configuration shared by the server,
//! blueprints, and clients.
//!
//! `{}` deserializes as empty (no extra data-menu items). The server stores
//! and advertises this configuration; clients render it in the record page's
//! Data Menu / bottom-right corner strip.

use crate::alias::canonical_alias;
use crate::proto::kompress::table_definition as proto;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// One item a table's Data Menu displays alongside the active record.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum UiHelperDataMenuItem {
    /// Display `source_column` from the row linked by `link_column` on this table.
    LinkedColumn {
        link_column: String,
        source_column: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
    },
    /// Display `column` from this table itself (useful for hidden or far-away columns).
    Column {
        column: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
    },
}

/// Per-table UI helper configuration stored on `table_definitions.ui_helper`
/// and declared in profile blueprints under `ui_helper`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TableUiHelperConfig {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub data_menu: Vec<UiHelperDataMenuItem>,
}

fn clean_opt(value: Option<String>) -> Option<String> {
    value.and_then(|raw| {
        let trimmed = raw.trim();
        (!trimmed.is_empty()).then(|| trimmed.to_owned())
    })
}

impl TableUiHelperConfig {
    pub fn is_default(&self) -> bool {
        self.data_menu.is_empty()
    }

    /// Trims identifiers and optional labels while preserving item count and
    /// declaration order so `validate_invariants` can still detect duplicates.
    pub fn normalized(&self) -> Self {
        let data_menu = self
            .data_menu
            .iter()
            .map(|item| match item {
                UiHelperDataMenuItem::LinkedColumn {
                    link_column,
                    source_column,
                    label,
                } => UiHelperDataMenuItem::LinkedColumn {
                    link_column: link_column.trim().to_owned(),
                    source_column: source_column.trim().to_owned(),
                    label: clean_opt(label.clone()),
                },
                UiHelperDataMenuItem::Column { column, label } => UiHelperDataMenuItem::Column {
                    column: column.trim().to_owned(),
                    label: clean_opt(label.clone()),
                },
            })
            .collect();
        Self { data_menu }
    }

    /// Compares two configs treating column references canonically (matching
    /// server alias resolution) while preserving order and explicit labels.
    pub fn canonical_eq(&self, other: &Self) -> bool {
        if self.data_menu.len() != other.data_menu.len() {
            return false;
        }
        self.data_menu
            .iter()
            .zip(&other.data_menu)
            .all(|(left, right)| match (left, right) {
                (
                    UiHelperDataMenuItem::LinkedColumn {
                        link_column: l_link,
                        source_column: l_src,
                        label: l_label,
                    },
                    UiHelperDataMenuItem::LinkedColumn {
                        link_column: r_link,
                        source_column: r_src,
                        label: r_label,
                    },
                ) => {
                    canonical_alias(l_link) == canonical_alias(r_link)
                        && canonical_alias(l_src) == canonical_alias(r_src)
                        && clean_opt(l_label.clone()) == clean_opt(r_label.clone())
                }
                (
                    UiHelperDataMenuItem::Column {
                        column: l_col,
                        label: l_label,
                    },
                    UiHelperDataMenuItem::Column {
                        column: r_col,
                        label: r_label,
                    },
                ) => {
                    canonical_alias(l_col) == canonical_alias(r_col)
                        && clean_opt(l_label.clone()) == clean_opt(r_label.clone())
                }
                _ => false,
            })
    }

    /// Validates structural invariants independent of table schema.
    pub fn validate_invariants(&self) -> Result<(), String> {
        let mut seen = HashSet::new();
        for item in &self.data_menu {
            match item {
                UiHelperDataMenuItem::LinkedColumn {
                    link_column,
                    source_column,
                    ..
                } => {
                    let link = link_column.trim();
                    let source = source_column.trim();
                    if link.is_empty() || source.is_empty() {
                        return Err(
                            "ui_helper linked_column requires non-empty link_column and source_column"
                                .to_owned(),
                        );
                    }
                    if !seen.insert((
                        "linked_column",
                        canonical_alias(link),
                        canonical_alias(source),
                    )) {
                        return Err(format!(
                            "duplicate ui_helper entry for {link}.{source}"
                        ));
                    }
                }
                UiHelperDataMenuItem::Column { column, .. } => {
                    let col = column.trim();
                    if col.is_empty() {
                        return Err("ui_helper column requires a non-empty column name".to_owned());
                    }
                    if !seen.insert(("column", canonical_alias(col), String::new())) {
                        return Err(format!("duplicate ui_helper entry for {col}"));
                    }
                }
            }
        }
        Ok(())
    }

    pub fn to_proto(&self) -> proto::TableUiHelperConfig {
        proto::TableUiHelperConfig {
            data_menu: self
                .data_menu
                .iter()
                .map(|item| match item {
                    UiHelperDataMenuItem::LinkedColumn {
                        link_column,
                        source_column,
                        label,
                    } => proto::UiHelperDataMenuItem {
                        kind: proto::UiHelperDataMenuItemKind::LinkedColumn as i32,
                        link_column: link_column.clone(),
                        source_column: source_column.clone(),
                        column: String::new(),
                        label: label.clone().unwrap_or_default(),
                    },
                    UiHelperDataMenuItem::Column { column, label } => {
                        proto::UiHelperDataMenuItem {
                            kind: proto::UiHelperDataMenuItemKind::Column as i32,
                            link_column: String::new(),
                            source_column: String::new(),
                            column: column.clone(),
                            label: label.clone().unwrap_or_default(),
                        }
                    }
                })
                .collect(),
        }
    }

    pub fn from_proto(value: proto::TableUiHelperConfig) -> Result<Self, String> {
        let mut data_menu = Vec::with_capacity(value.data_menu.len());
        for item in value.data_menu {
            let label = clean_opt(Some(item.label));
            match proto::UiHelperDataMenuItemKind::try_from(item.kind) {
                Ok(proto::UiHelperDataMenuItemKind::LinkedColumn) => data_menu.push(UiHelperDataMenuItem::LinkedColumn {
                    link_column: item.link_column,
                    source_column: item.source_column,
                    label,
                }),
                Ok(proto::UiHelperDataMenuItemKind::Column) => data_menu.push(UiHelperDataMenuItem::Column {
                    column: item.column,
                    label,
                }),
                Ok(proto::UiHelperDataMenuItemKind::Unspecified) | Err(_) => {
                    return Err(format!("unknown ui_helper data_menu kind {}", item.kind));
                }
            }
        }
        let config = Self { data_menu };
        config.validate_invariants()?;
        Ok(config.normalized())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_json_is_default() {
        let parsed: TableUiHelperConfig = serde_json::from_str("{}").unwrap();
        assert!(parsed.is_default());
    }

    #[test]
    fn round_trips_json_and_proto() {
        let config = TableUiHelperConfig {
            data_menu: vec![
                UiHelperDataMenuItem::LinkedColumn {
                    link_column: "C.Karty".into(),
                    source_column: "Datum".into(),
                    label: Some("Dátum karty".into()),
                },
                UiHelperDataMenuItem::Column {
                    column: "Stav".into(),
                    label: None,
                },
            ],
        };
        config.validate_invariants().unwrap();
        let json = serde_json::to_string(&config).unwrap();
        let reparsed: TableUiHelperConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(reparsed, config);
        assert_eq!(
            TableUiHelperConfig::from_proto(config.to_proto()).unwrap(),
            config
        );
    }

    #[test]
    fn rejects_empty_or_duplicate_items() {
        let empty = TableUiHelperConfig {
            data_menu: vec![UiHelperDataMenuItem::LinkedColumn {
                link_column: "C.Karty".into(),
                source_column: "  ".into(),
                label: None,
            }],
        };
        assert!(empty.validate_invariants().is_err());

        let dup = TableUiHelperConfig {
            data_menu: vec![
                UiHelperDataMenuItem::LinkedColumn {
                    link_column: "C.Karty".into(),
                    source_column: "Datum".into(),
                    label: None,
                },
                UiHelperDataMenuItem::LinkedColumn {
                    link_column: "c.karty".into(),
                    source_column: "datum".into(),
                    label: Some("Other".into()),
                },
            ],
        };
        assert!(dup.normalized().validate_invariants().is_err());

        let upper = TableUiHelperConfig {
            data_menu: vec![UiHelperDataMenuItem::LinkedColumn {
                link_column: "C.Karty".into(),
                source_column: "Datum".into(),
                label: Some("Dátum karty".into()),
            }],
        };
        let lower = TableUiHelperConfig {
            data_menu: vec![UiHelperDataMenuItem::LinkedColumn {
                link_column: " c.karty ".into(),
                source_column: " datum ".into(),
                label: Some(" Dátum karty ".into()),
            }],
        };
        assert!(upper.canonical_eq(&lower));
    }
}
