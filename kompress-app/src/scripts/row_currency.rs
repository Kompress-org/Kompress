//! The currency of a row's amounts when it comes from a row the table links to.
//!
//! A locked currency is always the one of the linked row, and no column holds
//! it. A default one starts from the linked row and stays the user's to change.
//! The preview settles both before it runs a script, as a save does, so a
//! script calculates in the currency its result is stored in.

use anyhow::{Context, Result};
use common::account_number::{is_account_number_column, normalize_account_number};
use common::field_type::FieldType;
use common::proto::kompress::common::CurrencyFill;
use common::proto::kompress::table_definition::{RowCurrencyDefinition, TableDetail};
use std::collections::HashMap;

/// The field a row carries the currency under. For a locked currency it is a
/// name and not a column.
pub(super) fn currency_field(definition: &RowCurrencyDefinition) -> &str {
    if definition.column.is_empty() {
        "currency"
    } else {
        &definition.column
    }
}

/// A currency field of the row, and the link to the row it is taken from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct RowCurrencySource {
    pub(super) field: String,
    pub(super) link_column: String,
    /// The link holds the number of an account and not a row id.
    pub(super) account_number: bool,
    pub(super) fill: CurrencyFill,
}

/// The currency the linked row gave, and the link it was read for.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(super) struct SourceCurrency {
    pub(super) link: String,
    pub(super) currency: String,
}

/// The currency fields of `table` taken from a linked row, each once.
pub(super) fn currency_sources(
    table: &TableDetail,
    types: &HashMap<String, FieldType>,
) -> Result<Vec<RowCurrencySource>> {
    let mut sources = Vec::<RowCurrencySource>::new();
    for definition in table
        .columns
        .iter()
        .filter_map(|column| column.row_currency.as_ref())
    {
        let fill = CurrencyFill::try_from(definition.fill)?;
        match fill {
            CurrencyFill::Unspecified | CurrencyFill::Manual => continue,
            CurrencyFill::DefaultFromSource | CurrencyFill::LockedToSource => {}
        }
        let field = currency_field(definition);
        if sources.iter().any(|source| source.field == field) {
            continue;
        }
        let link_column = &definition.source_link_column;
        let link_type = types.get(link_column).with_context(|| {
            format!(
                "Currency '{field}' of '{}' follows an unknown link '{link_column}'",
                table.name
            )
        })?;
        let generated_from = table
            .column_behaviors
            .get(link_column)
            .map_or("", |behavior| behavior.generated_from.as_str());
        sources.push(RowCurrencySource {
            field: field.to_string(),
            link_column: link_column.clone(),
            account_number: is_account_number_column(link_type, generated_from),
            fill,
        });
    }
    Ok(sources)
}

/// Reads the currency behind every link the row has. A saved row keeps the
/// currency it was saved with until its link changes. `read` gets the link as
/// the server takes it and returns nothing for a source without a currency.
///
/// The form edits its currency without a new snapshot, so the source is read
/// even while the row has a currency of its own.
pub(super) async fn resolve_source_currencies<F>(
    sources: &[RowCurrencySource],
    stored_row: &HashMap<String, String>,
    row: &HashMap<String, String>,
    read: impl Fn(RowCurrencySource, String) -> F + Send,
) -> Result<HashMap<String, SourceCurrency>>
where
    F: Future<Output = Result<String>> + Send,
{
    let mut resolved = HashMap::new();
    for source in sources {
        let Some(link) = row
            .get(&source.link_column)
            .filter(|link| !link.trim().is_empty())
        else {
            continue;
        };
        let link_is_stored = stored_row.get(&source.link_column) == Some(link);
        let stored = stored_row.get(&source.field).map_or("", String::as_str);
        let locked = source.fill == CurrencyFill::LockedToSource;
        let currency = if link_is_stored && locked && !stored.is_empty() {
            stored.to_string()
        } else if link_is_stored && !locked && stored.is_empty() {
            // Saved without a currency, and saving it again fills none.
            continue;
        } else if source.account_number {
            // An account still being typed names no source yet.
            match normalize_account_number(link) {
                Ok(number) => read(source.clone(), number).await?,
                Err(_) => String::new(),
            }
        } else {
            read(source.clone(), link.clone()).await?
        };
        resolved.insert(
            source.field.clone(),
            SourceCurrency {
                link: link.clone(),
                currency,
            },
        );
    }
    Ok(resolved)
}

/// Fills the row's currency fields as a save does. A currency read for another
/// link than the row has now does not apply, and the field keeps what the form
/// shows. A field stays empty while its currency is not chosen.
pub(super) fn settle_row_currencies(
    row: &mut HashMap<String, String>,
    sources: &[RowCurrencySource],
    resolved: &HashMap<String, SourceCurrency>,
) {
    for source in sources {
        let link = row.get(&source.link_column).cloned().unwrap_or_default();
        let shown = row.get(&source.field).cloned().unwrap_or_default();
        let from_source = resolved
            .get(&source.field)
            .filter(|resolved| resolved.link == link)
            .map(|resolved| resolved.currency.clone());
        let currency = if source.fill == CurrencyFill::LockedToSource {
            if link.trim().is_empty() {
                String::new()
            } else {
                from_source.unwrap_or(shown)
            }
        } else if shown.is_empty() {
            from_source.unwrap_or_default()
        } else {
            shown
        };
        row.insert(source.field.clone(), currency);
    }
}
