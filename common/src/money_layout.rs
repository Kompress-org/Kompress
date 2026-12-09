//! Where the currency of a table's money columns is shown.
//!
//! Every amount is shown with one currency field above it. Clients ask this
//! module which field that is and which amounts sit under it, so none of them
//! works it out on its own.

use std::collections::{HashMap, HashSet};

use crate::field_type::FieldType;
use crate::proto::kompress::common::CurrencyFill;
use crate::proto::kompress::table_structure::TableColumn;

pub fn is_editable_currency(column: &TableColumn) -> bool {
    !column.read_only
        && FieldType::parse(&column.field_type).is_ok_and(|field_type| field_type.is_currency())
        && matches!(
            CurrencyFill::try_from(column.currency_fill),
            Ok(CurrencyFill::Unspecified | CurrencyFill::Manual | CurrencyFill::DefaultFromSource)
        )
}

/// The currency field shown above a group of amounts.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CurrencyField {
    /// Fixed in the column definition. No column holds it, so it is only shown.
    Fixed { code: String },
    /// A column of the row.
    Column { name: String, editable: bool },
    /// The currency of the row the source link points at. The server sends it
    /// with each row under `name`; no column holds it, so it is only shown.
    Source { name: String },
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct MoneyGroup {
    pub currency: CurrencyField,
    /// In column order; the currency field goes above the first.
    pub amounts: Vec<String>,
    /// The link deciding the currency. Shown first, because the currency stays
    /// empty until it is chosen.
    pub source_link: Option<String>,
    pub fill: CurrencyFill,
}

/// The groups of a table's money columns, in the order they first appear.
pub fn money_groups(columns: &[TableColumn]) -> Vec<MoneyGroup> {
    let mut groups: Vec<MoneyGroup> = Vec::new();
    let mut group_of: HashMap<(bool, &str), usize> = HashMap::new();
    for column in columns {
        let per_row = !column.currency_column.is_empty();
        let key = if per_row {
            column.currency_column.as_str()
        } else {
            column.currency.as_str()
        };
        if key.is_empty() {
            continue;
        }
        let index = *group_of.entry((per_row, key)).or_insert_with(|| {
            // An amount always in its source's currency says so itself.
            if per_row && column.currency_fill == CurrencyFill::LockedToSource as i32 {
                groups.push(MoneyGroup {
                    currency: CurrencyField::Source {
                        name: key.to_string(),
                    },
                    amounts: Vec::new(),
                    fill: CurrencyFill::LockedToSource,
                    source_link: Some(column.currency_source_link.clone())
                        .filter(|link| !link.is_empty()),
                });
                return groups.len() - 1;
            }
            let source = columns
                .iter()
                .find(|candidate| per_row && candidate.name == key);
            let fill = source
                .and_then(|source| CurrencyFill::try_from(source.currency_fill).ok())
                .unwrap_or(CurrencyFill::Unspecified);
            groups.push(MoneyGroup {
                currency: if per_row {
                    CurrencyField::Column {
                        name: key.to_string(),
                        editable: matches!(
                            fill,
                            CurrencyFill::Manual | CurrencyFill::DefaultFromSource
                        ),
                    }
                } else {
                    CurrencyField::Fixed {
                        code: key.to_string(),
                    }
                },
                amounts: Vec::new(),
                fill,
                source_link: source
                    .map(|source| source.currency_source_link.clone())
                    .filter(|link| !link.is_empty()),
            });
            groups.len() - 1
        });
        groups[index].amounts.push(column.name.clone());
    }
    // A currency column no amount uses, such as the currency a customer is
    // billed in, is still chosen the same way.
    for column in columns {
        let fill = CurrencyFill::try_from(column.currency_fill).unwrap_or(CurrencyFill::Unspecified);
        if !column.currency_column.is_empty()
            || fill == CurrencyFill::Unspecified
            || group_of.contains_key(&(true, column.name.as_str())) {
            continue;
        }
        groups.push(MoneyGroup {
            currency: CurrencyField::Column {
                name: column.name.clone(),
                editable: matches!(fill, CurrencyFill::Manual | CurrencyFill::DefaultFromSource),
            },
            amounts: Vec::new(),
            fill,
            source_link: Some(column.currency_source_link.clone()).filter(|link| !link.is_empty()),
        });
    }
    groups
}

/// A position in a table's fields once currencies are placed.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum LaidOutField {
    Column(String),
    FixedCurrency(String),
    /// The read-only currency of a source, by the name a row carries it under.
    SourceCurrency(String),
}

