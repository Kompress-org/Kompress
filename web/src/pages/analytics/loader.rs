//! gRPC calls behind the analytics endpoints, plus the shaping of their
//! responses into the view models the templates render.

use axum::http::HeaderMap;
use common::iso_money::money_from_proto_in;
use common::money::MoneyRounding;

use crate::{
    AppState,
    analytics::{
        AnalyticsTable, ExecuteAnalyticsQueryRequest, GetAnalyticsCatalogRequest,
        GetAnalyticsCatalogResponse, analytics_value,
    },
    definitions::common::Empty,
    services::authenticated_request,
};

use super::state::{
    CatalogColumnView, CatalogLinkView, CatalogTableView, CatalogView, ColumnOutput, ProfileOption,
    QueryOutput,
};

pub(crate) enum LoadError {
    Unauthenticated,
    Backend(String),
}

pub(crate) async fn load_profiles(
    state: AppState,
    headers: &HeaderMap,
) -> Result<Vec<ProfileOption>, LoadError> {
    let request =
        authenticated_request(headers, Empty {}).map_err(|_| LoadError::Unauthenticated)?;
    let mut definitions = state.definitions;
    let tree = definitions
        .get_profile_tree(request)
        .await
        .map_err(|error| match error.code() {
            tonic::Code::Unauthenticated => LoadError::Unauthenticated,
            _ => LoadError::Backend(error.message().to_string()),
        })?
        .into_inner();
    Ok(tree
        .profiles
        .into_iter()
        .map(|profile| ProfileOption {
            table_count: profile.tables.len(),
            name: profile.name,
        })
        .collect())
}

pub(crate) async fn load_catalog(
    state: AppState,
    headers: &HeaderMap,
    profile_name: String,
) -> Result<CatalogView, LoadError> {
    let request = authenticated_request(headers, GetAnalyticsCatalogRequest { profile_name })
        .map_err(|_| LoadError::Unauthenticated)?;
    let mut client = state.analytics;
    let catalog = client
        .get_analytics_catalog(request)
        .await
        .map_err(|error| LoadError::Backend(error.message().to_string()))?
        .into_inner();
    catalog_view(&catalog)
}

pub(crate) async fn run_query(
    state: AppState,
    headers: &HeaderMap,
    profile_name: String,
    sql: String,
    max_rows: u32,
) -> Result<QueryOutput, LoadError> {
    let request = authenticated_request(
        headers,
        ExecuteAnalyticsQueryRequest {
            profile_name,
            sql,
            max_rows,
        },
    )
    .map_err(|_| LoadError::Unauthenticated)?;

    let mut client = state.analytics;
    let mut stream = client
        .execute_analytics_query(request)
        .await
        .map_err(|error| LoadError::Backend(error.message().to_string()))?
        .into_inner();

    let mut currencies = Vec::new();
    let mut output = QueryOutput {
        columns: Vec::new(),
        rows: Vec::new(),
        row_count: 0,
        elapsed_ms: 0,
        truncated: false,
    };

    while let Some(batch) = stream
        .message()
        .await
        .map_err(|error| LoadError::Backend(error.message().to_string()))?
    {
        if !batch.columns.is_empty() {
            currencies = batch
                .columns
                .iter()
                .map(|column| column.currency.clone())
                .collect();
            output.columns = batch
                .columns
                .into_iter()
                .map(|column| ColumnOutput {
                    name: column.name,
                    data_type: column.data_type,
                })
                .collect();
        }
        for row in batch.rows {
            if row.values.len() != currencies.len() {
                return Err(LoadError::Backend(
                    "Analytics row does not match its schema".to_string(),
                ));
            }
            output.rows.push(
                row.values
                    .into_iter()
                    .zip(&currencies)
                    .map(|(value, currency)| value_output(value, currency))
                    .collect::<Result<_, _>>()?,
            );
        }
        if batch.is_final {
            output.row_count = batch.row_count;
            output.elapsed_ms = batch.elapsed_ms;
            output.truncated = batch.truncated;
        }
    }

    Ok(output)
}

/// One result cell as JSON. Money must be in its column's `currency`.
fn value_output(
    value: crate::analytics::AnalyticsValue,
    currency: &str,
) -> Result<serde_json::Value, LoadError> {
    use serde_json::json;
    Ok(match value.kind {
        None | Some(analytics_value::Kind::NullValue(_)) => serde_json::Value::Null,
        Some(analytics_value::Kind::BoolValue(value)) => json!(value),
        Some(analytics_value::Kind::Int64Value(value)) => json!(value),
        Some(analytics_value::Kind::Uint64Value(value)) => json!(value),
        Some(analytics_value::Kind::StringValue(value)) => json!(value),
        Some(analytics_value::Kind::BytesValue(value)) => {
            serde_json::Value::String(value.iter().map(|byte| format!("{byte:02x}")).collect())
        }
        Some(analytics_value::Kind::MoneyValue(_)) if currency.is_empty() => {
            return Err(LoadError::Backend(
                "Analytics returned money in a column without a currency".to_string(),
            ));
        }
        Some(analytics_value::Kind::MoneyValue(value)) => {
            let money = money_from_proto_in(&value, currency).map_err(LoadError::Backend)?;
            common::iso_money::serde::to_value(&money)
        }
    })
}

