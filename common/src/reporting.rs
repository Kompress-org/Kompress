use crate::proto::kompress::analytics::*;
use std::collections::{HashMap, HashSet};

pub const REPORT_SCHEMA_VERSION: u32 = 1;
pub const MAX_REPORT_BYTES: usize = 1024 * 1024;
pub const MAX_DATASET_ROWS: u32 = 10_000;

pub fn enum_value<T: TryFrom<i32>>(value: i32, field: &str) -> Result<T, String> {
    if value == 0 {
        return Err(format!("{field} is required"));
    }
    T::try_from(value).map_err(|_| format!("Invalid {field}: {value}"))
}

pub fn asset_kind(definition: &ReportDefinition) -> Result<ReportAssetKind, String> {
    match &definition.content {
        Some(report_definition::Content::Dataset(_)) => Ok(ReportAssetKind::Dataset),
        Some(report_definition::Content::Dashboard(_)) => Ok(ReportAssetKind::Dashboard),
        None => Err("A report definition is required".into()),
    }
}

pub fn title(definition: &ReportDefinition) -> &str {
    match &definition.content {
        Some(report_definition::Content::Dataset(dataset)) => &dataset.title,
        Some(report_definition::Content::Dashboard(dashboard)) => &dashboard.title,
        None => "",
    }
}

pub fn description(definition: &ReportDefinition) -> &str {
    match &definition.content {
        Some(report_definition::Content::Dataset(dataset)) => &dataset.description,
        Some(report_definition::Content::Dashboard(dashboard)) => &dashboard.description,
        None => "",
    }
}

fn nonempty(value: &str, label: &str, limit: usize) -> Result<(), String> {
    if value.trim().is_empty() || value.len() > limit || value.contains('\0') {
        return Err(format!("{label} must contain between 1 and {limit} bytes"));
    }
    Ok(())
}

pub fn validate_parameter(parameter: &ReportParameter, allow_lookup: bool) -> Result<(), String> {
    nonempty(&parameter.key, "Parameter key", 64)?;
    if !parameter.key.bytes().enumerate().all(|(index, byte)| {
        byte.is_ascii_alphabetic() || byte == b'_' || (index > 0 && byte.is_ascii_digit())
    }) {
        return Err(format!(
            "Parameter '{}' must be a SQL identifier",
            parameter.key
        ));
    }
    nonempty(&parameter.label, "Parameter label", 160)?;
    let kind: ReportDataType = enum_value(parameter.data_type, "parameter data type")?;
    let control: ReportFilterControl = enum_value(parameter.control, "filter control")?;
    let default: ReportDefaultKind = enum_value(parameter.default_kind, "parameter default")?;
    let valid_control = match control {
        ReportFilterControl::Text => kind == ReportDataType::Text,
        ReportFilterControl::Number => {
            matches!(kind, ReportDataType::Integer | ReportDataType::Decimal)
        }
        ReportFilterControl::Date => kind == ReportDataType::Date,
        ReportFilterControl::Timestamp => kind == ReportDataType::Timestamp,
        ReportFilterControl::Checkbox => kind == ReportDataType::Boolean,
        ReportFilterControl::Select | ReportFilterControl::Multiselect => true,
        ReportFilterControl::Unspecified => false,
    };
    if !valid_control || parameter.multiple != (control == ReportFilterControl::Multiselect) {
        return Err(format!(
            "Incompatible control for parameter '{}'",
            parameter.key
        ));
    }
    if parameter.default_values.len() > 500
        || (!parameter.multiple && parameter.default_values.len() > 1)
    {
        return Err(format!(
            "Too many default values for parameter '{}'",
            parameter.key
        ));
    }
    if default != ReportDefaultKind::Literal
        && (kind != ReportDataType::Date
            || parameter.multiple
            || !parameter.default_values.is_empty())
    {
        return Err(
            "Relative defaults require a single date parameter without literal defaults".into(),
        );
    }
    if parameter.choices.len() > 500 {
        return Err("A filter can have at most 500 static choices".into());
    }
    let mut choices = HashSet::new();
    for choice in &parameter.choices {
        nonempty(&choice.label, "Choice label", 160)?;
        let value = choice.value.as_ref().ok_or("A choice value is required")?;
        if !choices.insert(value) {
            return Err(format!(
                "Duplicate choices for parameter '{}'",
                parameter.key
            ));
        }
    }
    if let Some(lookup) = &parameter.lookup {
        if !allow_lookup
            || !parameter.choices.is_empty()
            || !matches!(
                control,
                ReportFilterControl::Select | ReportFilterControl::Multiselect
            )
        {
            return Err(
                "Lookup datasets belong to dashboard selection filters without static choices"
                    .into(),
            );
        }
        nonempty(&lookup.dataset_id, "Lookup dataset", 64)?;
        nonempty(&lookup.value_field, "Lookup value field", 256)?;
        nonempty(&lookup.label_field, "Lookup label field", 256)?;
    }
    if (!parameter.choices.is_empty() || parameter.lookup.is_some())
        && !matches!(
            control,
            ReportFilterControl::Select | ReportFilterControl::Multiselect
        )
    {
        return Err("Only selection filters can have choices".into());
    }
    Ok(())
}

