use anyhow::{Context, Result};
use common::proto::komp_ac::table_definition::MoneyRounding;
use common::proto::komp_ac::table_script::{
    GetTableScriptsResponse, ScriptDependency as PbScriptDependency, StoredTableScript,
};
use common::script_operations::{AggregateOperation, LedgerEffectOperation};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone)]
pub struct TableScript {
    pub id: i64,
    pub target_column: String,
    pub target_column_type: String,
    pub script: String,
    pub description: String,
    pub dependencies: Vec<ScriptDependency>,
    pub client_evaluable: bool,
}

#[derive(Debug, Clone)]
pub struct ScriptDependency {
    pub target_table: String,
    /// The field of the current row holding the referenced row's id: the link
    /// this dependency travels, resolved when the script was saved. Empty when
    /// no link is travelled -- a self-reference, or an aggregate.
    pub link_column: String,
    /// The first argument exactly as the script wrote it. The Steel runtime
    /// asks for its inputs by this text, so it keys the context.
    pub name_in_script: String,
    pub kind: ScriptDependencyKind,
}

#[derive(Debug, Clone)]
pub enum ScriptDependencyKind {
    ColumnAccess {
        column: String,
    },
    RelatedAggregate {
        operation: AggregateOperation,
        column: Option<String>,
        via_table: String,
    },
    LedgerEffect {
        operation: LedgerEffectOperation,
        column: String,
    },
}

#[derive(Debug, Clone)]
pub struct HydratedScriptValue {
    pub value: String,
    pub field_type: Option<String>,
    pub currency: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct ScriptDependencyCache {
    pub column_values: HashMap<(String, i64, String), HydratedScriptValue>,
    pub aggregate_values:
        HashMap<(AggregateOperation, String, String, String), HydratedScriptValue>,
}

pub fn scripts_from_response(value: GetTableScriptsResponse) -> Result<Vec<TableScript>> {
    value
        .scripts
        .into_iter()
        .map(TableScript::try_from)
        .collect()
}

impl TryFrom<StoredTableScript> for TableScript {
    type Error = anyhow::Error;

    fn try_from(value: StoredTableScript) -> Result<Self> {
        let dependencies: Vec<ScriptDependency> = value
            .dependencies
            .into_iter()
            .map(ScriptDependency::try_from)
            .collect::<Result<_>>()?;
        let client_evaluable = dependencies.iter().all(|dep| {
            matches!(
                dep.kind,
                ScriptDependencyKind::ColumnAccess { .. }
                    | ScriptDependencyKind::RelatedAggregate { .. }
                    | ScriptDependencyKind::LedgerEffect { .. }
            )
        });

        Ok(Self {
            id: value.id,
            target_column: value.target_column,
            target_column_type: value.target_column_type,
            script: value.script,
            description: value.description,
            dependencies,
            client_evaluable,
        })
    }
}

impl TryFrom<PbScriptDependency> for ScriptDependency {
    type Error = anyhow::Error;

