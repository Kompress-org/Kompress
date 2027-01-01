use anyhow::{Result, anyhow, bail};
use common::proto::kompress::table_definition::{
    ProfileTreeResponse, profile_tree_response::Profile,
};
use common::proto::kompress::table_structure::{
    GetTableImportDescriptorResponse, TableStructureResponse,
};
use common::proto::kompress::tables_data::TableDataImportRow;
use common::domain::ImportContractRef;
use common::field_type::FieldType;
use sanitise_file_name::{Options, sanitise_with_options};
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::Path;

use crate::csv::CsvRecordReader;
use crate::grpc::GrpcClient;

pub const CSV_IMPORT_PREVIEW_ROW_LIMIT: usize = 10;
pub const CSV_EXPORT_PREVIEW_ROW_LIMIT: u64 = 20;
pub const MAX_EXPORT_POSITION: u64 = i32::MAX as u64;

#[derive(Debug, Clone)]
pub struct ImportTable {
    pub name: String,
    pub columns: Vec<String>,
    pub type_map: HashMap<String, FieldType>,
    pub cell_kinds: HashMap<String, common::proto::kompress::common::CellKind>,
    pub currencies: HashMap<String, String>,
    pub currency_columns: HashMap<String, String>,
    pub currency_sources: HashMap<String, String>,
    pub source_currencies: std::sync::Arc<std::sync::Mutex<SourceCurrencyCache>>,
    /// Columns holding an account number, sent to the server as digits only.
    pub account_columns: HashSet<String>,
    pub overridable: HashSet<String>,
    /// The table and the revision the columns were read for. Every staged chunk
    /// names both, so rows never reach another table of the same name.
    pub contract: ImportContractRef,
}

