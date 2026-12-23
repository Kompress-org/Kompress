use anyhow::{Context, Result};
use common::blueprint::ScriptEnforcement;
use common::field_type::FieldType;
use common::proto::kompress::common::{CellWrite, cell_write::Operation};
use common::proto::kompress::table_definition::MoneyRounding;
use common::proto::kompress::table_script::{
    GetTableScriptsResponse, ScriptDependency as PbScriptDependency, StoredTableScript,
};
use common::script_operations::{AggregateOperation, LedgerEffectOperation};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone)]
pub struct TableScript {
    pub id: i64,
    pub target_column: String,
    pub target_column_type: FieldType,
    pub script: String,
    pub description: String,
    /// The equation shown for the script; empty for one stored without.
    pub display_equation: String,
    pub dependencies: Vec<ScriptDependency>,
    pub client_evaluable: bool,
    pub enforcement: ScriptEnforcement,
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
    pub value: common::proto::kompress::common::CellValue,
    pub field_type: Option<FieldType>,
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
            target_column_type: FieldType::parse(&value.target_column_type)?,
            script: value.script,
            description: value.description,
            display_equation: value.display_equation,
            dependencies,
            client_evaluable,
            enforcement: ScriptEnforcement::from_proto(value.enforcement)
                .context("Invalid table script enforcement")?,
        })
    }
}

impl TryFrom<PbScriptDependency> for ScriptDependency {
    type Error = anyhow::Error;

