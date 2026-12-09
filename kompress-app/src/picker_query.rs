use std::collections::{HashMap, HashSet};

use common::proto::kompress::search::{
    ColumnConstraint, MatchMode, SearchOrder, SearchOrderDirection,
};
use tui_pages::picker::{
    PickerCommandArgument, PickerCommandQuery, PickerCommandSpec,
    parse_picker_command_query_with_specs,
};

/// One search-form field turned into a column condition; blank values search nothing.
pub fn search_field_constraint(column: &str, value: &str, exact: bool) -> Option<ColumnConstraint> {
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    Some(ColumnConstraint {
        column: column.to_owned(),
        query: value.to_owned(),
        mode: if exact { MatchMode::Exact } else { MatchMode::Fuzzy } as i32,
    })
}

pub const PICKER_IGNORED_KEYS: &[&str] = &["id", "deleted", "created_at"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormPickerOrder {
    column: String,
    direction: SearchOrderDirection,
}

impl Default for FormPickerOrder {
    fn default() -> Self {
        Self {
            column: "position".to_string(),
            direction: SearchOrderDirection::Desc,
        }
    }
}

impl FormPickerOrder {
    pub fn is_position_order(&self) -> bool {
        self.column.eq_ignore_ascii_case("position")
    }

    pub fn into_proto(self) -> SearchOrder {
        SearchOrder {
            column: self.column,
            direction: self.direction as i32,
        }
    }

    pub fn query_value(&self) -> String {
        let direction = match self.direction {
            SearchOrderDirection::Asc => "asc",
            SearchOrderDirection::Desc => "desc",
            SearchOrderDirection::Unspecified => unreachable!("form picker order is validated"),
        };
        format!("{} {}", self.column, direction)
    }
}

#[derive(Debug, Clone)]
pub struct ParsedFormPickerQuery {
    pub free_query: String,
    pub must: Vec<ColumnConstraint>,
    pub table_filter: Option<String>,
    pub target_column: Option<String>,
    pub target_id_query: bool,
    pub column_filters: Vec<String>,
    pub order: FormPickerOrder,
    pub order_error: Option<String>,
    pub order_explicit: bool,
}

#[derive(Debug, Clone, Default)]
pub struct FormPickerQueryContext {
    pub available_columns: Vec<String>,
    pub target_links: Vec<FormPickerTargetLink>,
    pub columns_by_table: HashMap<String, Vec<FormPickerColumnOption>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormPickerColumnOption {
    pub display_name: String,
    pub search_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormPickerTargetLink {
    pub column_name: String,
    pub display_name: String,
    pub target_table: String,
}

pub fn order_by_scope_needs_options(query: &str) -> bool {
    parse_form_picker_command_query(query)
        .clauses()
        .iter()
        .find(|clause| clause.is_command(&["order_by"]))
        .is_some_and(|clause| clause.terms().len() < 2)
}

pub fn order_by_columns(query: &str, context: &FormPickerQueryContext) -> Vec<String> {
    let mut columns = vec![
        "position".to_string(),
        "row_display_columns".to_string(),
        "id".to_string(),
        "created_at".to_string(),
    ];
    let active_table = target_value_from_query(query)
        .and_then(|target| resolve_target_link(&target, context))
        .map(|link| link.target_table.as_str());
    if let Some(active_table) = active_table {
        columns.extend(
            context
                .columns_by_table
                .get(active_table)
                .into_iter()
                .flatten()
                .map(|column| column.display_name.clone()),
        );
    } else {
        columns.extend(context.available_columns.iter().cloned());
    }
    let mut seen = HashSet::new();
    columns.retain(|column| seen.insert(column.to_ascii_lowercase()));

    columns
}

pub fn apply_picker_field_filters(
    parsed: &mut ParsedFormPickerQuery,
    filters: &[(String, String, i32)],
) {
    if parsed.target_column.is_some() {
        return;
    }
    parsed.must.extend(
        filters
            .iter()
            .map(|(column, query, mode)| ColumnConstraint {
                column: column.clone(),
                query: query.clone(),
                mode: *mode,
            }),
    );
}

pub fn parse_form_picker_query(
    query: &str,
    context: &FormPickerQueryContext,
) -> ParsedFormPickerQuery {
    let valid_columns = context
        .available_columns
        .iter()
        .map(|column| column.to_ascii_lowercase())
        .collect::<Vec<_>>();
    let parsed = parse_form_picker_command_query(query);
    let mut default_tokens: Vec<String> = Vec::new();
    let mut constraints = Vec::new();
    let mut column_filters = Vec::new();
    let mut table_filter = None;
    let mut target_column = None;
    let mut order = FormPickerOrder::default();
    let mut order_error = None;
    let mut saw_order_by = false;
    let mut allow_numeric_id_lookup = true;
    let mut clause_index = 0usize;

    while clause_index < parsed.clauses().len() {
        let clause = &parsed.clauses()[clause_index];
        if clause.is_command(&["order_by"]) {
            if saw_order_by {
                order_error = Some("%order_by may only be specified once".to_string());
                clause_index += 1;
                continue;
            }
            saw_order_by = true;
            let terms = clause.terms();
            if terms.len() != 2 {
                order_error = Some(
                    "%order_by requires exactly a column and direction (asc or desc)".to_string(),
                );
                clause_index += 1;
                continue;
            }
            let direction = match terms[1].to_ascii_lowercase().as_str() {
                "asc" => Some(SearchOrderDirection::Asc),
                "desc" => Some(SearchOrderDirection::Desc),
                _ => None,
            };
            if let Some(direction) = direction {
                order = FormPickerOrder {
                    column: terms[0].to_string(),
                    direction,
                };
            } else {
                order_error = Some(format!(
                    "invalid %order_by direction '{}'; expected asc or desc",
                    terms[1]
                ));
            }
            clause_index += 1;
            continue;
        }
        if clause.is_command(&["target"]) {
            let target = clause.argument_or_empty().to_string();
            if let Some(link) = resolve_target_link(&target, context) {
                table_filter = Some(link.target_table.clone());
                target_column = Some(link.column_name.clone());
            } else {
                default_tokens.push(target);
            }
            default_tokens.extend(clause.selection_query().iter().cloned());
            clause_index += 1;
            continue;
        }

        if clause.is_command(&["table"]) {
            let table_name = clause.argument_or_empty().trim().to_string();
            if !table_name.is_empty() {
                table_filter = Some(table_name);
            }
            default_tokens.extend(clause.selection_query().iter().cloned());
            clause_index += 1;
            continue;
        }

        if let Some(dynamic_column) = clause.command() {
            if !dynamic_column.is_empty()
                && !matches!(
                    dynamic_column,
                    "column" | "col" | "data" | "table" | "target"
                )
            {
                let terms = clause.terms();
                let value = terms.first().copied().unwrap_or("").trim().to_string();
                if !value.is_empty() {
                    let Some(column_option) = resolve_column_for_active_table(
                        dynamic_column,
                        table_filter.as_deref(),
                        context,
                    ) else {
                        default_tokens.push(format!("%{}", dynamic_column));
                        default_tokens.extend(clause.terms().into_iter().map(str::to_string));
                        clause_index += 1;
                        continue;
                    };

                    constraints.push(ColumnConstraint {
                        column: column_option.search_name.clone(),
                        query: value,
                        mode: MatchMode::Fuzzy as i32,
                    });
                    column_filters.push(column_option.display_name.clone());
                    default_tokens.extend(terms.into_iter().skip(1).map(str::to_string));
                } else {
                    default_tokens.push(format!("%{}", dynamic_column));
                    default_tokens.extend(terms.into_iter().map(str::to_string));
                }
                clause_index += 1;
                continue;
            }
        }

        if clause.is_command(&["column", "col"]) {
            if table_filter.is_some() {
                let Some(column) = clause.argument() else {
                    clause_index += 1;
                    continue;
                };

                let value = clause.selection_query_text().trim().to_string();
                let Some(column_option) =
                    resolve_column_for_active_table(column, table_filter.as_deref(), context)
                else {
                    default_tokens.extend(clause.selection_query().iter().cloned());
                    clause_index += 1;
                    continue;
                };
                column_filters.push(column_option.display_name.clone());

                if !value.is_empty() {
                    constraints.push(ColumnConstraint {
                        column: column_option.search_name.clone(),
                        query: value,
                        mode: MatchMode::Fuzzy as i32,
                    });
                } else {
                    default_tokens.extend(clause.selection_query().iter().cloned());
                }

                clause_index += 1;
                continue;
            }

            let column = clause.argument_or_empty().trim().to_string();
            if column.is_empty() {
                clause_index += 1;
                continue;
            }

            let normalized_column = column.to_ascii_lowercase();
            let next_data_clause = parsed
                .clauses()
                .get(clause_index + 1)
                .filter(|clause| clause.is_command(&["data"]));
            let value = if let Some(data_clause) = next_data_clause {
                data_clause.terms().join(" ").trim().to_string()
            } else {
                clause.selection_query_text().trim().to_string()
            };

            if !value.is_empty()
                && valid_columns
                    .iter()
                    .any(|candidate| candidate == &normalized_column)
            {
                constraints.push(ColumnConstraint {
                    column: column.clone(),
                    query: value,
                    mode: MatchMode::Fuzzy as i32,
                });
                column_filters.push(column.clone());
            }

            if next_data_clause.is_some() {
                clause_index += 2;
            } else {
                clause_index += 1;
            }

            continue;
        }

        if clause.is_command(&["data"]) {
            let terms = clause.terms();
            if !terms.is_empty() {
                allow_numeric_id_lookup = false;
            }
            default_tokens.extend(terms.into_iter().map(str::to_string));
            clause_index += 1;
            continue;
        }

        default_tokens.extend(clause.terms().into_iter().map(str::to_string));
        clause_index += 1;
    }

    let free_query = default_tokens.join(" ");
    let row_id_query =
        row_id_query_from_picker_text(&free_query, table_filter.is_some(), allow_numeric_id_lookup);
    if let Some(row_id_query) = row_id_query {
        constraints.push(ColumnConstraint {
            column: "id".to_string(),
            query: row_id_query.to_string(),
            mode: MatchMode::Exact as i32,
        });
        return ParsedFormPickerQuery {
            free_query: String::new(),
            must: constraints,
            table_filter,
            target_column,
            target_id_query: true,
            column_filters,
            order,
            order_error,
            order_explicit: saw_order_by,
        };
    }

    ParsedFormPickerQuery {
        free_query,
        must: constraints,
        table_filter,
        target_column,
        target_id_query: false,
        column_filters,
        order,
        order_error,
        order_explicit: saw_order_by,
    }
}

pub fn apply_default_order(parsed: &mut ParsedFormPickerQuery, default_order_by: Option<&str>) {
    if parsed.order_explicit {
        return;
    }

    let Some(default_order_by) = default_order_by else {
        return;
    };
    let terms = default_order_by.split_whitespace().collect::<Vec<_>>();
    let [column, direction] = terms.as_slice() else {
        return;
    };
    let direction = match direction.to_ascii_lowercase().as_str() {
        "asc" => SearchOrderDirection::Asc,
        "desc" => SearchOrderDirection::Desc,
        _ => return,
    };
    parsed.order = FormPickerOrder {
        column: (*column).to_string(),
        direction,
    };
}

fn row_id_query_from_picker_text(
    free_query: &str,
    table_is_scoped: bool,
    allow_numeric_id_lookup: bool,
) -> Option<&str> {
    if !allow_numeric_id_lookup {
        return None;
    }

    free_query
        .strip_prefix(':')
        .filter(|value| !value.is_empty() && value.parse::<i64>().is_ok())
        .or_else(|| {
            table_is_scoped
                .then_some(free_query)
                .filter(|value| value.parse::<i64>().is_ok())
        })
}

pub fn parse_form_row_command(command: &str, allow_bare_number: bool) -> Option<i64> {
    let command = command.trim();
    let row_id = if let Some(row_id) = command.strip_prefix(':') {
        row_id
    } else if allow_bare_number {
        command
    } else {
        return None;
    };
    (!row_id.is_empty() && row_id.chars().all(|ch| ch.is_ascii_digit()))
        .then(|| row_id.parse::<i64>().ok())
        .flatten()
}

pub fn resolve_target_link<'a>(
    target: &str,
    context: &'a FormPickerQueryContext,
) -> Option<&'a FormPickerTargetLink> {
    let normalized = target.to_ascii_lowercase();
    context.target_links.iter().find(|link| {
        link.column_name.eq_ignore_ascii_case(&normalized)
            || link.display_name.eq_ignore_ascii_case(&normalized)
            || link.target_table.eq_ignore_ascii_case(&normalized)
    })
}

pub fn column_options_from_schema(
    schema: &common::proto::kompress::table_structure::TableStructureResponse,
) -> Vec<FormPickerColumnOption> {
    schema
        .columns
        .iter()
        .filter(|column| column.child_reference.is_none() && !PICKER_IGNORED_KEYS.contains(&column.name.as_str()))
        .map(|column| FormPickerColumnOption {
            display_name: column.name.clone(),
            search_name: column.name.clone(),
        })
        .collect()
}

fn resolve_column_for_active_table(
    column: &str,
    table_filter: Option<&str>,
    context: &FormPickerQueryContext,
) -> Option<FormPickerColumnOption> {
    let Some(table_filter) = table_filter else {
        return context
            .available_columns
            .iter()
            .find(|candidate| candidate.eq_ignore_ascii_case(column))
            .map(|candidate| FormPickerColumnOption {
                display_name: candidate.clone(),
                search_name: candidate.clone(),
            });
    };

    context
        .columns_by_table
        .get(table_filter)?
        .iter()
        .find(|candidate| {
            candidate.display_name.eq_ignore_ascii_case(column)
                || candidate.search_name.eq_ignore_ascii_case(column)
        })
        .cloned()
}

pub fn active_target_column_display_names(
    query: &str,
    context: &FormPickerQueryContext,
) -> Vec<String> {
    let Some(target) = target_value_from_query(query) else {
        return Vec::new();
    };
    let Some(link) = resolve_target_link(&target, context) else {
        return Vec::new();
    };
    context
        .columns_by_table
        .get(&link.target_table)
        .map(|columns| {
            columns
                .iter()
                .map(|column| column.display_name.clone())
                .collect()
        })
        .unwrap_or_default()
}

pub fn target_value_from_query(query: &str) -> Option<String> {
    parse_form_picker_command_query(query)
        .first_command_value(&["target"])
        .map(str::to_string)
}

pub fn target_scope_is_active(query: &str) -> bool {
    parse_form_picker_command_query(query).has_command(&["target"])
        || query.trim_end().ends_with("%target")
}

pub fn target_column_scope_needs_options(query: &str) -> bool {
    let parsed = parse_form_picker_command_query(query);
    let tokens = parsed.tokens();
    let Some(column_index) = tokens
        .iter()
        .position(|token| matches!(token.as_str(), "%column" | "%col"))
    else {
        return false;
    };

    if !parsed.has_command(&["target"]) {
        return false;
    }

    match tokens.get(column_index + 1) {
        None => true,
        Some(token) if token.starts_with('%') => true,
        Some(_) if tokens.get(column_index + 2).is_none() => !parsed.ends_with_whitespace(),
        Some(_) => false,
    }
}

pub fn target_column_scope_suggestion_only(query: &str) -> bool {
    let trimmed = query.trim_end();
    let parsed = parse_form_picker_command_query(trimmed);
    let tokens = parsed.tokens();
    let Some(target_index) = tokens.iter().position(|token| token == "%target") else {
        return false;
    };

    if tokens
        .iter()
        .any(|token| matches!(token.as_str(), "%column" | "%col"))
    {
        return false;
    }

    let Some(target_value) = tokens.get(target_index + 1) else {
        return false;
    };
    if target_value.starts_with('%') {
        return false;
    }

    tokens.last().is_some_and(|token| token.starts_with('%'))
}

pub fn parse_form_picker_command_query(query: &str) -> PickerCommandQuery {
    parse_picker_command_query_with_specs(
        query,
        &[
            PickerCommandSpec::new("target", PickerCommandArgument::Required),
            PickerCommandSpec::new("table", PickerCommandArgument::Required),
            PickerCommandSpec::new("column", PickerCommandArgument::Required).with_aliases(["col"]),
            PickerCommandSpec::new("data", PickerCommandArgument::None),
            PickerCommandSpec::new("order_by", PickerCommandArgument::None),
        ],
    )
}

#[derive(Debug, Clone)]
pub struct AdminRowSearchQuery {
    pub column_query: Option<String>,
    pub data_query: String,
}

pub fn parse_admin_row_search_query(query: &str) -> Option<AdminRowSearchQuery> {
    let parsed = parse_picker_command_query_with_specs(
        query,
        &[
            PickerCommandSpec::new("column", PickerCommandArgument::Required).with_aliases(["col"]),
            PickerCommandSpec::new("data", PickerCommandArgument::None),
        ],
    );
    let mut column_query = None;
    let mut data_tokens: Vec<String> = Vec::new();
    let mut default_tokens: Vec<String> = Vec::new();

    for clause in parsed.clauses() {
        if clause.is_command(&["column", "col"]) {
            if let Some(column) = clause.argument() {
                column_query = Some(column.to_string());
                data_tokens.extend(clause.selection_query().iter().cloned());
            }
            continue;
        }

        if clause.is_command(&["data"]) {
            data_tokens.extend(clause.terms().into_iter().map(str::to_string));
            continue;
        }

        if let Some(command) = clause.command() {
            default_tokens.push(format!("%{}", command));
        }
        default_tokens.extend(clause.terms().into_iter().map(str::to_string));
    }

    if data_tokens.is_empty() && column_query.is_some() {
        data_tokens.extend(default_tokens);
    }

    let data_query = data_tokens.join(" ").trim().to_string();
    if data_query.is_empty() {
        return None;
    }

    Some(AdminRowSearchQuery {
        column_query,
        data_query,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn query_context() -> FormPickerQueryContext {
        FormPickerQueryContext {
            available_columns: vec!["invoice_number".to_string(), "customer_id".to_string()],
            target_links: vec![FormPickerTargetLink {
                column_name: "customer_id".to_string(),
                display_name: "customer".to_string(),
                target_table: "customer".to_string(),
            }],
            columns_by_table: HashMap::from([(
                "customer".to_string(),
                vec![
                    FormPickerColumnOption {
                        display_name: "id".to_string(),
                        search_name: "id".to_string(),
                    },
                    FormPickerColumnOption {
                        display_name: "name".to_string(),
                        search_name: "name".to_string(),
                    },
                    FormPickerColumnOption {
                        display_name: "city".to_string(),
                        search_name: "city".to_string(),
                    },
                ],
            )]),
        }
    }

    #[test]
    fn search_buffer_filters_combine_with_picker_text_and_preserve_multiword_values() {
        let mut parsed =
            parse_form_picker_query("invoice %order_by position asc", &query_context());
        apply_picker_field_filters(
            &mut parsed,
            &[
                (
                    "city".to_string(),
                    "New York".to_string(),
                    MatchMode::Fuzzy as i32,
                ),
                (
                    "customer_id".to_string(),
                    "42".to_string(),
                    MatchMode::Exact as i32,
                ),
            ],
        );
        assert_eq!(parsed.free_query, "invoice");
        assert_eq!(parsed.must.len(), 2);
        assert_eq!(parsed.must[0].query, "New York");
        assert_eq!(parsed.must[1].mode, MatchMode::Exact as i32);
        assert_eq!(parsed.order.direction, SearchOrderDirection::Asc);

        let mut target = parse_form_picker_query("%target customer_id Acme", &query_context());
        apply_picker_field_filters(
            &mut target,
            &[(
                "invoice_number".to_string(),
                "INV".to_string(),
                MatchMode::Fuzzy as i32,
            )],
        );
        assert!(target.must.is_empty());
    }

    #[test]
    fn form_picker_defaults_to_position_descending() {
        let parsed = parse_form_picker_query("", &query_context());

        assert_eq!(parsed.order.column, "position");
        assert_eq!(parsed.order.direction, SearchOrderDirection::Desc);
        assert!(parsed.order_error.is_none());
    }

    #[test]
    fn configured_default_order_is_applied_without_becoming_explicit() {
        let mut parsed = parse_form_picker_query("", &query_context());

        apply_default_order(&mut parsed, Some("row_display_columns asc"));

        assert_eq!(parsed.order.column, "row_display_columns");
        assert_eq!(parsed.order.direction, SearchOrderDirection::Asc);
        assert!(!parsed.order_explicit);
    }

    #[test]
    fn explicit_order_overrides_configured_default() {
        let mut parsed = parse_form_picker_query("%order_by created_at desc", &query_context());

        apply_default_order(&mut parsed, Some("row_display_columns asc"));

        assert_eq!(parsed.order.column, "created_at");
        assert_eq!(parsed.order.direction, SearchOrderDirection::Desc);
        assert!(parsed.order_explicit);
    }

    #[test]
    fn order_by_is_parsed_without_leaking_into_search_text() {
        let parsed = parse_form_picker_query(
            "%data acme %order_by row_display_columns asc",
            &query_context(),
        );

        assert_eq!(parsed.free_query, "acme");
        assert_eq!(parsed.order.column, "row_display_columns");
        assert_eq!(parsed.order.direction, SearchOrderDirection::Asc);
        assert!(parsed.order_error.is_none());
    }

    #[test]
    fn order_by_rejects_unknown_direction() {
        let parsed = parse_form_picker_query("%order_by created_at sideways", &query_context());

        assert!(
            parsed
                .order_error
                .is_some_and(|error| error.contains("asc or desc"))
        );
    }

    #[test]
    fn target_scope_switches_search_to_referenced_table() {
        let parsed = parse_form_picker_query("%target customer_id", &query_context());

        assert_eq!(parsed.table_filter.as_deref(), Some("customer"));
        assert_eq!(parsed.target_column.as_deref(), Some("customer_id"));
        assert!(parsed.must.is_empty());
        assert!(parsed.free_query.is_empty());
    }

    #[test]
    fn target_column_scope_builds_backend_constraint() {
        let parsed = parse_form_picker_query("%target customer_id %name acme", &query_context());

        assert_eq!(parsed.table_filter.as_deref(), Some("customer"));
        assert_eq!(parsed.must.len(), 1);
        assert_eq!(parsed.must[0].column, "name");
        assert_eq!(parsed.must[0].query, "acme");
        assert_eq!(parsed.must[0].mode, MatchMode::Fuzzy as i32);
    }

    #[test]
    fn target_mode_column_data_scope_uses_target_table_columns() {
        let parsed = parse_form_picker_query(
            "%target customer_id %column city bratislava",
            &query_context(),
        );

        assert_eq!(parsed.table_filter.as_deref(), Some("customer"));
        assert_eq!(parsed.must.len(), 1);
        assert_eq!(parsed.must[0].column, "city");
        assert_eq!(parsed.must[0].query, "bratislava");
        assert_eq!(parsed.must[0].mode, MatchMode::Fuzzy as i32);
        assert_eq!(parsed.column_filters, vec!["city"]);
        assert!(parsed.free_query.is_empty());
    }

    #[test]
    fn target_mode_data_scope_searches_target_table_free_text() {
        let parsed = parse_form_picker_query("%target customer_id %data acme", &query_context());

        assert_eq!(parsed.table_filter.as_deref(), Some("customer"));
        assert!(parsed.must.is_empty());
        assert_eq!(parsed.free_query, "acme");
    }

    #[test]
    fn target_mode_numeric_data_scope_searches_all_target_table_text() {
        let parsed = parse_form_picker_query("%target customer_id %data 42", &query_context());

        assert_eq!(parsed.table_filter.as_deref(), Some("customer"));
        assert!(parsed.must.is_empty());
        assert_eq!(parsed.free_query, "42");
        assert!(!parsed.target_id_query);
    }

    #[test]
    fn table_mode_numeric_data_scope_searches_all_table_text() {
        let parsed = parse_form_picker_query("%table customer %data 42", &query_context());

        assert_eq!(parsed.table_filter.as_deref(), Some("customer"));
        assert!(parsed.must.is_empty());
        assert_eq!(parsed.free_query, "42");
        assert!(!parsed.target_id_query);
    }

    #[test]
    fn colon_number_searches_row_id_without_explicit_scope() {
        let parsed = parse_form_picker_query(":42", &query_context());

        assert!(parsed.free_query.is_empty());
        assert_eq!(parsed.must.len(), 1);
        assert_eq!(parsed.must[0].column, "id");
        assert_eq!(parsed.must[0].query, "42");
        assert_eq!(parsed.must[0].mode, MatchMode::Exact as i32);
        assert!(parsed.target_id_query);
    }

    #[test]
    fn colon_number_in_table_mode_searches_row_id() {
        let parsed = parse_form_picker_query("%table customer :42", &query_context());

        assert_eq!(parsed.table_filter.as_deref(), Some("customer"));
        assert!(parsed.free_query.is_empty());
        assert_eq!(parsed.must.len(), 1);
        assert_eq!(parsed.must[0].column, "id");
        assert_eq!(parsed.must[0].query, "42");
        assert_eq!(parsed.must[0].mode, MatchMode::Exact as i32);
        assert!(parsed.target_id_query);
    }

    #[test]
    fn data_scope_keeps_colon_number_as_freeform_search_text() {
        let parsed = parse_form_picker_query("%data :42", &query_context());

        assert!(parsed.must.is_empty());
        assert_eq!(parsed.free_query, ":42");
        assert!(!parsed.target_id_query);
    }

    #[test]
    fn target_mode_plain_text_searches_target_table_free_text() {
        let parsed = parse_form_picker_query("%target customer_id acme", &query_context());

        assert_eq!(parsed.table_filter.as_deref(), Some("customer"));
        assert!(parsed.must.is_empty());
        assert_eq!(parsed.free_query, "acme");
    }

    #[test]
    fn target_column_scope_requests_options_before_search_value() {
        assert!(target_column_scope_needs_options(
            "%target customer_id %column"
        ));
        assert!(target_column_scope_needs_options(
            "%target customer_id %column name"
        ));
        assert!(!target_column_scope_needs_options(
            "%target customer_id %column name "
        ));
        assert!(!target_column_scope_needs_options(
            "%target customer_id %column name acme"
        ));
    }

    #[test]
    fn target_column_scope_after_column_space_is_row_search() {
        let parsed = parse_form_picker_query("%target customer_id %column city ", &query_context());

        assert_eq!(parsed.table_filter.as_deref(), Some("customer"));
        assert!(parsed.must.is_empty());
        assert_eq!(parsed.column_filters, vec!["city"]);
        assert!(!target_column_scope_needs_options(
            "%target customer_id %column city "
        ));
    }

    #[test]
    fn bare_number_in_target_mode_searches_target_id() {
        let parsed = parse_form_picker_query("%target customer_id 42", &query_context());

        assert_eq!(parsed.table_filter.as_deref(), Some("customer"));
        assert!(parsed.free_query.is_empty());
        assert_eq!(parsed.must.len(), 1);
        assert_eq!(parsed.must[0].column, "id");
        assert_eq!(parsed.must[0].query, "42");
        assert_eq!(parsed.must[0].mode, MatchMode::Exact as i32);
    }

    #[test]
    fn parse_form_row_command_accepts_bare_number() {
        assert_eq!(parse_form_row_command("5000", true), Some(5000));
    }

    #[test]
    fn parse_form_row_command_accepts_optional_colon_prefix() {
        assert_eq!(parse_form_row_command(":5000", true), Some(5000));
    }

    #[test]
    fn parse_form_row_command_rejects_non_numeric_commands() {
        assert_eq!(parse_form_row_command("w", true), None);
        assert_eq!(parse_form_row_command("5000 extra", true), None);
        assert_eq!(parse_form_row_command("", true), None);
    }

    #[test]
    fn parse_form_row_command_requires_colon_when_bare_numbers_are_disabled() {
        assert_eq!(parse_form_row_command("5000", false), None);
        assert_eq!(parse_form_row_command(":5000", false), Some(5000));
    }
}