fn catalog_view(catalog: &GetAnalyticsCatalogResponse) -> Result<CatalogView, LoadError> {
    Ok(CatalogView {
        tables: catalog
            .tables
            .iter()
            .map(catalog_table_view)
            .collect::<Result<_, _>>()?,
        llm_context: build_llm_context(catalog)?,
    })
}

fn catalog_table_view(table: &AnalyticsTable) -> Result<CatalogTableView, LoadError> {
    Ok(CatalogTableView {
        name: table.name.clone(),
        starter_query: format!(
            "SELECT *\nFROM {}\nLIMIT 100;",
            quote_identifier(&table.name)
        ),
        columns: table
            .columns
            .iter()
            .map(|column| {
                let mut details = column.field_type.clone();
                if column.is_system {
                    details.push_str(", system");
                }
                let rounding = MoneyRounding::try_from(column.rounding)
                    .map_err(|error| LoadError::Backend(error.to_string()))?;
                if !column.is_system {
                    details.push_str(&format!(", rounding {}", rounding.as_storage_str()));
                }
                if !column.currency.is_empty() {
                    details.push_str(&format!(", currency {}", column.currency));
                }
                Ok::<_, LoadError>(CatalogColumnView {
                    name: column.name.clone(),
                    insert_text: quote_identifier(&column.name),
                    details,
                })
            })
            .collect::<Result<_, _>>()?,
        links: table
            .links
            .iter()
            .map(|link| CatalogLinkView {
                source_column: link.source_column.clone(),
                linked_table: link.linked_table.clone(),
                required: link.required,
            })
            .collect(),
    })
}

fn build_llm_context(catalog: &GetAnalyticsCatalogResponse) -> Result<String, LoadError> {
    let mut text = format!(
        "Write one read-only PostgreSQL SELECT query for the komp_ac analytics API.\n\
Profile: {}\n\n\
Rules:\n\
- Return only the SQL query, without Markdown fences or explanation.\n\
- Use exactly one read-only SELECT statement.\n\
- Use only the public table and column aliases listed below.\n\
- Physical database column names are not visible through this API.\n\
- Add a reasonable LIMIT unless the query is an aggregate with a naturally small result.\n\
- For a chart, put the category or x-axis column first and numeric value columns after it.\n\n\
AVAILABLE ANALYTICS SCHEMA\n",
        catalog.profile_name,
    );

    for table in &catalog.tables {
        text.push_str(&format!("\nTABLE {}\n", quote_identifier(&table.name)));
        text.push_str("  Columns:\n");
        for column in &table.columns {
            text.push_str(&format!(
                "  - {}: {}",
                quote_identifier(&column.name),
                column.field_type,
            ));
            if column.is_system {
                text.push_str(" [system]");
            }
            let rounding = MoneyRounding::try_from(column.rounding)
                .map_err(|error| LoadError::Backend(error.to_string()))?;
            if !column.is_system {
                text.push_str(&format!(" [rounding: {}]", rounding.as_storage_str()));
            }
            if !column.currency.is_empty() {
                text.push_str(&format!(" [currency: {}]", column.currency));
            }
            text.push('\n');
        }
        if !table.links.is_empty() {
            text.push_str("  Links:\n");
            for link in &table.links {
                text.push_str(&format!(
                    "  - {} references {} ({})\n",
                    quote_identifier(&link.source_column),
                    quote_identifier(&link.linked_table),
                    if link.required {
                        "required"
                    } else {
                        "optional"
                    },
                ));
            }
        }
    }
    Ok(text)
}

fn quote_identifier(identifier: &str) -> String {
    format!("\"{}\"", identifier.replace('"', "\"\""))
}

#[cfg(test)]
mod tests {
    use super::value_output;
    use crate::analytics::{AnalyticsValue, analytics_value::Kind};
    use common::proto::komp_ac::common::Money;
    use serde_json::json;

    fn money(currency: &str) -> AnalyticsValue {
        AnalyticsValue {
            kind: Some(Kind::MoneyValue(Money {
                amount: "10.50".into(),
                currency: currency.into(),
            })),
        }
    }

    #[test]
    fn money_is_read_in_its_columns_currency() {
        assert_eq!(
            value_output(money("EUR"), "EUR").ok(),
            Some(json!({ "amount": "10.50", "currency": "EUR" }))
        );
        assert!(value_output(money("USD"), "EUR").is_err());
        assert!(value_output(money("EUR"), "").is_err());
    }
}
