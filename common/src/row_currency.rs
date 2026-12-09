//! Money columns whose currency is a column of the row.
//!
//! A money column fixes its currency in its definition, names a currency
//! column of the row, or takes the currency of a row it links to. A currency
//! column says who decides its value.

use serde::{Deserialize, Serialize};

use crate::proto::kompress::common::CurrencyFill;

/// Where a column stands in the per-row currency relationship. Columns are
/// named physically.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum RowCurrency {
    /// Not involved: another column type, or money fixed in its definition.
    #[default]
    None,
    /// Money whose currency is in `currency_column` of the same row.
    Amount { currency_column: String },
    /// Money in the currency of the row `source.link_column` points at. The
    /// row stores no currency: an account has one, so its rows have no other.
    /// Clients read it as the read-only field `field`, which is a name and
    /// not a column.
    SourceAmount { field: String, source: CurrencySource },
    /// A currency column, and who fills it.
    Currency { fill: FillRule },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum FillRule {
    Manual,
    DefaultFromSource { source: CurrencySource },
}

/// A link column of this table, and the column of the linked table holding the
/// currency.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CurrencySource {
    pub link_column: String,
    pub source_column: String,
}

/// What tells apart the currencies a row's amounts are in: the currency
/// column, or the source currency read through a link.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CurrencyKey<'a> {
    Column(&'a str),
    Source(&'a CurrencySource),
}

impl FillRule {
    pub fn source(&self) -> Option<&CurrencySource> {
        match self {
            Self::Manual => None,
            Self::DefaultFromSource { source } => Some(source),
        }
    }

    pub fn source_mut(&mut self) -> Option<&mut CurrencySource> {
        match self {
            Self::Manual => None,
            Self::DefaultFromSource { source } => Some(source),
        }
    }

    pub fn to_proto(&self) -> CurrencyFill {
        match self {
            Self::Manual => CurrencyFill::Manual,
            Self::DefaultFromSource { .. } => CurrencyFill::DefaultFromSource,
        }
    }
}

impl RowCurrency {
    /// The column of the row holding this amount's currency.
    pub fn stored_currency_column(&self) -> Option<&str> {
        match self {
            Self::Amount { currency_column } => Some(currency_column),
            _ => None,
        }
    }

    /// The source this amount takes its currency from, storing none itself.
    pub fn amount_source(&self) -> Option<&CurrencySource> {
        match self {
            Self::SourceAmount { source, .. } => Some(source),
            _ => None,
        }
    }

    /// The source a currency column is filled from or an amount is always in.
    pub fn source(&self) -> Option<&CurrencySource> {
        match self {
            Self::Currency { fill } => fill.source(),
            other => other.amount_source(),
        }
    }

    pub fn source_mut(&mut self) -> Option<&mut CurrencySource> {
        match self {
            Self::Currency { fill } => fill.source_mut(),
            Self::SourceAmount { source, .. } => Some(source),
            Self::None | Self::Amount { .. } => None,
        }
    }

    /// Whether this is money whose currency differs from row to row.
    pub fn is_row_money(&self) -> bool {
        matches!(self, Self::Amount { .. } | Self::SourceAmount { .. })
    }

    /// What tells apart the currencies a row's amounts are in.
    pub fn currency_key(&self) -> Option<CurrencyKey<'_>> {
        match self {
            Self::Amount { currency_column } => Some(CurrencyKey::Column(currency_column)),
            Self::SourceAmount { source, .. } => Some(CurrencyKey::Source(source)),
            _ => None,
        }
    }

    /// The name clients read this amount's currency under, when it is not a
    /// column of the row.
    pub fn source_currency_field(&self) -> Option<&str> {
        match self {
            Self::SourceAmount { field, .. } => Some(field),
            _ => None,
        }
    }

    /// Replaces the names this refers to its columns by, using `physical`.
    pub fn resolve_columns<E>(
        &mut self,
        physical: impl Fn(&str) -> Result<String, E>,
    ) -> Result<(), E> {
        match self {
            Self::None => {}
            Self::Amount { currency_column } => *currency_column = physical(currency_column)?,
            Self::SourceAmount { .. } | Self::Currency { .. } => {
                if let Some(source) = self.source_mut() {
                    source.link_column = physical(&source.link_column)?;
                }
            }
        }
        Ok(())
    }
}