/// Drafts may have unfinished SQL and bindings. Their envelope and domain values remain typed.
pub fn validate_draft(definition: &ReportDefinition) -> Result<(), String> {
    if definition.schema_version != REPORT_SCHEMA_VERSION {
        return Err(format!(
            "Unsupported report schema version {}",
            definition.schema_version
        ));
    }
    if serde_json::to_vec(definition)
        .map_err(|error| error.to_string())?
        .len()
        > MAX_REPORT_BYTES
    {
        return Err("Report definition exceeds 1 MiB".into());
    }
    asset_kind(definition)?;
    if title(definition).len() > 160 || description(definition).len() > 4000 {
        return Err("Report title or description is too long".into());
    }
    let parameter = |p: &ReportParameter| -> Result<(), String> {
        enum_value::<ReportDataType>(p.data_type, "parameter type")?;
        enum_value::<ReportFilterControl>(p.control, "filter control")?;
        enum_value::<ReportDefaultKind>(p.default_kind, "default kind")?;
        for scalar in p
            .default_values
            .iter()
            .chain(p.choices.iter().filter_map(|choice| choice.value.as_ref()))
        {
            let value = scalar.value.as_ref().ok_or("A scalar value is required")?;
            if matches!(value, report_scalar::Value::NullValue(code) if *code != 0) {
                return Err("Invalid null value".into());
            }
        }
        for choice in &p.choices {
            choice.value.as_ref().ok_or("A choice value is required")?;
        }
        Ok(())
    };
    let dataset = |d: &ReportDatasetDefinition| -> Result<(), String> {
        for p in &d.parameters {
            parameter(p)?;
        }
        for c in &d.columns {
            enum_value::<ReportDataType>(c.data_type, "column type")?;
            enum_value::<ReportNumberFormat>(c.number_format, "number format")?;
        }
        Ok(())
    };
    match definition
        .content
        .as_ref()
        .ok_or("A report definition is required")?
    {
        report_definition::Content::Dataset(d) => dataset(d)?,
        report_definition::Content::Dashboard(d) => {
            for q in &d.queries {
                dataset(
                    q.definition
                        .as_ref()
                        .ok_or("A query definition is required")?,
                )?;
            }
            for f in &d.filters {
                parameter(
                    f.parameter
                        .as_ref()
                        .ok_or("A filter parameter is required")?,
                )?;
            }
            for p in &d.panels {
                enum_value::<ReportPanelKind>(p.kind, "chart kind")?;
                enum_value::<ReportOrientation>(p.orientation, "orientation")?;
                enum_value::<ReportSortOrder>(p.sort_order, "sort order")?;
                enum_value::<ReportNullPolicy>(p.null_policy, "null policy")?;
                for action in &p.actions {
                    action
                        .target
                        .as_ref()
                        .ok_or("An action target is required")?;
                }
            }
            if let Some(period) = &d.period {
                period
                    .selection
                    .as_ref()
                    .ok_or("A period selection is required")?;
            }
            if let Some(report_period::Selection::DateRange(range)) =
                d.period.as_ref().and_then(|p| p.selection.as_ref())
            {
                enum_value::<ReportPeriodBoundary>(range.end_boundary, "period end boundary")?;
            }
        }
    }
    Ok(())
}