/// `columns` with each group's source link, then its currency, moved directly
/// above the group's first amount.
pub fn lay_out_fields(columns: &[String], groups: &[MoneyGroup]) -> Vec<LaidOutField> {
    let mut moved = HashSet::new();
    for group in groups {
        if !columns.iter().any(|column| group.amounts.first() == Some(column)) {
            continue;
        }
        if let CurrencyField::Column { name, .. } = &group.currency {
            moved.insert(name.as_str());
        }
        if let Some(link) = &group.source_link {
            moved.insert(link.as_str());
        }
    }
    let mut fields = Vec::with_capacity(columns.len() + groups.len());
    let mut placed_links = HashSet::new();
    for column in columns {
        for group in groups {
            if group.amounts.first() != Some(column) {
                continue;
            }
            if let Some(link) = group
                .source_link
                .as_ref()
                .filter(|link| columns.contains(link) && placed_links.insert(link.as_str()))
            {
                fields.push(LaidOutField::Column(link.clone()));
            }
            match &group.currency {
                CurrencyField::Fixed { code } => {
                    fields.push(LaidOutField::FixedCurrency(code.clone()));
                }
                CurrencyField::Column { name, .. } if columns.contains(name) => {
                    fields.push(LaidOutField::Column(name.clone()));
                }
                CurrencyField::Column { .. } => {}
                CurrencyField::Source { name } => {
                    fields.push(LaidOutField::SourceCurrency(name.clone()));
                }
            }
        }
        if !moved.contains(column.as_str()) {
            fields.push(LaidOutField::Column(column.clone()));
        }
    }
    fields
}

/// The currency of a money column in a row, given the row's values by column
/// name. Empty when the row has none yet.
pub fn row_currency<'a>(column: &'a TableColumn, row: impl Fn(&str) -> Option<&'a str>) -> &'a str {
    if column.currency_column.is_empty() {
        &column.currency
    } else {
        row(&column.currency_column).unwrap_or("")
    }
}

/// What a row's currency becomes once its source link points somewhere else.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct FollowedCurrency {
    /// The value of the currency field.
    pub currency: String,
    /// The currency the row's amounts were entered in. It outlives an empty
    /// field, so an account being retyped does not lose track of it.
    pub paired: String,
    /// The amounts belonged to another currency, so they cannot stay.
    pub clear_amounts: bool,
    pub notice: Option<String>,
}