    fn try_from(value: PbScriptDependency) -> Result<Self> {
        use common::proto::komp_ac::table_script::{
            ScriptDependencyKind as ProtoDependencyKind, script_dependency::Operation,
        };
        let kind = match (
            ProtoDependencyKind::try_from(value.dependency_type),
            value.operation,
        ) {
            (
                Ok(ProtoDependencyKind::RelatedAggregate),
                Some(Operation::AggregateOperation(operation)),
            ) => {
                let operation = AggregateOperation::try_from(operation)?;
                let column = (!value.column.is_empty()).then_some(value.column);
                if matches!(
                    operation,
                    AggregateOperation::CountRows | AggregateOperation::Exists
                ) != column.is_none()
                {
                    anyhow::bail!("Aggregate '{operation}' has invalid column arguments");
                }
                ScriptDependencyKind::RelatedAggregate {
                    operation,
                    column,
                    via_table: value.via_table,
                }
            }
            (Ok(ProtoDependencyKind::ColumnAccess), None) => ScriptDependencyKind::ColumnAccess {
                column: value.column,
            },
            (
                Ok(ProtoDependencyKind::LedgerEffect),
                Some(Operation::LedgerOperation(operation)),
            ) => ScriptDependencyKind::LedgerEffect {
                operation: LedgerEffectOperation::try_from(operation)?,
                column: value.column,
            },
            _ => anyhow::bail!("Invalid script dependency kind or operation"),
        };

        Ok(Self {
            target_table: value.target_table,
            link_column: value.link_column,
            name_in_script: value.name_in_script,
            kind,
        })
    }
}

pub fn prepare_client_script_context(
    script: &TableScript,
    current_table: &str,
    row_data: &HashMap<String, String>,
    dependency_cache: &ScriptDependencyCache,
    table_column_types: &HashMap<String, HashMap<String, String>>,
    table_column_currencies: &HashMap<String, HashMap<String, String>>,
) -> std::result::Result<common::steel::client_runtime::ClientSteelContext, String> {
    let mut column_values = HashMap::new();
    let mut aggregate_values = HashMap::new();

    for dependency in &script.dependencies {
        match &dependency.kind {
            ScriptDependencyKind::ColumnAccess { column } => {
                let (value, field_type, currency) = if dependency.target_table == current_table {
                    let field_type = table_column_types
                        .get(&dependency.target_table)
                        .and_then(|columns| columns.get(column))
                        .ok_or_else(|| {
                            format!(
                                "Declared script input '{}.{}' has no type metadata",
                                dependency.target_table, column
                            )
                        })?;
                    (
                        row_data.get(column).cloned().ok_or_else(|| {
                            format!(
                                "Declared script input '{}.{}' is missing from the row snapshot",
                                dependency.target_table, column
                            )
                        })?,
                        field_type.as_str(),
                        table_column_currencies
                            .get(&dependency.target_table)
                            .and_then(|columns| columns.get(column))
                            .map(String::as_str),
                    )
                } else {
                    let foreign_key = dependency.link_column.clone();
                    let row_id = row_data
                        .get(&foreign_key)
                        .ok_or_else(|| {
                            format!(
                                "Declared script input '{}.{}' requires missing foreign key '{}'",
                                dependency.target_table, column, foreign_key
                            )
                        })?
                        .parse::<i64>()
                        .map_err(|_| {
                            format!("Foreign key '{}' is not a valid row id", foreign_key)
                        })?;
                    let hydrated = dependency_cache
                        .column_values
                        .get(&(dependency.target_table.clone(), row_id, column.clone()))
                        .ok_or_else(|| {
                            format!(
                                "Related value is not hydrated: {}.{} for row {}",
                                dependency.target_table, column, row_id
                            )
                        })?;
                    (
                        hydrated.value.clone(),
                        hydrated.field_type.as_deref().ok_or_else(|| {
                            format!(
                                "Hydrated script input '{}.{}' has no type metadata",
                                dependency.target_table, column
                            )
                        })?,
                        hydrated.currency.as_deref(),
                    )
                };
                if common::steel::client_runtime::is_prohibited_type(field_type) {
                    return Err(format!(
                        "Script input '{}.{}' has a prohibited type",
                        dependency.target_table, column
                    ));
                }

                let value = common::steel::client_runtime::script_value(
                    &value,
                    Some(field_type),
                    currency,
                )?;
                column_values.insert((dependency.name_in_script.clone(), column.clone()), value);
            }
            ScriptDependencyKind::RelatedAggregate {
                operation,
                column,
                via_table,
            } => {
                let valid_arguments = match operation {
                    AggregateOperation::CountRows | AggregateOperation::Exists => column.is_none(),
                    AggregateOperation::Sum
                    | AggregateOperation::Min
                    | AggregateOperation::Max
                    | AggregateOperation::Count
                    | AggregateOperation::CountDistinct
                    | AggregateOperation::Any
                    | AggregateOperation::All => column.is_some(),
                };
                if !valid_arguments {
                    return Err(format!(
                        "Aggregate '{}' has invalid column arguments",
                        operation
                    ));
                }

                let column_name = column.as_deref().unwrap_or("");
                let hydrated = dependency_cache
                    .aggregate_values
                    .get(&(
                        *operation,
                        dependency.target_table.clone(),
                        column_name.to_string(),
                        via_table.clone(),
                    ))
                    .ok_or_else(|| {
                        format!(
                            "Aggregate value is not hydrated: {}({}.{} via {})",
                            operation, dependency.target_table, column_name, via_table
                        )
                    })?;

                let field_type = hydrated.field_type.as_deref();

                let value = if !hydrated.value.is_empty()
                    && matches!(
                        operation,
                        AggregateOperation::Sum | AggregateOperation::Min | AggregateOperation::Max
                    )
                    && field_type.is_some_and(|field_type| {
                        common::steel::client_runtime::normalize_data_type(field_type) == "MONEY"
                    }) {
                    common::steel::client_runtime::script_value(
                        &hydrated.value,
                        field_type,
                        hydrated.currency.as_deref(),
                    )?
                } else {
                    common::steel::client_runtime::ScriptValue::Plain(hydrated.value.clone())
                };
                aggregate_values.insert(
                    (
                        *operation,
                        dependency.target_table.clone(),
                        column.clone().unwrap_or_default(),
                        via_table.clone(),
                    ),
                    value,
                );
            }
            ScriptDependencyKind::LedgerEffect { .. } => {}
        }
    }

    let target_money_currency = if common::steel::client_runtime::normalize_data_type(
        &script.target_column_type,
    ) == "MONEY"
    {
        Some(
            table_column_currencies
                .get(current_table)
                .and_then(|columns| columns.get(&script.target_column))
                .cloned()
                .ok_or_else(|| "Money target column has no currency".to_string())?,
        )
    } else {
        None
    };

    Ok(common::steel::client_runtime::ClientSteelContext::new(
        column_values,
        aggregate_values,
        row_data.keys().cloned().collect(),
        target_money_currency,
    ))
}

impl ScriptDependencyCache {
    pub fn from_response(
        response: common::proto::komp_ac::table_script::HydrateScriptDependenciesResponse,
    ) -> Result<Self> {
        let mut cache = Self::default();
        for column in response.columns {
            cache.column_values.insert(
                (column.target_table, column.row_id, column.column),
                HydratedScriptValue {
                    value: column.value,
                    field_type: (!column.field_type.is_empty()).then_some(column.field_type),
                    currency: (!column.currency.is_empty()).then_some(column.currency),
                },
            );
        }
        for aggregate in response.aggregates {
            let operation = AggregateOperation::try_from(aggregate.operation)?;
            if matches!(
                operation,
                AggregateOperation::CountRows | AggregateOperation::Exists
            ) != aggregate.column.is_empty()
            {
                anyhow::bail!("Hydrated aggregate '{operation}' has invalid column arguments");
            }
            cache.aggregate_values.insert(
                (
                    operation,
                    aggregate.target_table,
                    aggregate.column,
                    aggregate.via_table,
                ),
                HydratedScriptValue {
                    value: aggregate.value,
                    field_type: (!aggregate.field_type.is_empty()).then_some(aggregate.field_type),
                    currency: (!aggregate.currency.is_empty()).then_some(aggregate.currency),
                },
            );
        }
        Ok(cache)
    }
}

/// Adds computed targets to a write without submitting unrelated stored fields.
/// Updates evaluate against the stored row overlaid with the pending changes.
pub async fn populate_script_values(
    client: &mut crate::grpc::GrpcClient,
    request: &mut common::proto::komp_ac::tables_data::PostTableDataRequest,
    row_id: Option<i64>,
    schema: &common::proto::komp_ac::table_structure::TableStructureResponse,
) -> Result<()> {
    let scripts = scripts_from_response(
        client
            .get_table_scripts(request.profile_name.clone(), request.table_name.clone())
            .await?,
    )?;
    if scripts.is_empty() {
        return Ok(());
    }
    let details = client
        .get_profile_details(request.profile_name.clone())
        .await?;
    let mut row_data = if let Some(id) = row_id {
        client
            .get_table_data(request.profile_name.clone(), request.table_name.clone(), id)
            .await?
            .data
    } else {
        HashMap::new()
    };
    let stored_row = row_data.clone();
    overlay_request_values(&mut row_data, &request.data)?;
    let sources = details
        .tables
        .iter()
        .find(|table| table.name == request.table_name)
        .map(linked_value_sources)
        .unwrap_or_default();
    let accepted_links = request
        .data
        .iter()
        .filter(|(_, value)| matches!(value.kind, Some(prost_types::value::Kind::StructValue(_))))
        .map(|(name, _)| name.clone())
        .collect();
    let linked_values = saved_linked_values(
        client,
        &request.profile_name,
        &sources,
        &stored_row,
        &row_data,
        &accepted_links,
    )
    .await?;
    row_data.extend(linked_values);
    for column in &schema.columns {
        row_data.entry(column.name.clone()).or_default();
    }
    for script in &scripts {
        row_data.entry(script.target_column.clone()).or_default();
    }

    let needs_hydration =
        scripts
            .iter()
            .flat_map(|script| &script.dependencies)
            .any(|dependency| {
                matches!(
                    dependency.kind,
                    ScriptDependencyKind::RelatedAggregate { .. }
                ) || matches!(dependency.kind, ScriptDependencyKind::ColumnAccess { .. })
                    && dependency.target_table != request.table_name
            });
    let cache = if needs_hydration {
        ScriptDependencyCache::from_response(
            client
                .hydrate_script_dependencies(
                    request.profile_name.clone(),
                    request.table_name.clone(),
                    row_id.unwrap_or(0),
                    row_data.clone(),
                )
                .await?,
        )?
    } else {
        ScriptDependencyCache::default()
    };
    let table_name = request.table_name.clone();
    let updates = tokio::task::spawn_blocking(move || {
        calculate_script_values(&table_name, &scripts, row_data, &cache, &details.tables)
    })
    .await
    .context("Script calculation worker failed")??;

    let sql_types: HashMap<_, _> = schema
        .columns
        .iter()
        .map(|column| (column.name.as_str(), column.data_type.as_str()))
        .collect();
    let updates = updates
        .into_iter()
        .map(|(column, value)| {
            let sql_type = sql_types.get(column.as_str()).ok_or_else(|| {
                anyhow::anyhow!("Script target '{column}' is missing from the table structure")
            })?;
            crate::value::convert_input_value(&value, sql_type, &column)
                .map(|value| (column, value))
                .map_err(anyhow::Error::msg)
        })
        .collect::<Result<HashMap<_, _>>>()?;
    request.data.extend(updates);
    Ok(())
}

/// A link and the columns its row copies from the linked row.
#[derive(Debug, Clone, PartialEq)]
pub struct LinkedValueSource {
    pub link_column: String,
    pub target_table: String,
    /// (copied column, column of the linked row) pairs.
    pub columns: Vec<(String, String)>,
}

/// The table's links that copy values from their linked rows.
pub fn linked_value_sources(
    table: &common::proto::komp_ac::table_definition::TableDetail,
) -> Vec<LinkedValueSource> {
    table
        .columns
        .iter()
        .filter_map(|column| {
            let field_type = column.field_type.trim();
            let target_table = field_type
                .get(..5)
                .filter(|prefix| prefix.eq_ignore_ascii_case("link("))
                .and_then(|_| field_type[5..].strip_suffix(')'))?
                .trim()
                .to_string();
            let columns = table
                .columns
                .iter()
                .filter_map(|output| {
                    let linked = output.linked_value.as_ref()?;
                    (linked.link_column == column.name)
                        .then(|| (output.name.clone(), linked.source_column.clone()))
                })
                .collect::<Vec<_>>();
            (!columns.is_empty()).then(|| LinkedValueSource {
                link_column: column.name.clone(),
                target_table,
                columns,
            })
        })
        .collect()
}

/// Where a write takes a link's copied values from.
#[derive(Debug, Clone, Copy, PartialEq)]
enum CopiedFrom {
    StoredRow,
    LinkedRow(i64),
    Nothing,
}

/// The server copies again only for a link that changes to another row or is
/// emptied, or whose selection names an accepted version; others keep their values.
fn copied_from(
    source: &LinkedValueSource,
    stored_row: &HashMap<String, String>,
    row_data: &HashMap<String, String>,
    accepted_links: &HashSet<String>,
) -> CopiedFrom {
    let id = |row: &HashMap<String, String>| {
        row.get(&source.link_column)
            .and_then(|value| value.trim().parse::<i64>().ok())
            .filter(|id| *id > 0)
    };
    let selected = id(row_data);
    if !accepted_links.contains(&source.link_column) && selected == id(stored_row) {
        return CopiedFrom::StoredRow;
    }
    selected.map_or(CopiedFrom::Nothing, CopiedFrom::LinkedRow)
}

/// A value the linked row does not return keeps its stored value.
fn copied_values(
    source: &LinkedValueSource,
    from: CopiedFrom,
    stored_row: &HashMap<String, String>,
    linked_row: &HashMap<String, String>,
) -> Vec<(String, String)> {
    source
        .columns
        .iter()
        .map(|(output, linked)| {
            let stored = || stored_row.get(output).cloned().unwrap_or_default();
            let value = match from {
                CopiedFrom::StoredRow => stored(),
                CopiedFrom::LinkedRow(_) => linked_row.get(linked).cloned().unwrap_or_else(stored),
                CopiedFrom::Nothing => String::new(),
            };
            (output.clone(), value)
        })
        .collect()
}

/// The copied values the server stores on a write, keyed by copied column, so
/// scripts calculate from them as the server does. `accepted_links` names the
/// links whose selection carries an accepted version.
pub async fn saved_linked_values(
    client: &mut crate::grpc::GrpcClient,
    profile_name: &str,
    sources: &[LinkedValueSource],
    stored_row: &HashMap<String, String>,
    row_data: &HashMap<String, String>,
    accepted_links: &HashSet<String>,
) -> Result<HashMap<String, String>> {
    let mut values = HashMap::new();
    for source in sources {
        let from = copied_from(source, stored_row, row_data, accepted_links);
        let linked_row = match from {
            CopiedFrom::LinkedRow(id) => {
                client
                    .get_table_data_version(
                        profile_name.to_string(),
                        source.target_table.clone(),
                        id,
                        0,
                    )
                    .await
                    .with_context(|| {
                        format!("Could not load the row linked by '{}'", source.link_column)
                    })?
                    .data
            }
            CopiedFrom::StoredRow | CopiedFrom::Nothing => HashMap::new(),
        };
        values.extend(copied_values(source, from, stored_row, &linked_row));
    }
    Ok(values)
}

fn overlay_request_values(
    row_data: &mut HashMap<String, String>,
    data: &HashMap<String, prost_types::Value>,
) -> Result<()> {
    use prost_types::value::Kind;
    for (name, value) in data {
        let value = match &value.kind {
            None | Some(Kind::NullValue(_)) => String::new(),
            Some(Kind::StringValue(value)) => value.clone(),
            Some(Kind::BoolValue(value)) => value.to_string(),
            Some(Kind::NumberValue(value)) if value.is_finite() => value.to_string(),
            Some(Kind::StructValue(selection)) => {
                let Some(Kind::StringValue(id)) = selection
                    .fields
                    .get("id")
                    .and_then(|value| value.kind.as_ref())
                else {
                    anyhow::bail!("Link '{name}' has no selected row ID");
                };
                let parsed = id.parse::<i64>().context("Invalid selected row ID")?;
                anyhow::ensure!(parsed > 0, "Selected row ID must be positive");
                id.clone()
            }
            _ => anyhow::bail!("Script input '{name}' must be a scalar or a selected link"),
        };
        row_data.insert(name.clone(), value);
    }
    Ok(())
}

fn calculate_script_values(
    table_name: &str,
    scripts: &[TableScript],
    row_data: HashMap<String, String>,
    cache: &ScriptDependencyCache,
    tables: &[common::proto::komp_ac::table_definition::TableDetail],
) -> Result<HashMap<String, String>> {
    let types = tables
        .iter()
        .map(|table| {
            (
                table.name.clone(),
                table
                    .columns
                    .iter()
                    .map(|column| (column.name.clone(), column.field_type.clone()))
                    .collect(),
            )
        })
        .collect();
    let currencies = tables
        .iter()
        .map(|table| {
            (
                table.name.clone(),
                table
                    .columns
                    .iter()
                    .filter(|column| !column.currency.is_empty())
                    .map(|column| (column.name.clone(), column.currency.clone()))
                    .collect(),
            )
        })
        .collect();
    let table = tables
        .iter()
        .find(|table| table.name == table_name)
        .ok_or_else(|| anyhow::anyhow!("No column metadata for scripted table '{table_name}'"))?;
    let rounding = table
        .columns
        .iter()
        .map(|column| {
            MoneyRounding::try_from(column.rounding)
                .map(|rounding| (column.name.clone(), rounding))
                .map_err(anyhow::Error::from)
        })
        .collect::<Result<HashMap<_, _>>>()?;
    calculate_script_field_updates(
        table_name, scripts, row_data, cache, &types, &currencies, &rounding,
    )
}

/// Evaluates dependent targets until an error-free pass leaves all values stable.
/// No computed values are returned on failure or when the pass limit is reached.
pub fn calculate_script_field_updates(
    table_name: &str,
    scripts: &[TableScript],
    mut row_data: HashMap<String, String>,
    cache: &ScriptDependencyCache,
    types: &HashMap<String, HashMap<String, String>>,
    currencies: &HashMap<String, HashMap<String, String>>,
    rounding: &HashMap<String, MoneyRounding>,
) -> Result<HashMap<String, String>> {
    // Columns the row has not stored yet, such as hidden ones on a new row, start empty.
    for column in types.get(table_name).into_iter().flat_map(HashMap::keys) {
        row_data.entry(column.clone()).or_default();
    }
    for script in scripts {
        row_data.entry(script.target_column.clone()).or_default();
    }
    for _ in 0..scripts.len().max(1) * 3 {
        let mut changed = false;
        let mut errors = Vec::new();
        for script in scripts {
            let result = prepare_client_script_context(
                script,
                table_name,
                &row_data,
                cache,
                types,
                currencies,
            )
            .and_then(|context| {
                common::steel::client_runtime::execute_client_script_typed(
                    &script.script,
                    table_name,
                    context.with_money_rounding(
                        *rounding.get(script.target_column.as_str()).ok_or_else(|| {
                            format!(
                                "No column metadata for script target '{}'",
                                script.target_column
                            )
                        })?,
                    ),
                )
            });
            match result {
                Ok(Some(value)) => {
                    if row_data.get(&script.target_column) != Some(&value) {
                        row_data.insert(script.target_column.clone(), value);
                        changed = true;
                    }
                }
                Ok(None) => errors.push(format!(
                    "Script for '{}' returned no value",
                    script.target_column
                )),
                Err(error) => {
                    errors.push(format!("Script for '{}': {error}", script.target_column))
                }
            }
        }
        if !changed {
            anyhow::ensure!(errors.is_empty(), "{}", errors.join("; "));
            return scripts
                .iter()
                .map(|script| {
                    Ok((
                        script.target_column.clone(),
                        row_data[&script.target_column].clone(),
                    ))
                })
                .collect();
        }
    }
    anyhow::bail!("Script calculations did not converge for '{table_name}'")
}

/// Serializable inputs for local form recomputation. Loading refreshes external
/// dependencies; evaluation itself never reads or writes the database.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct ScriptPreviewSnapshot {
    table_name: String,
    scripts: GetTableScriptsResponse,
    tables: Vec<common::proto::komp_ac::table_definition::TableDetail>,
    dependencies: common::proto::komp_ac::table_script::HydrateScriptDependenciesResponse,
    row_data: HashMap<String, String>,
}