pub fn validate_definition(definition: &ReportDefinition) -> Result<(), String> {
    if definition.schema_version != REPORT_SCHEMA_VERSION {
        return Err(format!(
            "Unsupported report schema version {}",
            definition.schema_version
        ));
    }
    if serde_json::to_vec(definition)
        .map_err(|error| error.to_string())?
        .len()
        > MAX_REPORT_BYTES
    {
        return Err("Report definition exceeds 1 MiB".into());
    }
    nonempty(title(definition), "Title", 160)?;
    if description(definition).len() > 4000 {
        return Err("Description exceeds 4000 bytes".into());
    }
    match definition
        .content
        .as_ref()
        .ok_or("A report definition is required")?
    {
        report_definition::Content::Dataset(dataset) => validate_dataset(dataset),
        report_definition::Content::Dashboard(dashboard) => validate_dashboard(dashboard),
    }
}

fn validate_dataset(dataset: &ReportDatasetDefinition) -> Result<(), String> {
    if let Some(date) = &dataset.view_date {
        nonempty(&date.table_name, "View period source table", 256)?;
        nonempty(&date.column_name, "View period date column", 256)?;
    }
    nonempty(&dataset.sql, "SQL", 64 * 1024)?;
    if dataset.max_rows == 0 || dataset.max_rows > MAX_DATASET_ROWS {
        return Err(format!(
            "Dataset row limit must be between 1 and {MAX_DATASET_ROWS}"
        ));
    }
    if dataset.parameters.len() > 32 || dataset.columns.is_empty() || dataset.columns.len() > 128 {
        return Err("Datasets allow up to 32 parameters and between 1 and 128 columns".into());
    }
    let mut keys = HashSet::new();
    for parameter in &dataset.parameters {
        validate_parameter(parameter, false)?;
        if !keys.insert(&parameter.key) {
            return Err(format!("Duplicate parameter '{}'", parameter.key));
        }
    }
    keys.clear();
    for column in &dataset.columns {
        nonempty(&column.key, "Column key", 256)?;
        nonempty(&column.label, "Column label", 160)?;
        if !keys.insert(&column.key) {
            return Err(format!("Duplicate dataset column '{}'", column.key));
        }
        let kind: ReportDataType = enum_value(column.data_type, "column data type")?;
        let format: ReportNumberFormat = enum_value(column.number_format, "number format")?;
        if column.fraction_digits.is_some_and(|digits| digits > 28) {
            return Err("Fraction digits cannot exceed 28".into());
        }
        if format != ReportNumberFormat::Number
            && !matches!(kind, ReportDataType::Integer | ReportDataType::Decimal)
        {
            return Err("Number formatting requires a numeric column".into());
        }
        if format == ReportNumberFormat::Currency {
            if column.currency.is_empty() == column.currency_field.is_empty() {
                return Err(
                    "Currency formatting needs either a currency code or a currency field".into(),
                );
            }
            if !column.currency.is_empty()
                && (column.currency.len() != 3
                    || !column
                        .currency
                        .bytes()
                        .all(|byte| byte.is_ascii_uppercase()))
            {
                return Err("Currency codes must have three uppercase letters".into());
            }
        }
    }
    for column in &dataset.columns {
        if !column.currency_field.is_empty()
            && !dataset.columns.iter().any(|other| {
                other.key == column.currency_field && other.data_type == ReportDataType::Text as i32
            })
        {
            return Err(format!("Invalid currency field for '{}'", column.key));
        }
    }
    Ok(())
}