/// `paired` is the currency the amounts are in now. `resolved` is the source's
/// currency, or nothing while `link` names no source, such as a half-typed
/// account.
pub fn follow_source(fill: CurrencyFill, current: &str, amounts_held: bool, paired: &str, link: &str, resolved: Option<&str>) -> FollowedCurrency {
    if fill != CurrencyFill::LockedToSource {
        let source = resolved.filter(|currency| !currency.is_empty() && !link.trim().is_empty());
        let follows = fill == CurrencyFill::DefaultFromSource;
        let currency = if follows && (current.is_empty() || !amounts_held) {
            source.unwrap_or(current)
        } else {
            current
        };
        return FollowedCurrency {
            currency: currency.to_string(),
            paired: currency.to_string(),
            clear_amounts: false,
            notice: source.filter(|source| follows && amounts_held && !current.is_empty() && *source != current).map(str::to_string),
        };
    }
    if link.trim().is_empty() {
        return FollowedCurrency {
            currency: String::new(),
            paired: String::new(),
            clear_amounts: !paired.is_empty(),
            notice: None,
        };
    }
    match resolved.filter(|currency| !currency.is_empty()) {
        Some(currency) => FollowedCurrency {
            currency: currency.to_string(),
            paired: currency.to_string(),
            clear_amounts: !paired.is_empty() && paired != currency,
            notice: None,
        },
        None => FollowedCurrency {
            currency: String::new(),
            paired: paired.to_string(),
            clear_amounts: false,
            notice: None,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn currency_choices_follow_the_type_and_editing_policy_without_amounts() {
        for field_type in ["currency", "account_currency"] {
            let mut column = TableColumn {
                name: "Renamed currency".into(),
                field_type: field_type.into(),
                ..Default::default()
            };
            for fill in [CurrencyFill::Unspecified, CurrencyFill::Manual, CurrencyFill::DefaultFromSource] {
                column.currency_fill = fill as i32;
                assert!(is_editable_currency(&column));
                column.read_only = true;
                assert!(!is_editable_currency(&column));
                column.read_only = false;
            }
            column.currency_fill = CurrencyFill::LockedToSource as i32;
            assert!(!is_editable_currency(&column));
            column.currency_fill = 99;
            assert!(!is_editable_currency(&column));
        }
        let column = TableColumn {
            name: "account_currency".into(),
            field_type: "text".into(),
            currency_fill: CurrencyFill::Manual as i32,
            ..Default::default()
        };
        assert!(!is_editable_currency(&column));
    }

    #[test]
    fn a_currency_no_amount_uses_is_still_chosen() {
        let columns = vec![plain("Nazov"), currency("Mena", CurrencyFill::Manual, "")];

        let groups = money_groups(&columns);

        assert_eq!(groups.len(), 1);
        assert_eq!(
            groups[0].currency,
            CurrencyField::Column { name: "Mena".to_string(), editable: true }
        );
        assert!(groups[0].amounts.is_empty());
        assert_eq!(groups[0].source_link, None);
    }

    #[test]
    fn a_link_two_currencies_follow_is_placed_once() {
        let columns = vec![
            per_row("Cena", "Mena1"),
            per_row("Zlava", "Mena2"),
            plain("Zakaznik"),
            currency("Mena1", CurrencyFill::DefaultFromSource, "Zakaznik"),
            currency("Mena2", CurrencyFill::DefaultFromSource, "Zakaznik"),
        ];
        let names: Vec<String> = columns.iter().map(|column| column.name.clone()).collect();

        let laid_out = lay_out_fields(&names, &money_groups(&columns));

        let column = |name: &str| LaidOutField::Column(name.to_string());
        assert_eq!(
            laid_out,
            [
                column("Zakaznik"),
                column("Mena1"),
                column("Cena"),
                column("Mena2"),
                column("Zlava"),
            ]
        );
    }

    #[test]
    fn another_currency_clears_the_amounts() {
        let followed = follow_source(CurrencyFill::LockedToSource, "", true, "EUR", "123/2", Some("CZK"));
        assert_eq!(followed.currency, "CZK");
        assert!(followed.clear_amounts);
        assert_eq!(followed.notice, None);
        assert!(!follow_source(CurrencyFill::LockedToSource, "", true, "CZK", "123/3", Some("CZK")).clear_amounts);
    }

    #[test]
    fn amounts_typed_before_any_source_stay() {
        assert!(!follow_source(CurrencyFill::LockedToSource, "", true, "", "123/2", Some("CZK")).clear_amounts);
    }

    #[test]
    fn a_half_typed_account_remembers_the_amounts_currency() {
        let typing = follow_source(CurrencyFill::LockedToSource, "", true, "EUR", "123/", None);
        assert_eq!(typing.currency, "");
        assert!(!typing.clear_amounts);
        assert!(follow_source(CurrencyFill::LockedToSource, "", true, &typing.paired, "123/2", Some("CZK")).clear_amounts);
    }

    #[test]
    fn no_source_means_no_currency_and_no_amounts() {
        let followed = follow_source(CurrencyFill::LockedToSource, "", true, "EUR", "", None);
        assert_eq!(followed.currency, "");
        assert_eq!(followed.paired, "");
        assert!(followed.clear_amounts);
        assert_eq!(followed.notice, None);
    }

    #[test]
    fn starts_from_preserves_amounts_and_warns_only_on_a_conflict() {
        for (current, held, source, expected, notice) in [
            ("", true, Some("EUR"), "EUR", None),
            ("", false, Some("EUR"), "EUR", None),
            ("", true, None, "", None),
            ("CZK", false, Some("EUR"), "EUR", None),
            ("CZK", true, Some("EUR"), "CZK", Some("EUR")),
            ("CZK", true, Some("CZK"), "CZK", None),
            ("CZK", true, Some(""), "CZK", None),
            ("CZK", true, None, "CZK", None),
            ("CZK", false, None, "CZK", None),
            ("CZK", false, Some(""), "CZK", None),
        ] {
            let followed = follow_source(CurrencyFill::DefaultFromSource, current, held, current, "customer", source);
            assert_eq!(followed.currency, expected);
            assert_eq!(followed.notice.as_deref(), notice);
            assert!(!followed.clear_amounts);
        }
        let cleared_link = follow_source(CurrencyFill::DefaultFromSource, "CZK", true, "CZK", "", None);
        assert_eq!(cleared_link.currency, "CZK");
        assert!(!cleared_link.clear_amounts);
        assert_eq!(cleared_link.notice, None);
        let manual = follow_source(CurrencyFill::Manual, "CZK", false, "CZK", "customer", Some("EUR"));
        assert_eq!(manual.currency, "CZK");
        assert_eq!(manual.notice, None);
        assert!(!manual.clear_amounts);
    }

    fn fixed(name: &str, code: &str) -> TableColumn {
        TableColumn {
            name: name.into(),
            currency: code.into(),
            ..Default::default()
        }
    }

    fn per_row(name: &str, currency_column: &str) -> TableColumn {
        TableColumn {
            name: name.into(),
            currency_column: currency_column.into(),
            ..Default::default()
        }
    }

    fn plain(name: &str) -> TableColumn {
        TableColumn {
            name: name.into(),
            ..Default::default()
        }
    }

    fn currency(name: &str, fill: CurrencyFill, link: &str) -> TableColumn {
        TableColumn {
            name: name.into(),
            currency_fill: fill as i32,
            currency_source_link: link.into(),
            ..Default::default()
        }
    }

    fn names(columns: &[TableColumn]) -> Vec<String> {
        columns.iter().map(|column| column.name.clone()).collect()
    }

    #[test]
    fn fixed_amounts_of_one_currency_share_one_shown_field() {
        let columns = [fixed("MD", "EUR"), fixed("D", "EUR"), fixed("Other", "CZK")];
        let groups = money_groups(&columns);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].amounts, ["MD", "D"]);
        assert_eq!(
            lay_out_fields(&names(&columns), &groups),
            [
                LaidOutField::FixedCurrency("EUR".into()),
                LaidOutField::Column("MD".into()),
                LaidOutField::Column("D".into()),
                LaidOutField::FixedCurrency("CZK".into()),
                LaidOutField::Column("Other".into()),
            ]
        );
    }

    #[test]
    fn a_source_currency_is_shown_under_its_link_without_being_a_column() {
        let amount = |name: &str| TableColumn {
            currency_fill: CurrencyFill::LockedToSource as i32,
            currency_source_link: "Ucet".into(),
            ..per_row(name, "Mena")
        };
        let columns = [plain("Doc"), amount("MD"), amount("D"), plain("Ucet")];
        let groups = money_groups(&columns);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].currency, CurrencyField::Source { name: "Mena".into() });
        assert_eq!(groups[0].fill, CurrencyFill::LockedToSource);
        assert_eq!(groups[0].source_link.as_deref(), Some("Ucet"));
        assert_eq!(groups[0].amounts, ["MD", "D"]);
        assert_eq!(
            lay_out_fields(&names(&columns), &groups),
            [
                LaidOutField::Column("Doc".into()),
                LaidOutField::Column("Ucet".into()),
                LaidOutField::SourceCurrency("Mena".into()),
                LaidOutField::Column("MD".into()),
                LaidOutField::Column("D".into()),
            ]
        );
    }

    #[test]
    fn manual_and_default_currencies_are_editable() {
        for fill in [CurrencyFill::Manual, CurrencyFill::DefaultFromSource] {
            let columns = [per_row("Cena", "Mena"), currency("Mena", fill, "")];
            assert_eq!(
                money_groups(&columns)[0].currency,
                CurrencyField::Column {
                    name: "Mena".into(),
                    editable: true
                }
            );
        }
    }

    #[test]
    fn manual_currency_without_a_link_keeps_its_column_beside_source_money() {
        let columns = [
            per_row("Price", "Currency"),
            currency("Currency", CurrencyFill::Manual, ""),
            TableColumn {
                currency_fill: CurrencyFill::LockedToSource as i32,
                currency_source_link: "Account".into(),
                ..per_row("Debit", "Account currency")
            },
            plain("Account"),
        ];
        let groups = money_groups(&columns);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].currency, CurrencyField::Column { name: "Currency".into(), editable: true });
        assert_eq!(groups[0].source_link, None);
        assert_eq!(groups[0].amounts, ["Price"]);
        assert_eq!(groups[1].amounts, ["Debit"]);
        assert_eq!(lay_out_fields(&names(&columns), &groups), [
            LaidOutField::Column("Currency".into()),
            LaidOutField::Column("Price".into()),
            LaidOutField::Column("Account".into()),
            LaidOutField::SourceCurrency("Account currency".into()),
            LaidOutField::Column("Debit".into()),
        ]);
    }

    #[test]
    fn a_hidden_currency_column_does_not_lose_the_amounts() {
        let columns = [per_row("Cena", "Mena")];
        let groups = money_groups(&columns);
        assert_eq!(
            lay_out_fields(&names(&columns), &groups),
            [LaidOutField::Column("Cena".into())]
        );
    }

    #[test]
    fn a_currency_without_visible_amounts_keeps_its_place() {
        let columns = [
            plain("Doc"),
            currency("Mena", CurrencyFill::Manual, ""),
            plain("Note"),
        ];
        assert_eq!(
            lay_out_fields(&names(&columns), &money_groups(&columns)),
            ["Doc", "Mena", "Note"].map(|name| LaidOutField::Column(name.into()))
        );
    }

    #[test]
    fn a_row_currency_comes_from_the_row_or_the_column() {
        let (fixed, row) = (fixed("MD", "EUR"), per_row("Cena", "Mena"));
        assert_eq!(row_currency(&fixed, |_| Some("CZK")), "EUR");
        assert_eq!(row_currency(&row, |_| Some("CZK")), "CZK");
        assert_eq!(row_currency(&row, |_| None), "");
    }
}