pub async fn load_script_preview(
    client: &mut crate::grpc::GrpcClient,
    profile_name: String,
    table_name: String,
    row_id: Option<i64>,
    row_data: HashMap<String, String>,
) -> Result<ScriptPreviewSnapshot> {
    let scripts = client
        .get_table_scripts(profile_name.clone(), table_name.clone())
        .await?;
    let parsed = scripts_from_response(scripts.clone())?;
    let needs_hydration = parsed
        .iter()
        .flat_map(|script| &script.dependencies)
        .any(|dependency| {
            matches!(dependency.kind, ScriptDependencyKind::RelatedAggregate { .. })
                || matches!(dependency.kind, ScriptDependencyKind::ColumnAccess { .. })
                    && dependency.target_table != table_name
        });
    let tables = if parsed.is_empty() {
        Vec::new()
    } else {
        client.get_profile_details(profile_name.clone()).await?.tables
    };
    let mut complete_row = if !parsed.is_empty() {
        if let Some(id) = row_id {
            client.get_table_data(profile_name.clone(), table_name.clone(), id).await?.data
        } else {
            HashMap::new()
        }
    } else {
        HashMap::new()
    };
    complete_row.extend(row_data);
    let dependencies = if needs_hydration {
        client
            .hydrate_script_dependencies(profile_name, table_name.clone(), row_id.unwrap_or(0), complete_row.clone())
            .await?
    } else {
        Default::default()
    };
    Ok(ScriptPreviewSnapshot {
        table_name,
        scripts,
        tables,
        dependencies,
        row_data: complete_row,
    })
}

pub fn evaluate_script_preview(
    snapshot: ScriptPreviewSnapshot,
    row_data: HashMap<String, String>,
) -> Result<HashMap<String, String>> {
    let scripts = scripts_from_response(snapshot.scripts)?;
    if scripts.is_empty() {
        return Ok(HashMap::new());
    }
    let cache = ScriptDependencyCache::from_response(snapshot.dependencies)?;
    let mut complete_row = snapshot.row_data;
    complete_row.extend(row_data);
    calculate_script_values(
        &snapshot.table_name, &scripts, complete_row, &cache, &snapshot.tables,
    )
}

#[cfg(test)]
#[path = "scripts_preview_tests.rs"]
mod preview_tests;
