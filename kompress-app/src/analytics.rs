use anyhow::{Result, bail, ensure};
use common::proto::kompress::analytics::{
    AnalyticsResultBatch, AnalyticsResultColumn, AnalyticsValue, analytics_value::Kind,
};
use common::iso_money::{IsoMoney, money_from_proto_in, money_text};
use serde::Serialize;

const MAX_ROWS: usize = 10_000;
const MAX_RESULT_BYTES: usize = 32 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum Cell {
    Null,
    Text(String),
    Integer(String),
    Unsigned(String),
    Boolean(bool),
    Bytes(String),
    /// Read in its column's currency.
    Money(#[serde(with = "common::iso_money::serde")] IsoMoney),
}

impl Cell {
    /// One cell of `column`. Money must be in the column's currency.
    fn read(value: AnalyticsValue, column: &AnalyticsResultColumn) -> Result<Self> {
        Ok(match value.kind {
            Some(Kind::NullValue(0)) => Self::Null,
            Some(Kind::StringValue(value)) => Self::Text(value),
            Some(Kind::Int64Value(value)) => Self::Integer(value.to_string()),
            Some(Kind::Uint64Value(value)) => Self::Unsigned(value.to_string()),
            Some(Kind::BoolValue(value)) => Self::Boolean(value),
            Some(Kind::BytesValue(value)) => {
                Self::Bytes(value.iter().map(|byte| format!("{byte:02x}")).collect())
            }
            Some(Kind::MoneyValue(value)) => {
                let currency = column.currency.as_deref().ok_or_else(|| anyhow::anyhow!(
                    "Analytics returned money in '{}', which has no currency",
                    column.name
                ))?;
                let money = money_from_proto_in(&value, currency)
                    .map_err(anyhow::Error::msg)?;
                Self::Money(money)
            }
            _ => bail!("Analytics returned an invalid cell"),
        })
    }

    fn size(&self) -> usize {
        match self {
            Self::Text(value)
            | Self::Integer(value)
            | Self::Unsigned(value)
            | Self::Bytes(value) => value.len().saturating_add(32),
            Self::Money(value) => money_text(value)
                .len()
                .saturating_add(value.currency().iso_alpha_code.len())
                .saturating_add(32),
            _ => 32,
        }
    }
}

#[derive(Debug, Default, Serialize)]
pub struct QueryResult {
    pub columns: Vec<AnalyticsResultColumn>,
    pub rows: Vec<Vec<Cell>>,
    pub row_count: u64,
    pub elapsed_ms: u64,
    pub truncated: bool,
}

#[derive(Default)]
struct Collector {
    result: QueryResult,
    bytes: usize,
    finished: bool,
}

impl Collector {
    fn push(&mut self, batch: AnalyticsResultBatch) -> Result<()> {
        ensure!(!self.finished, "Analytics sent data after completion");
        if !batch.columns.is_empty() {
            if self.result.columns.is_empty() {
                self.result.columns = batch.columns;
            } else {
                ensure!(
                    self.result.columns == batch.columns,
                    "Analytics changed its result schema"
                );
            }
        }
        ensure!(
            self.result.rows.len().saturating_add(batch.rows.len()) <= MAX_ROWS,
            "Analytics result exceeds the client row limit"
        );
        for row in batch.rows {
            ensure!(
                row.values.len() == self.result.columns.len(),
                "Analytics row does not match its schema"
            );
            let row: Vec<_> = row
                .values
                .into_iter()
                .zip(&self.result.columns)
                .map(|(value, column)| Cell::read(value, column))
                .collect::<Result<_>>()?;
            self.bytes = self
                .bytes
                .saturating_add(row.iter().map(Cell::size).sum::<usize>());
            ensure!(
                self.bytes <= MAX_RESULT_BYTES,
                "Analytics result exceeds 32 MiB; narrow the query or filters"
            );
            self.result.rows.push(row);
        }
        if batch.is_final {
            ensure!(
                batch.row_count == self.result.rows.len() as u64,
                "Analytics result is incomplete"
            );
            self.finished = true;
            self.result.row_count = batch.row_count;
            self.result.elapsed_ms = batch.elapsed_ms;
            self.result.truncated = batch.truncated;
        }
        Ok(())
    }

    fn finish(self) -> Result<QueryResult> {
        ensure!(self.finished, "Analytics stream ended before completion");
        Ok(self.result)
    }
}

pub async fn collect_result(
    mut stream: tonic::Streaming<AnalyticsResultBatch>,
) -> Result<QueryResult> {
    let mut collector = Collector::default();
    while let Some(batch) = stream.message().await? {
        collector.push(batch)?;
    }
    collector.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use common::iso_money::money_from_strings;
    use common::proto::kompress::analytics::AnalyticsResultRow;
    use common::proto::kompress::common::Money;

    fn column(currency: Option<&str>) -> AnalyticsResultColumn {
        AnalyticsResultColumn {
            name: "amount".into(),
            data_type: "Decimal128(20, 2)".into(),
            currency: currency.map(str::to_owned),
        }
    }

    fn cell(kind: Kind, currency: Option<&str>) -> Result<Cell> {
        Cell::read(AnalyticsValue { kind: Some(kind) }, &column(currency))
    }

    fn money(amount: &str, currency: &str) -> Kind {
        Kind::MoneyValue(Money {
            amount: amount.into(),
            currency: currency.into(),
        })
    }

    #[test]
    fn ipc_preserves_exact_values_and_distinguishes_null_from_empty_text() {
        assert_eq!(
            cell(Kind::Int64Value(i64::MAX), None).unwrap(),
            Cell::Integer("9223372036854775807".into())
        );
        assert_eq!(
            cell(Kind::Uint64Value(u64::MAX), None).unwrap(),
            Cell::Unsigned("18446744073709551615".into())
        );
        assert_eq!(
            cell(Kind::StringValue("999999999999999999.99".into()), None).unwrap(),
            Cell::Text("999999999999999999.99".into())
        );
        assert_ne!(
            cell(Kind::NullValue(0), None).unwrap(),
            cell(Kind::StringValue(String::new()), None).unwrap()
        );
        assert!(Cell::read(AnalyticsValue { kind: None }, &column(None)).is_err());
    }

    #[test]
    fn money_is_read_in_its_columns_currency() {
        assert_eq!(
            cell(money("10.50", "EUR"), Some("EUR")).unwrap(),
            Cell::Money(money_from_strings("EUR", "10.50").unwrap())
        );
        assert_eq!(
            serde_json::to_value(cell(money("10.50", "EUR"), Some("EUR")).unwrap()).unwrap(),
            serde_json::json!({ "kind": "money", "value": { "amount": "10.50", "currency": "EUR" } })
        );
        assert!(cell(money("10.50", "USD"), Some("EUR")).is_err());
        assert!(cell(money("10.50", "EUR"), None).is_err());
        assert!(cell(money("10.50", "XYZ"), Some("XYZ")).is_err());
    }

    fn data() -> AnalyticsResultBatch {
        AnalyticsResultBatch {
            columns: vec![AnalyticsResultColumn {
                name: "amount".into(),
                data_type: "Decimal128(20, 2)".into(),
                currency: Some("EUR".into()),
            }],
            rows: vec![AnalyticsResultRow {
                values: vec![AnalyticsValue {
                    kind: Some(Kind::MoneyValue(Money {
                        amount: "123.45".into(),
                        currency: "EUR".into(),
                    })),
                }],
            }],
            ..Default::default()
        }
    }

    #[test]
    fn interrupted_stream_is_never_returned_as_a_successful_partial_report() {
        let mut collector = Collector::default();
        collector.push(data()).unwrap();
        assert!(collector.finish().is_err());
        let mut collector = Collector::default();
        collector.push(data()).unwrap();
        assert!(
            collector
                .push(AnalyticsResultBatch {
                    is_final: true,
                    row_count: 2,
                    ..Default::default()
                })
                .is_err()
        );
    }

    #[test]
    fn completion_preserves_schema_and_truncation() {
        let mut collector = Collector::default();
        collector.push(data()).unwrap();
        collector
            .push(AnalyticsResultBatch {
                is_final: true,
                row_count: 1,
                truncated: true,
                elapsed_ms: 7,
                ..Default::default()
            })
            .unwrap();
        let result = collector.finish().unwrap();
        assert_eq!(result.columns[0].data_type, "Decimal128(20, 2)");
        assert_eq!(result.row_count, 1);
        assert_eq!(result.elapsed_ms, 7);
        assert!(result.truncated);
    }

    #[test]
    fn mismatched_schema_and_post_completion_batches_are_rejected() {
        let mut collector = Collector::default();
        let mut invalid = data();
        invalid.rows[0].values.clear();
        assert!(collector.push(invalid).is_err());
        let mut collector = Collector::default();
        collector
            .push(AnalyticsResultBatch {
                is_final: true,
                ..Default::default()
            })
            .unwrap();
        assert!(collector.push(data()).is_err());
    }
}