fn validate_dashboard(dashboard: &ReportDashboardDefinition) -> Result<(), String> {
    let mut query_keys = HashSet::new();
    if dashboard.queries.len() > 64 {
        return Err("A report allows at most 64 queries".into());
    }
    for query in &dashboard.queries {
        nonempty(&query.key, "Query key", 64)?;
        if !query_keys.insert(query.key.as_str()) {
            return Err(format!("Duplicate query key '{}'", query.key));
        }
        let dataset = query
            .definition
            .as_ref()
            .ok_or_else(|| format!("SQL · {}: query definition is missing", query.key))?;
        validate_dataset(dataset).map_err(|error| format!("SQL · {}: {error}", query.key))?;
    }
    let referenced = referenced_datasets(dashboard);
    let mut dataset_versions = HashSet::new();
    for reference in &dashboard.dataset_versions {
        if query_keys.contains(reference.dataset_id.as_str())
            || !referenced.contains(reference.dataset_id.as_str())
            || !dataset_versions.insert(&reference.dataset_id)
        {
            return Err(
                "Dataset version references must be unique and used by the dashboard".into(),
            );
        }
    }
    if dashboard.filters.len() > 32 || dashboard.panels.is_empty() || dashboard.panels.len() > 32 {
        return Err("Dashboards allow up to 32 filters and between 1 and 32 panels".into());
    }
    if dashboard.refresh_seconds != 0 && !(30..=86400).contains(&dashboard.refresh_seconds) {
        return Err("Refresh interval must be disabled or between 30 and 86400 seconds".into());
    }
    let mut filters = HashSet::new();
    let mut targets = HashSet::new();
    for filter in &dashboard.filters {
        let parameter = filter
            .parameter
            .as_ref()
            .ok_or("A dashboard filter needs a parameter")?;
        validate_parameter(parameter, true)?;
        if !filters.insert(&parameter.key) || filter.targets.is_empty() || filter.targets.len() > 32
        {
            return Err("Dashboard filters need unique keys and between 1 and 32 targets".into());
        }
        for target in &filter.targets {
            if !targets.insert((&target.dataset_id, &target.parameter_key)) {
                return Err("A dataset parameter cannot be controlled by multiple filters".into());
            }
        }
    }
    if let Some(period) = &dashboard.period {
        nonempty(&period.date_basis, "Period date basis", 160)?;
        let parameter = |key: &str, kind: ReportDataType| -> Result<(), String> {
            let parameter = dashboard
                .filters
                .iter()
                .filter_map(|filter| filter.parameter.as_ref())
                .find(|parameter| parameter.key == key)
                .ok_or("Period refers to an unknown filter")?;
            let actual_kind: ReportDataType =
                enum_value(parameter.data_type, "period filter type")?;
            if parameter.multiple || actual_kind != kind {
                return Err("Period filters must have the declared single-value type".into());
            }
            if !parameter.choices.is_empty() || parameter.lookup.is_some() {
                return Err(
                    "Period filters use the period selector instead of custom choices".into(),
                );
            }
            Ok(())
        };
        match period
            .selection
            .as_ref()
            .ok_or("A period selection is required")?
        {
            report_period::Selection::DateRange(range) => {
                parameter(&range.start_filter, ReportDataType::Date)?;
                parameter(&range.end_filter, ReportDataType::Date)?;
                if range.start_filter == range.end_filter {
                    return Err("A period needs distinct start and end filters".into());
                }
                let _: ReportPeriodBoundary =
                    enum_value(range.end_boundary, "period end boundary")?;
            }
            report_period::Selection::AccountingPeriodFilter(key) => {
                parameter(key, ReportDataType::Integer)?
            }
            report_period::Selection::AsOfFilter(key) => parameter(key, ReportDataType::Date)?,
        }
    }
    let mut panels = HashSet::new();
    for panel in &dashboard.panels {
        nonempty(&panel.id, "Panel ID", 64)?;
        nonempty(&panel.title, "Panel title", 160)?;
        nonempty(&panel.dataset_id, "Panel dataset", 64)?;
        if !panels.insert(&panel.id) {
            return Err("Panel IDs must be unique".into());
        }
        let _: ReportPanelKind = enum_value(panel.kind, "panel kind")?;
        let _: ReportOrientation = enum_value(panel.orientation, "orientation")?;
        let sort: ReportSortOrder = enum_value(panel.sort_order, "sort order")?;
        let _: ReportNullPolicy = enum_value(panel.null_policy, "null policy")?;
        if !(1..=12).contains(&panel.width) || !(160..=1200).contains(&panel.height) {
            return Err(format!(
                "Charts · {} [{}]: Panel width must be 1–12 and height 160–1200",
                panel.title, panel.id
            ));
        }
        if sort != ReportSortOrder::Source && panel.sort_field.is_empty() {
            return Err(format!(
                "Charts · {} [{}]: A sorted panel needs a sort field",
                panel.title, panel.id
            ));
        }
        if panel.axis_min.is_some_and(|number| !number.is_finite())
            || panel.axis_max.is_some_and(|number| !number.is_finite())
            || matches!((panel.axis_min, panel.axis_max), (Some(min), Some(max)) if min >= max)
        {
            return Err(format!(
                "Charts · {} [{}]: Invalid chart axis bounds",
                panel.title, panel.id
            ));
        }
        if panel.colors.len() > 32
            || panel.colors.iter().any(|color| {
                !matches!(color.len(), 4 | 7)
                    || !color.starts_with('#')
                    || !color[1..].bytes().all(|byte| byte.is_ascii_hexdigit())
            })
        {
            return Err(format!(
                "Charts · {} [{}]: Chart colors must be hexadecimal CSS colors",
                panel.title, panel.id
            ));
        }
        if panel.actions.len() > 8 {
            return Err(format!(
                "Charts · {} [{}]: A panel can have at most eight actions",
                panel.title, panel.id
            ));
        }
        for action in &panel.actions {
            nonempty(&action.label, "Action label", 160)?;
            match action
                .target
                .as_ref()
                .ok_or("An action target is required")?
            {
                report_panel_action::Target::Filter(action) => {
                    if action.bindings.is_empty()
                        || action.bindings.len() > 32
                        || action
                            .bindings
                            .iter()
                            .any(|binding| !filters.contains(&binding.filter_key))
                    {
                        return Err("Filter actions must target defined dashboard filters".into());
                    }
                }
                report_panel_action::Target::Record(action) => {
                    nonempty(&action.table_name, "Record table", 256)?;
                    nonempty(&action.id_field, "Record ID field", 256)?;
                }
                report_panel_action::Target::Dashboard(action) => {
                    nonempty(&action.dashboard_id, "Target dashboard", 64)?;
                    if action.bindings.len() > 32 {
                        return Err("A dashboard action can supply at most 32 filters".into());
                    }
                }
            }
        }
    }
    Ok(())
}