impl ImportTable {
    pub fn from_descriptor(descriptor: GetTableImportDescriptorResponse) -> Result<Self> {
        let contract = ImportContractRef::try_from(&descriptor)?;
        let writable = descriptor
            .fields
            .into_iter()
            .filter(|field| field.writable)
            .collect::<Vec<_>>();
        let type_map = writable
            .iter()
            .map(|field| Ok((field.name.clone(), FieldType::parse(&field.logical_type)?)))
            .collect::<Result<Vec<_>>>()?;
        Ok(Self {
            name: descriptor.table_name,
            cell_kinds: HashMap::new(),
            currencies: HashMap::new(),
            currency_columns: HashMap::new(),
            currency_sources: HashMap::new(),
            source_currencies: Default::default(),
            columns: writable.iter().map(|field| field.name.clone()).collect(),
            overridable: writable.iter().filter(|field| field.overridable)
                .map(|field| field.name.clone()).collect(),
            // A linked account is matched by the link; every other account
            // column, reference or definition, holds the account's number.
            account_columns: type_map
                .iter()
                .zip(&writable)
                .filter(|((_, field_type), field)| {
                    field.module_reference
                        || (field.link.is_none()
                            && common::account_number::is_account_number_column(field_type, &field.generated_from))
                })
                .map(|((name, _), _)| name.clone())
                .collect(),
            type_map: type_map.into_iter().collect(),
            contract,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportHeader {
    pub table_headers: Vec<String>,
    pub columns: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct ResolvedImportTarget {
    pub profile_name: String,
    pub tables: Vec<ImportTable>,
    pub header: ImportHeader,
}

#[derive(Debug, Clone)]
pub struct ExportTable {
    pub name: String,
    pub columns: Vec<String>,
    pub count: u64,
}

pub fn export_table_header_row(tables: &[ExportTable]) -> Vec<String> {
    tables
        .iter()
        .flat_map(|table| std::iter::repeat_n(table.name.clone(), table.columns.len()))
        .collect()
}

pub fn export_column_header_row(tables: &[ExportTable]) -> Vec<String> {
    tables
        .iter()
        .flat_map(|table| table.columns.clone())
        .collect()
}

pub fn maximum_export_row_count(tables: &[ExportTable]) -> u64 {
    tables.iter().map(|table| table.count).max().unwrap_or(0)
}

pub fn validate_output_filename(filename: &str) -> Result<()> {
    if filename.is_empty() || filename.trim() != filename || filename.ends_with('.') {
        bail!("Output filename must not be empty or start/end with whitespace or a dot");
    }
    if sanitise_generated_filename(filename) != filename {
        bail!("Output filename '{filename}' is not portable across Windows, macOS, and Linux");
    }
    if Path::new(filename).components().count() != 1 {
        bail!("Output filename must not contain a directory path");
    }
    Ok(())
}

pub fn sanitise_generated_filename(filename: &str) -> String {
    sanitise_with_options(filename, &portable_filename_options())
}

fn portable_filename_options() -> Options<Option<char>> {
    Options {
        normalise_whitespace: false,
        trim_spaces_and_full_stops: false,
        trim_more_punctuation: false,
        six_measures_of_barley: "output",
        ..Options::DEFAULT
    }
}

pub fn parse_target_tables(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(str::trim)
        .filter(|table| !table.is_empty())
        .map(ToString::to_string)
        .collect()
}

pub fn profile_header_row(profile_name: &str) -> Vec<String> {
    vec![profile_name.to_string()]
}

pub fn table_header_row(tables: &[ImportTable]) -> Vec<String> {
    tables
        .iter()
        .flat_map(|table| std::iter::repeat_n(table.name.clone(), table.columns.len()))
        .collect()
}

pub fn column_header_row(tables: &[ImportTable]) -> Vec<String> {
    tables
        .iter()
        .flat_map(|table| table.columns.clone())
        .collect()
}

pub fn parse_profile_header(row: &[String]) -> Option<String> {
    if row.len() == 1 && !row[0].trim().is_empty() {
        Some(row[0].trim().to_string())
    } else {
        None
    }
}

pub fn profile_has_tables(profile: &Profile, table_names: &[String]) -> bool {
    table_names
        .iter()
        .all(|table_name| profile.tables.iter().any(|table| table.name == *table_name))
}

pub fn consecutive_table_names(values: &[String]) -> Vec<String> {
    let mut names = Vec::new();
    for value in values {
        if value.is_empty() {
            return Vec::new();
        }
        if names.last() != Some(value) {
            names.push(value.clone());
        }
    }
    names
}

pub async fn load_import_tables_for_profile(
    profile_name: &str,
    client: &mut GrpcClient,
    table_names: &[String],
) -> Result<Vec<ImportTable>> {
    let mut tables = Vec::new();
    for table_name in table_names {
        let descriptor = client
            .get_table_import_descriptor(profile_name.to_string(), table_name.clone())
            .await?;
        let schema = client.get_table_structure(profile_name.to_string(), table_name.clone()).await?;
        for field in descriptor.fields.iter().filter(|field| field.writable) {
            let column = schema.columns.iter().find(|column| column.name == field.name)
                .ok_or_else(|| anyhow::anyhow!("Missing column structure for '{}'", field.name))?;
            let kind = common::proto::kompress::common::CellKind::try_from(column.cell_kind)?;
            if kind == common::proto::kompress::common::CellKind::Unspecified
                || !field.accepted_kinds.contains(&column.cell_kind) {
                bail!("Invalid import cell kind for '{}'", field.name);
            }
        }
        let mut table = ImportTable::from_descriptor(descriptor)?;
        table.type_map = schema.columns.iter().filter(|column| table.columns.contains(&column.name))
            .map(|column| Ok((column.name.clone(), FieldType::parse(&column.field_type)?))).collect::<Result<_>>()?;
        table.cell_kinds = schema.columns.iter().map(|column| Ok((column.name.clone(), common::proto::kompress::common::CellKind::try_from(column.cell_kind)?))).collect::<Result<_>>()?;
        table.currency_columns = schema.columns.iter().filter(|column| !column.currency_column.is_empty())
            .map(|column| (column.name.clone(), column.currency_column.clone())).collect();
        table.currency_sources = schema.columns.iter().filter(|column| column.currency_fill == common::proto::kompress::common::CurrencyFill::LockedToSource as i32)
            .map(|column| (column.name.clone(), column.currency_source_link.clone())).collect();
        table.currencies = schema.columns.into_iter().map(|column| (column.name, column.currency)).collect();
        tables.push(table);
    }
    Ok(tables)
}

pub async fn resolve_import_target_from_reader<R: Read>(
    profile_tree: &ProfileTreeResponse,
    client: &mut GrpcClient,
    selected_profile: &str,
    selected_tables: &[String],
    reader: &mut CsvRecordReader<R>,
) -> Result<ResolvedImportTarget> {
    let mut profile_name = selected_profile.trim().to_string();
    let mut first = reader
        .next_record()?
        .ok_or_else(|| anyhow!("CSV file is empty"))?;
    if let Some(header_profile) = parse_profile_header(&first) {
        if !profile_name.is_empty() && profile_name != header_profile {
            bail!(
                "CSV profile '{}' does not match selected profile '{}'",
                header_profile,
                profile_name
            );
        }
        profile_name = header_profile;
        first = reader
            .next_record()?
            .ok_or_else(|| anyhow!("CSV is missing a table or column header"))?;
    }

    let profiles = candidate_profiles(profile_tree, &profile_name)?;
    let mut second = None;
    let mut candidates = Vec::new();
    if selected_tables.is_empty() {
        for profile in profiles {
            if let Some((tables, header)) =
                infer_multi_table_header(client, profile, &first, &mut second, reader).await?
            {
                candidates.push((profile.name.clone(), tables, header));
            }
            for table in &profile.tables {
                let tables =
                    load_import_tables_for_profile(&profile.name, client, &[table.name.clone()])
                        .await?;
                if first == column_header_row(&tables) {
                    candidates.push((
                        profile.name.clone(),
                        tables,
                        ImportHeader {
                            table_headers: Vec::new(),
                            columns: first.clone(),
                        },
                    ));
                }
            }
        }
    } else {
        for profile in profiles {
            if !profile_has_tables(profile, selected_tables) {
                continue;
            }
            let tables =
                load_import_tables_for_profile(&profile.name, client, selected_tables).await?;
            if let Some(header) = match_selected_header(&first, &mut second, &tables, reader)? {
                candidates.push((profile.name.clone(), tables, header));
            }
        }
    }

    let (profile_name, tables, header) = match candidates.len() {
        0 => bail!("CSV header does not match any available profile and table"),
        1 => candidates.remove(0),
        _ => {
            let labels = candidates
                .iter()
                .map(|(profile_name, tables, _)| {
                    format!(
                        "{} / {}",
                        profile_name,
                        tables
                            .iter()
                            .map(|table| table.name.as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                })
                .collect::<Vec<_>>();
            bail!(
                "CSV header is ambiguous. Select a profile and table. Matches: {}",
                labels.join("; ")
            )
        }
    };

    reader.expect_columns(header.columns.len());
    Ok(ResolvedImportTarget {
        profile_name,
        tables,
        header,
    })
}

fn candidate_profiles<'a>(
    profile_tree: &'a ProfileTreeResponse,
    selected_profile: &str,
) -> Result<Vec<&'a Profile>> {
    if selected_profile.is_empty() {
        return Ok(profile_tree.profiles.iter().collect());
    }
    let profiles = profile_tree
        .profiles
        .iter()
        .filter(|profile| profile.name == selected_profile)
        .collect::<Vec<_>>();
    if profiles.is_empty() {
        bail!("Selected profile '{}' is not available", selected_profile);
    }
    Ok(profiles)
}

fn read_second_header<'a, R: Read>(
    second: &'a mut Option<Vec<String>>,
    reader: &mut CsvRecordReader<R>,
) -> Result<&'a Vec<String>> {
    if second.is_none() {
        *second = Some(
            reader
                .next_record()?
                .ok_or_else(|| anyhow!("CSV is missing the column header row"))?,
        );
    }
    second.as_ref().ok_or_else(|| anyhow!("CSV is missing the column header row"))
}

fn match_selected_header<R: Read>(
    first: &[String],
    second: &mut Option<Vec<String>>,
    tables: &[ImportTable],
    reader: &mut CsvRecordReader<R>,
) -> Result<Option<ImportHeader>> {
    if tables.len() == 1 {
        if first == table_header_row(tables) {
            let second = read_second_header(second, reader)?;
            return Ok(
                (second == &column_header_row(tables)).then(|| ImportHeader {
                    table_headers: first.to_vec(),
                    columns: second.clone(),
                }),
            );
        }
        return Ok((first == column_header_row(tables)).then(|| ImportHeader {
            table_headers: Vec::new(),
            columns: first.to_vec(),
        }));
    }
    if first != table_header_row(tables) {
        return Ok(None);
    }
    let second = read_second_header(second, reader)?;
    Ok(
        (second == &column_header_row(tables)).then(|| ImportHeader {
            table_headers: first.to_vec(),
            columns: second.clone(),
        }),
    )
}

async fn infer_multi_table_header<R: Read>(
    client: &mut GrpcClient,
    profile: &Profile,
    first: &[String],
    second: &mut Option<Vec<String>>,
    reader: &mut CsvRecordReader<R>,
) -> Result<Option<(Vec<ImportTable>, ImportHeader)>> {
    let table_names = consecutive_table_names(first);
    if table_names.is_empty() || !profile_has_tables(profile, &table_names) {
        return Ok(None);
    }
    let tables = load_import_tables_for_profile(&profile.name, client, &table_names).await?;
    if first != table_header_row(&tables) {
        return Ok(None);
    }
    let second = read_second_header(second, reader)?;
    if second != &column_header_row(&tables) {
        return Ok(None);
    }
    Ok(Some((
        tables,
        ImportHeader {
            table_headers: first.to_vec(),
            columns: second.clone(),
        },
    )))
}

/// Whether the file's column at `index` belongs to `table`. A file of one table
/// may leave the table header empty.
fn column_belongs_to_table(header: &ImportHeader, index: usize, table: &ImportTable) -> bool {
    header
        .table_headers
        .get(index)
        .filter(|name| !name.is_empty())
        .is_none_or(|name| name == &table.name)
}

pub type SourceCurrencyCache = HashMap<(String, String, String, bool, String), String>;

pub async fn resolve_source_currency(
    client: &mut GrpcClient,
    cache: &mut SourceCurrencyCache,
    profile: &str,
    table: &str,
    field: &str,
    amount: &str,
    source: &str,
    raw: &str,
    account_number: bool,
    matched_by_label: bool,
) -> Result<String> {
    use common::proto::kompress::tables_data::resolve_row_currency_request::Link;
    let invalid = || anyhow!("Amount '{amount}' requires link column '{source}' to contain {}", if account_number { "an account number" } else { "a positive row or account ID, not a display label" });
    if matched_by_label || raw.trim().is_empty() { return Err(invalid()); }
    let link = if account_number {
        Link::AccountNumber(common::account_number::normalize_account_number(raw).map_err(|_| invalid())?)
    } else {
        Link::LinkId(raw.trim().parse::<i64>().ok().filter(|id| *id > 0).ok_or_else(invalid)?)
    };
    let value = match &link { Link::AccountNumber(number) => number.clone(), Link::LinkId(id) => id.to_string() };
    let key = (profile.to_string(), table.to_string(), field.to_string(), account_number, value);
    if let Some(currency) = cache.get(&key) { return Ok(currency.clone()); }
    let currency = client.resolve_import_currency(profile, table, field, link).await
        .map_err(|error| anyhow!("Amount '{amount}', link column '{source}': {error}"))?;
    if currency.is_empty() { bail!("Amount '{amount}', link column '{source}': source has no currency"); }
    cache.insert(key, currency.clone());
    Ok(currency)
}

pub async fn resolve_import_row_currencies(
    client: &mut GrpcClient,
    profile: &str,
    table: &ImportTable,
    header: &ImportHeader,
    row: &[String],
) -> Result<HashMap<String, String>> {
    let value = |name: &str| header.columns.iter().enumerate()
        .find(|(index, column)| column.as_str() == name && column_belongs_to_table(header, *index, table))
        .and_then(|(index, _)| row.get(index)).map(String::as_str).unwrap_or("");
    let mut currencies = HashMap::new();
    let mut cache = std::mem::take(&mut *table.source_currencies.lock().map_err(|_| anyhow!("Currency cache unavailable"))?);
    let result = async {
        for (amount, source) in &table.currency_sources {
            if value(amount).trim().is_empty() { continue; }
            let currency = resolve_source_currency(client, &mut cache, profile, &table.name,
                &table.currency_columns[amount], amount, source, value(source), table.account_columns.contains(source), false).await?;
            currencies.insert(amount.clone(), currency);
        }
        Ok(currencies)
    }.await;
    *table.source_currencies.lock().map_err(|_| anyhow!("Currency cache unavailable"))? = cache;
    result
}

pub fn row_to_table_data(
    table: &ImportTable,
    header: &ImportHeader,
    row: &[String],
    source_currencies: &HashMap<String, String>,
) -> Result<TableDataImportRow> {
    let mut data = HashMap::new();
    for (index, target_column) in header.columns.iter().enumerate() {
        if !column_belongs_to_table(header, index, table) {
            continue;
        }
        if !table.columns.contains(target_column) {
            continue;
        }
        let Some(data_type) = table.type_map.get(target_column) else {
            continue;
        };
        let raw = row.get(index).map(String::as_str).unwrap_or("");
        // An amount with its currency per row is in the currency of that
        // column of the same line.
        let currency = if table.currency_sources.contains_key(target_column) {
            source_currencies.get(target_column).map(String::as_str).unwrap_or("")
        } else { match table.currency_columns.get(target_column) {
            Some(currency_column) => header
                .columns
                .iter()
                .enumerate()
                .position(|(position, column)| {
                    column == currency_column && column_belongs_to_table(header, position, table)
                })
                .and_then(|position| row.get(position))
                .map(String::as_str)
                .unwrap_or(""),
            None => table.currencies.get(target_column).map(String::as_str).unwrap_or(""),
        }};
        let cell_kind = *table.cell_kinds.get(target_column).ok_or_else(|| anyhow::anyhow!("Missing cell kind for {target_column}"))?;
        let account_number;
        let raw = if table.account_columns.contains(target_column) && !raw.is_empty() {
            account_number = common::account_number::normalize_account_number(raw)
                .map_err(|error| anyhow::anyhow!("Invalid value for '{target_column}': {error}"))?;
            account_number.as_str()
        } else {
            raw
        };
        let value = common::cell_input::convert_import_value(raw, cell_kind, data_type, currency, common::cell_input::ImportedLinks::IdsOrLabels)
            .map_err(|error| anyhow::anyhow!("Invalid value for '{target_column}': {error}"))?;
        data.insert(target_column.clone(), common::cell_input::import_value_write(
            value, table.overridable.contains(target_column),
        ));
    }
    Ok(TableDataImportRow {
        data,
        reference_match: common::proto::kompress::tables_data::ImportReferenceMatch::Key as i32,
        link_matches: Vec::new(),
    })
}

pub fn exportable_columns(schema: &TableStructureResponse) -> Vec<String> {
    schema
        .columns
        .iter()
        .filter(|column| {
            !column.is_primary_key
                && column.child_reference.is_none()
                && column.name != "id"
                && column.name != "deleted"
                && column.name != "created_at"
                && column.name != "row_revision"
        })
        .map(|column| column.name.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use common::proto::kompress::common::{CellKind, cell_value::Kind, cell_write::Operation};
    use common::proto::kompress::table_structure::ImportFieldDescriptor;

    /// Every descriptor of the server names its table and revision.
    fn contract() -> GetTableImportDescriptorResponse {
        GetTableImportDescriptorResponse { table_id: 41, import_revision: 6, ..Default::default() }
    }

    #[test]
    fn an_import_keeps_the_reviewed_table_and_revision_through_every_chunk() {
        let table = ImportTable::from_descriptor(contract()).unwrap();
        for import in ["first", "second"] {
            let chunk = table.contract.stage_request(import.into(), table.name.clone(), Vec::new());
            assert_eq!((chunk.table_id, chunk.expected_import_revision), (41, 6));
        }
        for incomplete in [
            GetTableImportDescriptorResponse { table_id: 0, ..contract() },
            GetTableImportDescriptorResponse { import_revision: 0, ..contract() },
        ] {
            let error = ImportTable::from_descriptor(incomplete).unwrap_err().to_string();
            // Clients find the translation by this exact English text.
            assert!(include_str!("../locales/en/messages.ftl").lines().any(|line| line.ends_with(&format!(" = {error}"))));
        }
    }

    #[test]
    fn imports_distinguish_mapped_automatic_manual_and_omitted_fields() {
        let mut table = ImportTable::from_descriptor(GetTableImportDescriptorResponse {
            table_name: "items".into(),
            fields: ["amount", "batch", "omitted"].into_iter().map(|name| ImportFieldDescriptor {
                name: name.into(), logical_type: "int".into(), writable: true, overridable: true,
                ..Default::default()
            }).collect(),
            ..contract()
        }).unwrap();
        table.cell_kinds.insert("amount".into(), CellKind::Integer);
        table.cell_kinds.insert("batch".into(), CellKind::Integer);
        let header = ImportHeader {
            table_headers: Vec::new(), columns: vec!["amount".into(), "batch".into()],
        };
        let row = row_to_table_data(&table, &header, &["0".into(), "".into()], &HashMap::new()).unwrap();
        assert!(matches!(&row.data["amount"].operation, Some(Operation::Manual(value)) if value.kind == Some(Kind::Integer(0))));
        assert!(matches!(&row.data["batch"].operation, Some(Operation::Automatic(_))));
        assert!(!row.data.contains_key("omitted"));
    }

    #[test]
    fn an_amount_uses_the_currency_column_of_its_own_table() {
        let mut table = ImportTable::from_descriptor(GetTableImportDescriptorResponse {
            table_name: "b".into(),
            fields: vec![
                ImportFieldDescriptor { name: "amount".into(), logical_type: "money".into(), writable: true, ..Default::default() },
                ImportFieldDescriptor { name: "currency".into(), logical_type: "currency".into(), writable: true, ..Default::default() },
            ],
            ..contract()
        }).unwrap();
        table.cell_kinds.insert("amount".into(), CellKind::Money);
        table.cell_kinds.insert("currency".into(), CellKind::Text);
        table.currency_columns.insert("amount".into(), "currency".into());
        let header = ImportHeader {
            table_headers: vec!["a".into(), "b".into(), "b".into()],
            columns: vec!["currency".into(), "currency".into(), "amount".into()],
        };
        let row = vec!["JPY".into(), "EUR".into(), "10.50".into()];

        let converted = row_to_table_data(&table, &header, &row, &HashMap::new()).unwrap();

        let Some(Kind::Money(amount)) = &converted.data["amount"].plain_value().unwrap().kind else {
            panic!("the amount is money");
        };
        assert_eq!(amount.currency, "EUR");
    }

    #[test]
    fn source_currency_is_used_for_money_without_becoming_a_cell() {
        let mut table = ImportTable::from_descriptor(GetTableImportDescriptorResponse {
            table_name: "entries".into(),
            fields: vec![ImportFieldDescriptor { name: "amount".into(), logical_type: "money".into(), writable: true, ..Default::default() }],
            ..contract()
        }).unwrap();
        table.cell_kinds.insert("amount".into(), CellKind::Money);
        table.currency_columns.insert("amount".into(), "Mena".into());
        table.currency_sources.insert("amount".into(), "account".into());
        let header = ImportHeader { table_headers: Vec::new(), columns: vec!["amount".into()] };
        let row = vec!["10.50".into()];
        let currencies = HashMap::from([("amount".into(), "EUR".into())]);
        let converted = row_to_table_data(&table, &header, &row, &currencies).unwrap();
        assert_eq!(converted.data.len(), 1);
        let Some(Kind::Money(money)) = &converted.data["amount"].plain_value().unwrap().kind else { panic!("money expected") };
        assert_eq!(money.currency, "EUR");
        assert!(row_to_table_data(&table, &header, &row, &HashMap::new()).is_err());
        assert!(row_to_table_data(&table, &header, &[String::new()], &HashMap::new()).is_ok());
    }

    #[test]
    fn import_rows_use_exact_values_and_require_column_kinds() {
        let mut table = ImportTable::from_descriptor(GetTableImportDescriptorResponse {
            table_name: "items".into(),
            fields: vec![ImportFieldDescriptor { name: "quantity".into(), logical_type: "numeric".into(), writable: true, accepted_kinds: vec![CellKind::Decimal as i32], ..Default::default() }],
            ..contract()
        }).unwrap();
        let header = ImportHeader { table_headers: vec!["items".into()], columns: vec!["quantity".into()] };
        let row = vec!["9007199254740993.125".into()];
        assert!(row_to_table_data(&table, &header, &row, &HashMap::new()).is_err());
        table.cell_kinds.insert("quantity".into(), CellKind::Unspecified);
        assert!(row_to_table_data(&table, &header, &row, &HashMap::new()).is_err());
        table.cell_kinds.insert("quantity".into(), CellKind::Decimal);
        assert_eq!(row_to_table_data(&table, &header, &row, &HashMap::new()).unwrap().data["quantity"].plain_value().unwrap().kind,
            Some(Kind::Decimal("9007199254740993.125".into())));
    }

    #[test]
    fn account_numbers_are_sent_as_digits() {
        let mut table = ImportTable::from_descriptor(GetTableImportDescriptorResponse {
            table_name: "accounts".into(),
            fields: vec![
                ImportFieldDescriptor { name: "number".into(), logical_type: "account".into(), writable: true, ..Default::default() },
                ImportFieldDescriptor { name: "name".into(), logical_type: "text".into(), writable: true, ..Default::default() },
            ],
            ..contract()
        }).unwrap();
        table.cell_kinds.insert("number".into(), CellKind::Text);
        table.cell_kinds.insert("name".into(), CellKind::Text);
        let header = ImportHeader { table_headers: vec!["accounts".into(), "accounts".into()], columns: vec!["number".into(), "name".into()] };

        let converted = row_to_table_data(&table, &header, &["311/40/2".to_string(), "A/B".to_string()], &HashMap::new()).unwrap();

        assert_eq!(converted.data["number"].plain_value().unwrap().kind, Some(Kind::Text("311402".into())));
        assert_eq!(converted.data["name"].plain_value().unwrap().kind, Some(Kind::Text("A/B".into())));
        assert!(row_to_table_data(&table, &header, &["311a".to_string(), "A".to_string()], &HashMap::new()).is_err());
    }

    #[test]
    fn import_rows_leave_link_labels_to_the_server() {
        let mut table = ImportTable::from_descriptor(GetTableImportDescriptorResponse {
            table_name: "orders".into(),
            fields: vec![ImportFieldDescriptor { name: "customer".into(), logical_type: "link(customers)".into(), writable: true, ..Default::default() }],
            ..contract()
        }).unwrap();
        table.cell_kinds.insert("customer".into(), CellKind::Link);
        let header = ImportHeader { table_headers: vec!["orders".into()], columns: vec!["customer".into()] };
        let kind = |raw: &str| row_to_table_data(&table, &header, &[raw.to_string()], &HashMap::new()).unwrap().data["customer"].plain_value().unwrap().kind.clone();
        assert_eq!(kind("KUPE SRO"), Some(Kind::Text("KUPE SRO".into())));
        assert_eq!(
            kind("12"),
            Some(Kind::Link(common::proto::kompress::common::LinkValue { id: 12, revision: None }))
        );
    }
}