    fn try_from(value: PbScriptDependency) -> Result<Self> {
        use common::proto::kompress::table_script::{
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
    table_column_types: &HashMap<String, HashMap<String, FieldType>>,
    table_column_currencies: &HashMap<String, HashMap<String, String>>,
) -> std::result::Result<common::steel::client_runtime::ClientSteelContext, String> {
    let mut own_column_values = HashMap::new();
    let mut column_values = HashMap::new();
    let mut aggregate_values = HashMap::new();

    for dependency in &script.dependencies {
        match &dependency.kind {
            ScriptDependencyKind::ColumnAccess { column } => {
                if dependency.link_column.is_empty() {
                    let field_type = table_column_types
                        .get(&dependency.target_table)
                        .and_then(|columns| columns.get(column))
                        .ok_or_else(|| {
                            format!(
                                "Declared script input '{}.{}' has no type metadata",
                                dependency.target_table, column
                            )
                        })?;
                    if common::steel::client_runtime::is_prohibited_type(field_type) {
                        return Err(format!("Script input '{}.{}' has a prohibited type", dependency.target_table, column));
                    }
                    let raw = row_data.get(column).cloned().unwrap_or_default();
                    let value = common::steel::ScriptValue::from_input(
                        &raw, field_type,
                        table_column_currencies
                            .get(&dependency.target_table)
                            .and_then(|columns| columns.get(column))
                            .map(String::as_str),
                    )?;
                    own_column_values.insert(column.clone(), value);
                } else {
                    let foreign_key = dependency.link_column.clone();
                    let raw_link = row_data.get(&foreign_key).map(String::as_str).unwrap_or("");
                    if raw_link.is_empty() {
                        column_values.insert((dependency.name_in_script.clone(), column.clone()), common::steel::ScriptValue::Empty);
                        continue;
                    }
                    let row_id = raw_link.parse::<i64>()
                        .map_err(|_| format!("Foreign key '{}' is not a valid row id", foreign_key))?;
                    let hydrated = dependency_cache
                        .column_values
                        .get(&(dependency.target_table.clone(), row_id, column.clone()))
                        .ok_or_else(|| {
                            format!(
                                "Related value is not hydrated: {}.{} for row {}",
                                dependency.target_table, column, row_id
                            )
                        })?;
                    let field_type = hydrated.field_type.as_ref().ok_or_else(|| "Hydrated script input has no type metadata".to_string())?;
                    if common::steel::client_runtime::is_prohibited_type(field_type) {
                        return Err("Hydrated script input has a prohibited type".into());
                    }
                    let value = common::steel::ScriptValue::from_cell(&hydrated.value, Some(field_type))?;
                    column_values.insert((dependency.name_in_script.clone(), column.clone()), value);
                }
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

                // A count is a number whatever column it counts.
                let counts = matches!(
                    operation,
                    AggregateOperation::CountRows | AggregateOperation::Count | AggregateOperation::CountDistinct
                );
                let field_type = if counts { None } else { hydrated.field_type.as_ref() };
                let value = common::steel::ScriptValue::from_cell(&hydrated.value, field_type)?;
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

    let target_currency = table_column_currencies
        .get(current_table)
        .and_then(|columns| columns.get(&script.target_column))
        .cloned();
    if script.target_column_type.is_money() && target_currency.is_none() {
        return Err("Money target column has no currency".to_string());
    }

    Ok(common::steel::client_runtime::ClientSteelContext::new(
        column_values,
        aggregate_values,
        row_data.keys().cloned().collect(),
        script.target_column_type.clone(),
        target_currency.filter(|code| !code.is_empty()),
    )
    .with_own_column_values(own_column_values)
    .with_target_column(current_table, &script.target_column))
}

impl ScriptDependencyCache {
    pub fn from_response(
        response: common::proto::kompress::table_script::HydrateScriptDependenciesResponse,
    ) -> Result<Self> {
        let mut cache = Self::default();
        for column in response.columns {
            cache.column_values.insert(
                (column.target_table, column.row_id, column.column),
                HydratedScriptValue {
                    value: column.value.ok_or_else(|| anyhow::anyhow!("Hydrated column has no value"))?,
                    field_type: Some(FieldType::parse(&column.field_type)?),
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
                    value: aggregate.value.ok_or_else(|| anyhow::anyhow!("Hydrated aggregate has no value"))?,
                    field_type: (!aggregate.field_type.is_empty())
                        .then(|| FieldType::parse(&aggregate.field_type))
                        .transpose()?,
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
    request: &mut common::proto::kompress::tables_data::PostTableDataRequest,
    row_id: Option<i64>,
    schema: &common::proto::kompress::table_structure::TableStructureResponse,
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
    let (mut row_data, mut overrides) = if let Some(id) = row_id {
        let stored = client
            .get_table_data(request.profile_name.clone(), request.table_name.clone(), id)
            .await?;
        (stored.data, ValueWrites::from_stored(&stored.value_overrides)?)
    } else {
        (HashMap::new(), ValueWrites::default())
    };
    let stored_row = row_data.clone();
    overrides.submitted = overlay_request_values(&mut row_data, &request.data)?;
    let sources = details
        .tables
        .iter()
        .find(|table| table.name == request.table_name)
        .map(linked_value_sources)
        .transpose()?
        .unwrap_or_default();
    for name in sources.iter().flat_map(|source| &source.columns)
        .filter(|column| column.overridable).map(|column| &column.output)
        .chain(scripts.iter().filter(|script| !script.enforcement.is_strict()).map(|script| &script.target_column))
    {
        if request.data.contains_key(name) && !overrides.submitted.contains_key(name) {
            anyhow::bail!("An explicit value mode is required for '{name}'");
        }
    }
    // Automatic targets can feed a strict calculation, but their wire intent
    // must remain untouched. Only strict targets submit a calculated result.
    let strict_targets = scripts.iter().filter(|script| script.enforcement.is_strict())
        .map(|script| script.target_column.clone()).collect::<HashSet<_>>();
    for target in &strict_targets {
        if overrides.submitted.contains_key(target) {
            anyhow::bail!("Cannot override strict result '{target}'");
        }
    }
    if strict_targets.is_empty() {
        return Ok(());
    }
    for column in &schema.columns {
        row_data.entry(column.name.clone()).or_default();
    }
    for script in &scripts {
        row_data.entry(script.target_column.clone()).or_default();
    }
    // Locked fields are displayed on the form but omitted from writes.
    for group in common::money_layout::money_groups(&schema.columns) {
        use common::proto::kompress::tables_data::resolve_row_currency_request::Link;
        let common::money_layout::CurrencyField::Source { name } = group.currency else { continue };
        let Some(source) = group.source_link else { continue };
        let link = row_data.get(&source).map(String::as_str).unwrap_or_default();
        if stored_row.get(&source).map(String::as_str) == Some(link) && stored_row.contains_key(&name) {
            continue;
        }
        let currency = if link.is_empty() {
            String::new()
        } else {
            let column = schema.columns.iter().find(|column| column.name == source)
                .ok_or_else(|| anyhow::anyhow!("Missing currency source '{source}'"))?;
            let link = if common::account_number::is_account_number_column(
                &FieldType::parse(&column.field_type)?, &column.generated_from,
            ) {
                Link::AccountNumber(link.to_string())
            } else {
                Link::LinkId(link.parse()?)
            };
            client.resolve_import_currency(&request.profile_name, &request.table_name, &name, link).await?
        };
        row_data.insert(name, currency);
    }
    let accepted_links = accepted_link_columns(&request.data);
    let mut touched_columns: HashSet<String> = request.data.keys().cloned().collect();
    let mut updates = HashMap::new();
    let metadata = std::sync::Arc::new(ScriptTableMetadata::from_tables(&request.table_name, &details.tables)?);
    let mut pending = ScriptWriteBatch { scripts, sources };
    while !pending.scripts.is_empty() {
        let batch = pending.take_ready(&request.table_name)?;
        let linked_values = saved_linked_values(
            client,
            &request.profile_name,
            &batch.sources,
            &stored_row,
            &row_data,
            &accepted_links,
            &overrides,
        )
        .await?;
        for (column, value) in linked_values {
            if stored_row.get(&column) != Some(&value) {
                touched_columns.insert(column.clone());
            }
            row_data.insert(column, value);
        }
        let scripts = select_scripts_for_write(
            batch.scripts,
            &request.table_name,
            row_id,
            &overrides.submitted,
            &overrides.stored_manual,
            &mut touched_columns,
        );
        if scripts.is_empty() {
            continue;
        }
        metadata.validate_money_inputs(&row_data, &request.data)?;
        let cache = if scripts_need_hydration(&scripts) {
            ScriptDependencyCache::from_response(
                client
                    .hydrate_script_dependencies(
                        request.profile_name.clone(),
                        request.table_name.clone(),
                        row_id.unwrap_or(0),
                        crate::value::convert_hydration_data(&row_data, schema).map_err(anyhow::Error::msg)?,
                    )
                    .await?,
            )?
        } else {
            ScriptDependencyCache::default()
        };
        let table_name = request.table_name.clone();
        let metadata = metadata.clone();
        let inputs = row_data.clone();
        let currencies = metadata.currencies_for_row(&table_name, &inputs);
        let calculated = tokio::task::spawn_blocking(move || {
            calculate_script_field_updates(
                &table_name, &scripts, inputs, &cache,
                &metadata.types, &currencies, &metadata.rounding,
            )
        })
        .await
        .context("Script calculation worker failed")??;
        if !pending.scripts.is_empty() {
            row_data.extend(calculated.clone());
        }
        updates.extend(calculated);
    }

    request.data.extend(strict_script_writes(updates, &strict_targets, &row_data, schema)?);
    Ok(())
}

fn strict_script_writes(
    updates: HashMap<String, String>,
    strict_targets: &HashSet<String>,
    row_data: &HashMap<String, String>,
    schema: &common::proto::kompress::table_structure::TableStructureResponse,
) -> Result<HashMap<String, CellWrite>> {
    let sql_types: HashMap<_, _> = schema
        .columns
        .iter()
        .map(|column| (column.name.as_str(), column))
        .collect();
    updates
        .into_iter()
        .filter(|(column, _)| strict_targets.contains(column))
        .map(|(column, value)| {
            let sql_type = sql_types.get(column.as_str()).ok_or_else(|| {
                anyhow::anyhow!("Script target '{column}' is missing from the table structure")
            })?;
            let currency = common::money_layout::row_currency(sql_type, |name| row_data.get(name).map(String::as_str));
            crate::value::convert_input_value(&value, common::proto::kompress::common::CellKind::try_from(sql_type.cell_kind)?, &FieldType::parse(&sql_type.field_type)?, currency, &column)
                .map(|value| (column, CellWrite::from(value)))
                .map_err(anyhow::Error::msg)
        })
        .collect()
}

/// A link and the columns its row copies from the linked row.
#[derive(Debug, Clone, PartialEq)]
pub struct LinkedValueSource {
    pub link_column: String,
    pub target_table: String,
    pub columns: Vec<CopiedColumn>,
}

/// A column of the row copied from a column of the linked row.
#[derive(Debug, Clone, PartialEq)]
pub struct CopiedColumn {
    pub output: String,
    pub source: String,
    /// The row may keep its own value instead of the copied one.
    pub overridable: bool,
}

/// A submitted choice for a calculated or copied field. Omission has no entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OverrideWrite {
    Automatic,
    Manual(String),
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ValueWrites {
    pub submitted: HashMap<String, OverrideWrite>,
    /// Saved automatic values keyed by every manually overridden field, even when blank.
    pub stored_manual: HashMap<String, String>,
}

impl ValueWrites {
    fn from_stored(values: &[common::proto::kompress::tables_data::ValueOverride]) -> Result<Self> {
        let mut writes = Self::default();
        for value in values {
            common::cell_input::override_source(value).map_err(anyhow::Error::msg)?;
            writes.stored_manual.insert(value.column.clone(), value.expected_value.clone());
        }
        Ok(writes)
    }
}

/// The table's links that copy values from their linked rows.
pub fn linked_value_sources(
    table: &common::proto::kompress::table_definition::TableDetail,
) -> Result<Vec<LinkedValueSource>> {
    let mut sources = Vec::new();
    for column in &table.columns {
        let field_type = FieldType::parse(&column.field_type)?;
        let Some(target_table) = field_type.link_target() else {
            continue;
        };
        let columns = table
            .columns
            .iter()
            .filter_map(|output| {
                let linked = output.linked_value.as_ref()?;
                (linked.link_column == column.name).then(|| CopiedColumn {
                    output: output.name.clone(),
                    source: linked.source_column.clone(),
                    overridable: linked.overridable,
                })
            })
            .collect::<Vec<_>>();
        if !columns.is_empty() {
            sources.push(LinkedValueSource {
                link_column: column.name.clone(),
                target_table: target_table.to_string(),
                columns,
            });
        }
    }
    Ok(sources)
}

/// Where a write takes a link's copied values from.
#[derive(Debug, Clone, Copy, PartialEq)]
enum CopiedFrom {
    StoredRow,
    LinkedRow(i64),
    Nothing,
}

fn linked_row_id(source: &LinkedValueSource, row: &HashMap<String, String>) -> Option<i64> {
    row.get(&source.link_column)
        .and_then(|value| value.trim().parse::<i64>().ok())
        .filter(|id| *id > 0)
}

/// The server copies again only for a link that changes to another row or is
/// emptied, or whose selection names an accepted version; others keep their values.
fn copied_from(
    source: &LinkedValueSource,
    stored_row: &HashMap<String, String>,
    row_data: &HashMap<String, String>,
    accepted_links: &HashSet<String>,
) -> CopiedFrom {
    let selected = linked_row_id(source, row_data);
    if !accepted_links.contains(&source.link_column) && selected == linked_row_id(source, stored_row) {
        return CopiedFrom::StoredRow;
    }
    selected.map_or(CopiedFrom::Nothing, CopiedFrom::LinkedRow)
}

/// A value the linked row does not return keeps its stored value. An
/// overridable column keeps a submitted or saved override even when its link
/// changes. An explicit reset reveals the copy from the selected source.
fn copied_values(
    source: &LinkedValueSource,
    from: CopiedFrom,
    stored_row: &HashMap<String, String>,
    linked_row: &HashMap<String, String>,
    overrides: &ValueWrites,
) -> Vec<(String, String)> {
    source
        .columns
        .iter()
        .map(|column| {
            let stored = || stored_row.get(&column.output).cloned().unwrap_or_default();
            let stored_copied = overrides.stored_manual.get(&column.output);
            let copied = match from {
                CopiedFrom::StoredRow => stored_copied.cloned().unwrap_or_else(stored),
                CopiedFrom::LinkedRow(_) => {
                    linked_row.get(&column.source).cloned().unwrap_or_else(stored)
                }
                CopiedFrom::Nothing => String::new(),
            };
            let value = if !column.overridable {
                copied
            } else {
                match overrides.submitted.get(&column.output) {
                    Some(OverrideWrite::Manual(value)) => value.clone(),
                    Some(OverrideWrite::Automatic) => copied,
                    None if stored_copied.is_some() => stored(),
                    None => copied,
                }
            };
            (column.output.clone(), value)
        })
        .collect()
}

/// The copied values the server stores on a write, keyed by copied column, so
/// scripts calculate from them as the server does. `accepted_links` names the
/// links whose selection carries an accepted version.
pub async fn saved_linked_values(
    client: &crate::grpc::GrpcClient,
    profile_name: &str,
    sources: &[LinkedValueSource],
    stored_row: &HashMap<String, String>,
    row_data: &HashMap<String, String>,
    accepted_links: &HashSet<String>,
    overrides: &ValueWrites,
) -> Result<HashMap<String, String>> {
    resolve_linked_values(
        sources, stored_row, row_data, accepted_links, overrides,
        |table, id, version| client.get_table_data_version(profile_name.to_owned(), table, id, version),
    ).await
}

async fn resolve_linked_values<F>(
    sources: &[LinkedValueSource],
    stored_row: &HashMap<String, String>,
    row_data: &HashMap<String, String>,
    accepted_links: &HashSet<String>,
    overrides: &ValueWrites,
    load: impl Fn(String, i64, i64) -> F + Send,
) -> Result<HashMap<String, String>>
where
    F: Future<Output = Result<common::proto::kompress::tables_data::GetTableDataResponse>> + Send,
{
    let mut values = HashMap::new();
    let mut row = row_data.clone();
    let mut versions = HashMap::new();
    let mut selected = accepted_links.clone();
    let mut pending = sources.iter().collect::<Vec<_>>();
    while !pending.is_empty() {
        // A projected link inherits the version chosen by its parent, even
        // when the parent changed but the projected row id stayed the same.
        let index = pending.iter().position(|source| {
            !pending.iter().any(|parent| parent.columns.iter().any(|column| column.output == source.link_column))
        }).context("Circular linked value dependencies")?;
        let source = pending.remove(index);
        let from = copied_from(source, stored_row, &row, &selected);
        let linked_row = match from {
            CopiedFrom::LinkedRow(id) => {
                let version = versions.get(&source.link_column).copied().unwrap_or(0);
                let linked = load(source.target_table.clone(), id, version).await
                    .with_context(|| format!("Could not load the row linked by '{}'", source.link_column))?;
                for column in &source.columns {
                    if pending.iter().any(|next| next.link_column == column.output)
                        && linked.data.get(&column.source).is_some_and(|id| !id.is_empty())
                    {
                        let saved = linked.resolved_links.get(&column.source).and_then(|link| link.saved.as_ref())
                            .filter(|saved| saved.version > 0)
                            .with_context(|| format!("No saved version for copied link '{}'", column.output))?;
                        versions.insert(column.output.clone(), saved.version);
                        selected.insert(column.output.clone());
                    }
                }
                linked.data
            }
            CopiedFrom::StoredRow | CopiedFrom::Nothing => HashMap::new(),
        };
        for (column, value) in copied_values(source, from, stored_row, &linked_row, overrides) {
            row.insert(column.clone(), value.clone());
            values.insert(column, value);
        }
    }
    Ok(values)
}

fn accepted_link_columns(
    data: &HashMap<String, CellWrite>,
) -> HashSet<String> {
    use common::proto::kompress::common::cell_value::Kind;
    data.iter()
        .filter_map(|(name, value)| {
            let input = match value.operation.as_ref()? {
                Operation::Value(cell) | Operation::Manual(cell) => cell,
                Operation::Automatic(_) => return None,
            };
            matches!(&input.kind, Some(Kind::Link(link)) if link.version.is_some())
                .then(|| name.clone())
        })
        .collect()
}

fn overlay_request_values(
    row_data: &mut HashMap<String, String>,
    data: &HashMap<String, CellWrite>,
) -> Result<HashMap<String, OverrideWrite>> {
    let mut submitted = HashMap::new();
    for (name, write) in data {
        let mode = match &write.operation {
            None => anyhow::bail!("Missing write operation for '{name}'"),
            Some(Operation::Automatic(_)) => OverrideWrite::Automatic,
            Some(Operation::Manual(cell)) => {
                let value = cell_value_text(cell)?;
                row_data.insert(name.clone(), value.clone());
                OverrideWrite::Manual(value)
            }
            Some(Operation::Value(value)) => {
                row_data.insert(name.clone(), cell_value_text(value)?);
                continue;
            }
        };
        submitted.insert(name.clone(), mode);
    }
    Ok(submitted)
}

fn cell_value_text(value: &common::proto::kompress::common::CellValue) -> Result<String> {
    use common::proto::kompress::common::cell_value::Kind;
    Ok(match &value.kind {
        Some(Kind::Empty(_)) => String::new(),
        Some(Kind::Text(value) | Kind::Decimal(value) | Kind::Temporal(value)) => value.clone(),
        Some(Kind::Boolean(value)) => value.to_string(),
        Some(Kind::Integer(value)) => value.to_string(),
        Some(Kind::Money(value)) => common::iso_money::money_text(
            &common::iso_money::money_from_proto(value).map_err(anyhow::Error::msg)?,
        ),
        Some(Kind::Link(value)) => value.id.to_string(),
        None => anyhow::bail!("Script input has no value kind"),
    })
}

/// A visible strict output changed while preparing the exact write to send.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct ScriptChange {
    pub column: String,
    pub before: String,
    pub after: String,
    pub currency: String,
}

/// Compare the reviewed preview with the final assertions, before any write RPC.
/// Each attempt supplies the displayed values or the exact last approved results.
/// Hidden targets still participate in the independent server comparison.
pub fn script_changes(
    reviewed: &HashMap<String, String>,
    writes: &HashMap<String, CellWrite>,
    schema: &common::proto::kompress::table_structure::TableStructureResponse,
) -> Result<Vec<ScriptChange>> {
    use common::proto::kompress::common::{CellKind, cell_value::Kind};
    let mut changes = Vec::new();
    for (name, shown) in reviewed {
        let column = schema.columns.iter().find(|column| column.name == *name)
            .ok_or_else(|| anyhow::anyhow!("Missing reviewed column '{name}'"))?;
        let actual = writes.get(name).and_then(CellWrite::plain_value)
            .ok_or_else(|| anyhow::anyhow!("Missing strict calculation for '{name}'"))?;
        let currency = common::money_layout::row_currency(column, |field| {
            match writes.get(field).and_then(CellWrite::plain_value).and_then(|value| value.kind.as_ref()) {
                Some(Kind::Text(code)) => Some(code.as_str()),
                None => match &actual.kind {
                    Some(Kind::Money(money)) => Some(money.currency.as_str()),
                    _ => None,
                },
                _ => None,
            }
        });
        let expected = crate::value::convert_input_value(
            shown, CellKind::try_from(column.cell_kind)?, &FieldType::parse(&column.field_type)?,
            currency, name,
        ).map_err(anyhow::Error::msg)?;
        if let Some(Kind::Money(money)) = &actual.kind {
            common::iso_money::money_from_proto_in(money, currency).map_err(anyhow::Error::msg)?;
        }
        let same = match (&expected.kind, &actual.kind) {
            (Some(Kind::Decimal(a)), Some(Kind::Decimal(b))) => {
                common::decimal::parse_decimal_exact(a).map_err(anyhow::Error::msg)?
                    == common::decimal::parse_decimal_exact(b).map_err(anyhow::Error::msg)?
            }
            _ => &expected == actual,
        };
        if !same {
            changes.push(ScriptChange {
                column: name.clone(),
                before: cell_value_text(&expected)?,
                after: cell_value_text(actual)?,
                currency: currency.to_string(),
            });
        }
    }
    changes.sort_by(|a, b| a.column.cmp(&b.column));
    Ok(changes)
}

fn scripts_need_hydration(scripts: &[TableScript]) -> bool {
    scripts
        .iter()
        .flat_map(|script| &script.dependencies)
        .any(|dependency| {
            matches!(dependency.kind, ScriptDependencyKind::RelatedAggregate { .. })
                || matches!(dependency.kind, ScriptDependencyKind::ColumnAccess { .. })
                    && !dependency.link_column.is_empty()
        })
}

fn script_reads_touched(
    script: &TableScript,
    table_name: &str,
    touched_columns: &HashSet<String>,
) -> bool {
    script.dependencies.iter().any(|dependency| match &dependency.kind {
        ScriptDependencyKind::ColumnAccess { column }
            if dependency.target_table == table_name && dependency.link_column.is_empty() =>
        {
            touched_columns.contains(column)
        }
        ScriptDependencyKind::ColumnAccess { .. } | ScriptDependencyKind::LedgerEffect { .. } => {
            !dependency.link_column.is_empty() && touched_columns.contains(&dependency.link_column)
        }
        ScriptDependencyKind::RelatedAggregate { .. } => false,
    })
}

/// A group of script targets and the linked values their calculations need.
pub struct ScriptWriteBatch {
    pub scripts: Vec<TableScript>,
    pub sources: Vec<LinkedValueSource>,
}

impl ScriptWriteBatch {
    /// A calculated link must settle before loading its copies or hydrating
    /// scripts that read through it. Keep ordinary script chains in one batch.
    pub fn take_ready(&mut self, table_name: &str) -> Result<Self> {
        let mut pending_inputs = self.scripts.iter()
            .filter(|script| script.target_column_type.link_target().is_some())
            .map(|script| script.target_column.clone())
            .collect::<HashSet<_>>();
        if pending_inputs.is_empty() {
            return Ok(Self {
                scripts: std::mem::take(&mut self.scripts),
                sources: std::mem::take(&mut self.sources),
            });
        }
        loop {
            let before = pending_inputs.len();
            for source in &self.sources {
                if pending_inputs.contains(&source.link_column) {
                    pending_inputs.extend(source.columns.iter().map(|column| column.output.clone()));
                }
            }
            for script in &self.scripts {
                if script_reads_touched(script, table_name, &pending_inputs) {
                    pending_inputs.insert(script.target_column.clone());
                }
            }
            if before == pending_inputs.len() {
                break;
            }
        }
        let (later, scripts): (Vec<_>, Vec<_>) = std::mem::take(&mut self.scripts)
            .into_iter().partition(|script| script_reads_touched(script, table_name, &pending_inputs));
        anyhow::ensure!(!scripts.is_empty(), "Circular calculated link dependencies in '{table_name}'");
        self.scripts = later;
        let (later, sources) = std::mem::take(&mut self.sources)
            .into_iter().partition(|source| pending_inputs.contains(&source.link_column));
        self.sources = later;
        Ok(Self { scripts, sources })
    }
}

fn select_scripts_for_write(
    scripts: Vec<TableScript>,
    table_name: &str,
    row_id: Option<i64>,
    submitted: &HashMap<String, OverrideWrite>,
    stored_manual: &HashMap<String, String>,
    touched_columns: &mut HashSet<String>,
) -> Vec<TableScript> {
    let mut keep = vec![false; scripts.len()];
    loop {
        let mut progressed = false;
        for (index, script) in scripts.iter().enumerate() {
            let inputs_touched = row_id.is_none()
                || script_reads_touched(script, table_name, touched_columns);
            if !keep[index] {
                let include = if script.enforcement.is_strict() {
                    true
                } else {
                    match submitted.get(&script.target_column) {
                        Some(OverrideWrite::Automatic) => true,
                        Some(OverrideWrite::Manual(_)) => false,
                        None => inputs_touched && !stored_manual.contains_key(&script.target_column),
                    }
                };
                if include {
                    keep[index] = true;
                    progressed = true;
                }
            }
            if keep[index] && inputs_touched && touched_columns.insert(script.target_column.clone()) {
                progressed = true;
            }
        }
        if !progressed {
            break;
        }
    }
    scripts
        .into_iter()
        .zip(keep)
        .filter_map(|(script, include)| include.then_some(script))
        .collect()
}

struct ScriptTableMetadata {
    types: HashMap<String, HashMap<String, FieldType>>,
    currencies: HashMap<String, String>,
    row_currencies: HashMap<String, String>,
    rounding: HashMap<String, MoneyRounding>,
}

impl ScriptTableMetadata {
    fn from_tables(
        table_name: &str,
        tables: &[common::proto::kompress::table_definition::TableDetail],
    ) -> Result<Self> {
        let types: HashMap<_, _> = tables
            .iter()
            .map(|table| {
                Ok((
                    table.name.clone(),
                    table
                        .columns
                        .iter()
                        .map(|column| {
                            Ok((column.name.clone(), FieldType::parse(&column.field_type)?))
                        })
                        .collect::<Result<HashMap<_, _>>>()?,
                ))
            })
            .collect::<Result<_>>()?;
        let table = tables
            .iter()
            .find(|table| table.name == table_name)
            .ok_or_else(|| anyhow::anyhow!("No column metadata for scripted table '{table_name}'"))?;
        let mut currencies = HashMap::new();
        let mut row_currencies = HashMap::new();
        for column in &table.columns {
            if let Some(source) = &column.row_currency {
                if types[table_name][&column.name].is_money() {
                    let field = if source.column.is_empty() { "currency" } else { &source.column };
                    row_currencies.insert(column.name.clone(), field.to_string());
                }
            } else if !column.currency.is_empty() {
                currencies.insert(column.name.clone(), column.currency.clone());
            }
        }
        let rounding = table
            .columns
            .iter()
            .map(|column| {
                MoneyRounding::try_from(column.rounding)
                    .map(|rounding| (column.name.clone(), rounding))
                    .map_err(anyhow::Error::from)
            })
            .collect::<Result<HashMap<_, _>>>()?;
        Ok(Self {
            types,
            currencies,
            row_currencies,
            rounding,
        })
    }

    // The overlay contains amount text. Check the original money before
    // interpreting that text in the currency selected for the row.
    fn validate_money_inputs(
        &self,
        row: &HashMap<String, String>,
        writes: &HashMap<String, CellWrite>,
    ) -> Result<()> {
        use common::proto::kompress::common::cell_value::Kind;
        for (amount, field) in &self.row_currencies {
            let Some(Operation::Value(value) | Operation::Manual(value)) =
                writes.get(amount).and_then(|write| write.operation.as_ref()) else { continue };
            if let Some(Kind::Money(money)) = &value.kind {
                let currency = row.get(field).map(String::as_str).unwrap_or_default();
                common::iso_money::money_from_proto_in(money, currency).map_err(anyhow::Error::msg)?;
            }
        }
        Ok(())
    }

    fn currencies_for_row(
        &self,
        table: &str,
        row: &HashMap<String, String>,
    ) -> HashMap<String, HashMap<String, String>> {
        let mut currencies = self.currencies.clone();
        for (amount, field) in &self.row_currencies {
            // Keep an unchosen row currency distinct from missing money metadata.
            currencies.insert(amount.clone(), row.get(field).cloned().unwrap_or_default());
        }
        HashMap::from([(table.to_string(), currencies)])
    }
}

/// Evaluates dependent targets until an error-free pass leaves all values stable.
/// No computed values are returned on failure or when the pass limit is reached.
pub fn calculate_script_field_updates(
    table_name: &str,
    scripts: &[TableScript],
    mut row_data: HashMap<String, String>,
    cache: &ScriptDependencyCache,
    types: &HashMap<String, HashMap<String, FieldType>>,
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
    tables: Vec<common::proto::kompress::table_definition::TableDetail>,
    dependencies: common::proto::kompress::table_script::HydrateScriptDependenciesResponse,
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
    let needs_hydration = scripts_need_hydration(&parsed);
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
        let schema = client.get_table_structure(profile_name.clone(), table_name.clone()).await?;
        client
            .hydrate_script_dependencies(profile_name, table_name.clone(), row_id.unwrap_or(0), crate::value::convert_hydration_data(&complete_row, &schema).map_err(anyhow::Error::msg)?)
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
    evaluate_script_preview_with_overrides(snapshot, row_data, &HashSet::new())
}

pub fn evaluate_script_preview_with_overrides(
    snapshot: ScriptPreviewSnapshot,
    row_data: HashMap<String, String>,
    overridden: &HashSet<String>,
) -> Result<HashMap<String, String>> {
    let scripts = scripts_from_response(snapshot.scripts)?;
    if scripts.is_empty() {
        return Ok(HashMap::new());
    }
    let cache = ScriptDependencyCache::from_response(snapshot.dependencies)?;
    let metadata = ScriptTableMetadata::from_tables(&snapshot.table_name, &snapshot.tables)?;
    let mut complete_row = snapshot.row_data;
    complete_row.extend(row_data);
    let currencies = metadata.currencies_for_row(&snapshot.table_name, &complete_row);
    let (pinned, active): (Vec<_>, Vec<_>) = scripts.into_iter().partition(|script| {
        !script.enforcement.is_strict() && overridden.contains(&script.target_column)
    });
    let mut updates = if active.is_empty() {
        HashMap::new()
    } else {
        calculate_script_field_updates(
            &snapshot.table_name,
            &active,
            complete_row.clone(),
            &cache,
            &metadata.types,
            &currencies,
            &metadata.rounding,
        )?
    };
    complete_row.extend(updates.clone());
    for script in pinned {
        updates.extend(calculate_script_field_updates(
            &snapshot.table_name,
            &[script],
            complete_row.clone(),
            &cache,
            &metadata.types,
            &currencies,
            &metadata.rounding,
        )?);
    }
    Ok(updates)
}

#[cfg(test)]
#[path = "scripts_preview_tests.rs"]
mod preview_tests;