pub fn referenced_datasets(dashboard: &ReportDashboardDefinition) -> HashSet<&str> {
    dashboard
        .panels
        .iter()
        .map(|panel| panel.dataset_id.as_str())
        .chain(dashboard.filters.iter().filter_map(|filter| {
            filter
                .parameter
                .as_ref()?
                .lookup
                .as_ref()
                .map(|lookup| lookup.dataset_id.as_str())
        }))
        .collect()
}

pub fn validate_dashboard_datasets(
    dashboard: &ReportDashboardDefinition,
    datasets: &[ReportDatasetSnapshot],
) -> Result<(), String> {
    let datasets = datasets
        .iter()
        .map(|snapshot| {
            snapshot
                .definition
                .as_ref()
                .map(|definition| (snapshot.dataset_id.as_str(), definition))
                .ok_or("Missing dataset snapshot".to_string())
        })
        .collect::<Result<HashMap<_, _>, _>>()?;
    for id in referenced_datasets(dashboard) {
        if !datasets.contains_key(id) {
            return Err(format!("Dataset '{id}' is unavailable"));
        }
    }
    for filter in &dashboard.filters {
        let parameter = filter
            .parameter
            .as_ref()
            .ok_or("Missing filter parameter")?;
        for target in &filter.targets {
            let target_parameter = datasets
                .get(target.dataset_id.as_str())
                .and_then(|dataset| {
                    dataset
                        .parameters
                        .iter()
                        .find(|item| item.key == target.parameter_key)
                })
                .ok_or_else(|| {
                    format!(
                        "Unknown filter target '{}.{}'",
                        target.dataset_id, target.parameter_key
                    )
                })?;
            if parameter.data_type != target_parameter.data_type
                || parameter.multiple != target_parameter.multiple
            {
                return Err(format!(
                    "Filter '{}' has an incompatible dataset parameter",
                    parameter.key
                ));
            }
        }
        if let Some(lookup) = &parameter.lookup {
            let dataset = datasets
                .get(lookup.dataset_id.as_str())
                .ok_or("Unknown lookup dataset")?;
            if !dataset.columns.iter().any(|column| {
                column.key == lookup.value_field && column.data_type == parameter.data_type
            }) || !dataset
                .columns
                .iter()
                .any(|column| column.key == lookup.label_field)
            {
                return Err(format!("Invalid lookup fields for '{}'", parameter.key));
            }
            if filter
                .targets
                .iter()
                .any(|target| target.dataset_id == lookup.dataset_id)
            {
                return Err("A lookup filter cannot filter its own choice dataset".into());
            }
        }
    }
    for panel in &dashboard.panels {
        let dataset = datasets
            .get(panel.dataset_id.as_str())
            .ok_or("Unknown panel dataset")?;
        let columns: HashMap<_, _> = dataset
            .columns
            .iter()
            .map(|column| (column.key.as_str(), column))
            .collect();
        let kind: ReportPanelKind = enum_value(panel.kind, "panel kind")?;
        if panel.y_fields.iter().collect::<HashSet<_>>().len() != panel.y_fields.len()
            || panel.table_fields.iter().collect::<HashSet<_>>().len() != panel.table_fields.len()
        {
            return Err(format!(
                "Charts · {} [{}]: Panel field selections must be unique",
                panel.title, panel.id
            ));
        }
        let field = |key: &str| {
            columns
                .get(key)
                .copied()
                .ok_or_else(|| format!("Panel '{}' refers to unknown field '{key}'", panel.title))
        };
        for key in [
            &panel.x_field,
            &panel.series_field,
            &panel.size_field,
            &panel.sort_field,
        ]
        .into_iter()
        .filter(|key| !key.is_empty())
        .chain(panel.y_fields.iter())
        .chain(panel.table_fields.iter())
        {
            field(key)?;
        }
        if kind != ReportPanelKind::Table {
            if panel.y_fields.is_empty() || panel.y_fields.len() > 16 {
                return Err(format!(
                    "Charts · {} [{}]: Charts need between 1 and 16 measures",
                    panel.title, panel.id
                ));
            }
            for key in &panel.y_fields {
                let kind: ReportDataType = enum_value(field(key)?.data_type, "measure type")?;
                if !matches!(kind, ReportDataType::Integer | ReportDataType::Decimal) {
                    return Err(format!(
                        "Charts · {} [{}]: Chart measures must be numeric",
                        panel.title, panel.id
                    ));
                }
            }
            if !matches!(kind, ReportPanelKind::Kpi | ReportPanelKind::Gauge) {
                field(&panel.x_field)?;
            }
            if matches!(
                kind,
                ReportPanelKind::Pie
                    | ReportPanelKind::Donut
                    | ReportPanelKind::Treemap
                    | ReportPanelKind::Funnel
                    | ReportPanelKind::Gauge
                    | ReportPanelKind::Waterfall
                    | ReportPanelKind::Heatmap
                    | ReportPanelKind::Kpi
            ) && panel.y_fields.len() != 1
            {
                return Err(format!(
                    "Charts · {} [{}]: This panel kind requires exactly one measure",
                    panel.title, panel.id
                ));
            }
            if kind == ReportPanelKind::Heatmap {
                field(&panel.series_field)?;
            }
            for key in [
                (kind == ReportPanelKind::Scatter).then_some(panel.x_field.as_str()),
                (!panel.size_field.is_empty()).then_some(panel.size_field.as_str()),
            ]
            .into_iter()
            .flatten()
            {
                let data_type: ReportDataType =
                    enum_value(field(key)?.data_type, "numeric field type")?;
                if !matches!(data_type, ReportDataType::Integer | ReportDataType::Decimal) {
                    return Err(format!(
                        "Charts · {} [{}]: Scatter coordinates and size fields must be numeric",
                        panel.title, panel.id
                    ));
                }
            }
        }
        for action in &panel.actions {
            match action.target.as_ref().ok_or("Missing action target")? {
                report_panel_action::Target::Filter(action) => {
                    for binding in &action.bindings {
                        let source = field(&binding.column_key)?;
                        let target = dashboard
                            .filters
                            .iter()
                            .filter_map(|filter| filter.parameter.as_ref())
                            .find(|parameter| parameter.key == binding.filter_key)
                            .ok_or("Unknown action filter")?;
                        if source.data_type != target.data_type {
                            return Err("Action field and filter types must match".into());
                        }
                    }
                }
                report_panel_action::Target::Record(action) => {
                    if field(&action.id_field)?.data_type != ReportDataType::Integer as i32 {
                        return Err("Record navigation requires an integer ID field".into());
                    }
                }
                report_panel_action::Target::Dashboard(action) => {
                    for binding in &action.bindings {
                        field(&binding.column_key)?;
                    }
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod authoring_tests {
    use super::*;

    fn query() -> ReportDatasetDefinition {
        ReportDatasetDefinition {
            title: "Sales".into(),
            sql: "SELECT 1 AS total".into(),
            max_rows: 100,
            columns: vec![ReportDatasetColumn {
                key: "total".into(),
                label: "Total".into(),
                data_type: ReportDataType::Integer.into(),
                number_format: ReportNumberFormat::Number.into(),
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    #[test]
    fn viewing_date_mapping_preserves_old_definitions_and_validates_new_sources() {
        let original = query();
        let mut json = serde_json::to_value(&original).unwrap();
        json.as_object_mut().unwrap().remove("view_date");
        let mut dataset: ReportDatasetDefinition = serde_json::from_value(json).unwrap();
        assert_eq!(dataset, original);
        dataset.view_date = Some(ReportViewDate {
            table_name: "Invoices".into(),
            column_name: "Issued".into(),
        });
        assert!(validate_dataset(&dataset).is_ok());
        let copy: ReportDatasetDefinition =
            serde_json::from_slice(&serde_json::to_vec(&dataset).unwrap()).unwrap();
        assert_eq!(copy, dataset);
        dataset.view_date.as_mut().unwrap().column_name.clear();
        assert!(validate_dataset(&dataset).is_err());
    }

    #[test]
    fn unfinished_drafts_save_but_cannot_publish_and_unknown_types_are_rejected() {
        let mut dataset = query();
        dataset.sql.clear();
        let definition = |dataset| ReportDefinition {
            schema_version: REPORT_SCHEMA_VERSION,
            content: Some(report_definition::Content::Dataset(dataset)),
        };
        assert!(validate_draft(&definition(dataset.clone())).is_ok());
        assert!(validate_definition(&definition(dataset.clone())).is_err());
        dataset.columns[0].data_type = 999;
        assert!(validate_draft(&definition(dataset)).is_err());
    }

    #[test]
    fn embedded_queries_require_unique_keys_and_cannot_have_external_version_pins() {
        let mut dashboard = ReportDashboardDefinition {
            title: "Sales".into(),
            queries: vec![ReportQuery {
                key: "sales".into(),
                definition: Some(query()),
            }],
            panels: vec![ReportPanel {
                id: "total".into(),
                title: "Sales".into(),
                dataset_id: "sales".into(),
                kind: ReportPanelKind::Table.into(),
                orientation: ReportOrientation::Vertical.into(),
                sort_order: ReportSortOrder::Source.into(),
                null_policy: ReportNullPolicy::Gap.into(),
                width: 6,
                height: 360,
                ..Default::default()
            }],
            ..Default::default()
        };
        let definition = |dashboard| ReportDefinition {
            schema_version: REPORT_SCHEMA_VERSION,
            content: Some(report_definition::Content::Dashboard(dashboard)),
        };
        assert!(validate_definition(&definition(dashboard.clone())).is_ok());
        dashboard.queries.push(dashboard.queries[0].clone());
        assert!(validate_definition(&definition(dashboard.clone())).is_err());
        dashboard.queries.pop();
        dashboard.dataset_versions.push(ReportDatasetVersionRef {
            dataset_id: "sales".into(),
            version: 1,
        });
        assert!(validate_definition(&definition(dashboard)).is_err());
    }
}
