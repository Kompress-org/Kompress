use askama::Template;
use serde_json::{Value, json};

use crate::ui::{Nav, render};
use crate::{i18n::Locale, tr};

use super::state::{CatalogView, ColumnOutput, ProfileOption, QueryOutput};

/// GET /
#[derive(Template)]
#[template(path = "pages/analytics/analytics.html")]
struct AnalyticsPage {
    nav: Nav,
}

/// GET /api/profiles — the `<option>` list swapped into the profile select.
#[derive(Template)]
#[template(path = "pages/analytics/profile_options.html")]
struct ProfileOptions<'a> {
    nav: Nav,
    profiles: &'a [ProfileOption],
    error: Option<&'a str>,
}

/// POST /api/catalog
#[derive(Template)]
#[template(path = "pages/analytics/catalog.html")]
struct CatalogFragment<'a> {
    nav: Nav,
    tables: &'a [super::state::CatalogTableView],
    llm_context: &'a str,
}

/// POST /api/query — a table when `chart_option` is `None`, otherwise an
/// ECharts container carrying the option as a data attribute.
#[derive(Template)]
#[template(path = "pages/analytics/query_result.html")]
struct QueryResult<'a> {
    columns: &'a [ColumnOutput],
    rows: Vec<Vec<String>>,
    /// "3 rows in 12 ms (truncated)" in the request's language, built here
    /// because the count needs Fluent plural selection.
    meta: String,
    chart_option: Option<String>,
}

pub(crate) fn render_page(nav: Nav) -> String {
    render(&AnalyticsPage { nav })
}

pub(crate) fn render_profile_options(nav: Nav, profiles: &[ProfileOption]) -> String {
    render(&ProfileOptions {
        nav,
        profiles,
        error: None,
    })
}

pub(crate) fn render_profile_options_error(nav: Nav, message: &str) -> String {
    render(&ProfileOptions {
        nav,
        profiles: &[],
        error: Some(message),
    })
}

pub(crate) fn render_catalog(nav: Nav, catalog: &CatalogView) -> String {
    render(&CatalogFragment {
        nav,
        tables: &catalog.tables,
        llm_context: &catalog.llm_context,
    })
}

/// `Err` carries a message for the caller to show as a notice — the only
/// failure is a chart type that the result shape cannot satisfy.
pub(crate) fn render_result(
    locale: Locale,
    result: &QueryOutput,
    chart_type: &str,
) -> Result<String, String> {
    let chart_option = match chart_type {
        "table" => None,
        _ => Some(chart_option(locale, result, chart_type)?.to_string()),
    };
    Ok(render(&QueryResult {
        columns: &result.columns,
        rows: result
            .rows
            .iter()
            .map(|row| row.iter().map(display_value).collect())
            .collect(),
        meta: if result.truncated {
            tr!(
                locale,
                "analytics-result-meta-truncated",
                "rows" => result.row_count as i64,
                "elapsed" => result.elapsed_ms as i64,
            )
        } else {
            tr!(
                locale,
                "analytics-result-meta",
                "rows" => result.row_count as i64,
                "elapsed" => result.elapsed_ms as i64,
            )
        },
        chart_option,
    }))
}

fn chart_option(locale: Locale, result: &QueryOutput, chart_type: &str) -> Result<Value, String> {
    if result.columns.len() < 2 {
        return Err(tr!(locale, "analytics-err-chart-columns"));
    }
    let names = result
        .columns
        .iter()
        .map(|column| column.name.clone())
        .collect::<Vec<_>>();

    Ok(match chart_type {
        "pie" => json!({
            "tooltip": { "trigger": "item" },
            "legend": { "type": "scroll", "bottom": 0 },
            "series": [{
                "type": "pie",
                "radius": ["25%", "68%"],
                "data": result.rows.iter().map(|row| json!({
                    "name": row.first().cloned().unwrap_or(Value::Null),
                    "value": row.get(1).cloned().unwrap_or(Value::Null),
                })).collect::<Vec<_>>()
            }]
        }),
        "scatter" => json!({
            "tooltip": { "trigger": "item" },
            "xAxis": { "name": names[0], "type": "value" },
            "yAxis": { "name": names[1], "type": "value" },
            "series": [{
                "name": names[1],
                "type": "scatter",
                "data": result.rows.iter().map(|row| json!([
                    row.first().cloned().unwrap_or(Value::Null),
                    row.get(1).cloned().unwrap_or(Value::Null),
                ])).collect::<Vec<_>>()
            }]
        }),
        "bar" | "line" => {
            let series = names
                .iter()
                .enumerate()
                .skip(1)
                .map(|(index, name)| json!({
                    "name": name,
                    "type": chart_type,
                    "smooth": chart_type == "line",
                    "data": result.rows.iter().map(|row| row.get(index).cloned().unwrap_or(Value::Null)).collect::<Vec<_>>(),
                }))
                .collect::<Vec<_>>();
            json!({
                "tooltip": { "trigger": "axis" },
                "legend": { "type": "scroll", "bottom": 0 },
                "grid": { "left": 55, "right": 25, "top": 35, "bottom": 70, "containLabel": true },
                "xAxis": {
                    "type": "category",
                    "data": result.rows.iter().map(|row| row.first().cloned().unwrap_or(Value::Null)).collect::<Vec<_>>()
                },
                "yAxis": { "type": "value" },
                "series": series,
            })
        }
        _ => return Err(tr!(locale, "analytics-err-chart-type")),
    })
}

fn display_value(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(value) => value.clone(),
        value => value.to_string(),
    }
}
