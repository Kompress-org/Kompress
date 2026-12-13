//! Save warning rules: Steel boolean conditions checked before saving a row.
//!
//! When a rule's Steel condition returns `#true`, the client displays a confirm
//! dialog (with `{Column}` placeholders filled from the form) and lets the user
//! either save anyway or cancel (optionally focusing `focus_column`).
//!
//! Conditions run on the sandboxed Steel engine with the standard table script
//! builtins plus `(blank? "col")` / `(blank? "table" "col")`.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::{Arc, Mutex, OnceLock, RwLock};

use serde::{Deserialize, Serialize};
use steel::parser::ast::ExprKind;
use steel::rvals::SteelVal;
use steel::steel_vm::engine::{Engine, GlobalCheckpoint};
use steel::steel_vm::register_fn::RegisterFn;

use crate::field_type::FieldType;
use crate::proto::kompress::table_interaction as proto;
use crate::steel::ScriptValue;
use crate::steel::client_runtime::expand_script_reference_shorthand;
use crate::steel::whitelist;

/// Extra Steel builtins available in save-warning conditions beyond the shared
/// table-script allowlist.
pub const INTERACTION_FUNCTIONS: &[&str] = &["blank?"];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DialogTone {
    #[default]
    Info,
    Warning,
    Danger,
}

impl DialogTone {
    pub const ALL: &'static [Self] = &[Self::Info, Self::Warning, Self::Danger];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Warning => "warning",
            Self::Danger => "danger",
        }
    }

    pub fn to_proto(self) -> proto::DialogTone {
        match self {
            Self::Info => proto::DialogTone::Info,
            Self::Warning => proto::DialogTone::Warning,
            Self::Danger => proto::DialogTone::Danger,
        }
    }

    pub fn from_proto(value: i32) -> Result<Self, String> {
        match proto::DialogTone::try_from(value) {
            Ok(proto::DialogTone::Info) => Ok(Self::Info),
            Ok(proto::DialogTone::Warning) => Ok(Self::Warning),
            Ok(proto::DialogTone::Danger) => Ok(Self::Danger),
            Ok(proto::DialogTone::Unspecified) | Err(_) => {
                Err(format!("dialog tone {value} is unknown"))
            }
        }
    }
}

impl std::fmt::Display for DialogTone {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TableInteractionRule {
    /// Unique among the table's rules.
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "yes")]
    pub enabled: bool,
    /// Rules are checked by position, then by name.
    #[serde(default)]
    pub position: i32,
    /// On an update, the rule is checked only when one of these columns
    /// changed. Empty means check on every save.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub only_when_changed_columns: Vec<String>,
    /// Sandboxed Steel boolean expression returning `#true` to show the warning.
    pub condition_script: String,
    /// Title and body may name columns in braces, such as `{Price}`, to show
    /// the column's current value.
    pub title: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub tone: DialogTone,
    /// Optional column the form focuses if the user cancels the save.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub focus_column: Option<String>,
}

fn yes() -> bool {
    true
}

/// The type and optional fixed currency of a column as rules read its values.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ColumnEvalMeta {
    pub field_type: FieldType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub currency: Option<String>,
}

impl ColumnEvalMeta {
    pub fn new(field_type: FieldType, currency: Option<String>) -> Self {
        Self {
            field_type,
            currency,
        }
    }
}

/// Form values passed into [`evaluate_save_warnings`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InteractionEvalRequest {
    pub table_name: String,
    /// Whether the row is being created rather than updated.
    pub is_new_row: bool,
    pub columns: HashMap<String, ColumnEvalMeta>,
    pub values: HashMap<String, String>,
    #[serde(default)]
    pub original_values: HashMap<String, String>,
}

/// A rendered confirm warning returned to the client when a rule's condition
/// evaluates to `#true`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TriggeredWarning {
    pub rule_name: String,
    pub title: String,
    pub body: String,
    pub tone: DialogTone,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub focus_column: Option<String>,
}

// ---------------------------------------------------------------------------
// Protobuf
// ---------------------------------------------------------------------------

impl From<&TableInteractionRule> for proto::TableInteractionRule {
    fn from(rule: &TableInteractionRule) -> Self {
        Self {
            name: rule.name.clone(),
            description: rule.description.clone(),
            enabled: rule.enabled,
            position: rule.position,
            only_when_changed_columns: rule.only_when_changed_columns.clone(),
            condition_script: rule.condition_script.clone(),
            title: rule.title.clone(),
            body: rule.body.clone(),
            tone: rule.tone.to_proto() as i32,
            focus_column: rule.focus_column.clone(),
        }
    }
}

impl TryFrom<proto::TableInteractionRule> for TableInteractionRule {
    type Error = String;

    fn try_from(rule: proto::TableInteractionRule) -> Result<Self, String> {
        let tone = DialogTone::from_proto(rule.tone)
            .map_err(|error| format!("interaction rule {}: {error}", rule.name))?;
        Ok(Self {
            name: rule.name,
            description: rule.description,
            enabled: rule.enabled,
            position: rule.position,
            only_when_changed_columns: rule.only_when_changed_columns,
            condition_script: rule.condition_script,
            title: rule.title,
            body: rule.body,
            tone,
            focus_column: rule.focus_column,
        })
    }
}

pub fn rules_to_proto(rules: &[TableInteractionRule]) -> Vec<proto::TableInteractionRule> {
    rules.iter().map(proto::TableInteractionRule::from).collect()
}

pub fn rules_from_proto(
    rules: Vec<proto::TableInteractionRule>,
) -> Result<Vec<TableInteractionRule>, String> {
    rules
        .into_iter()
        .map(TableInteractionRule::try_from)
        .collect()
}

// ---------------------------------------------------------------------------
// Validation & Steel inspection
// ---------------------------------------------------------------------------

fn blank(text: &str) -> bool {
    text.trim().is_empty()
}

pub fn validate_rule_structure(rule: &TableInteractionRule) -> Result<(), String> {
    if blank(&rule.name) {
        return Err("an interaction rule has a name".into());
    }
    let context = |error: String| format!("interaction rule {}: {error}", rule.name);
    if blank(&rule.condition_script) {
        return Err(context("the condition script is empty".into()));
    }
    if blank(&rule.title) {
        return Err(context("a warning dialog has a title".into()));
    }
    if rule.focus_column.as_deref().is_some_and(blank) {
        return Err(context("the focus column has a name".into()));
    }
    let mut changed = HashSet::new();
    for column in &rule.only_when_changed_columns {
        if blank(column) {
            return Err(context("a changed column has a name".into()));
        }
        if !changed.insert(column.as_str()) {
            return Err(context(format!("changed column {column} is listed twice")));
        }
    }
    Ok(())
}

pub fn validate_table_interactions(rules: &[TableInteractionRule]) -> Result<(), String> {
    let mut names = BTreeSet::new();
    for rule in rules {
        validate_rule_structure(rule)?;
        if !names.insert(rule.name.as_str()) {
            return Err(format!("interaction rule {} is listed twice", rule.name));
        }
    }
    Ok(())
}

/// Checks a rule's column references (including literal columns and tables
/// referenced in its Steel condition) against the table's known columns.
pub fn validate_rule_against_columns(
    table_name: &str,
    rule: &TableInteractionRule,
    columns: &HashMap<String, ColumnEvalMeta>,
) -> Result<(), String> {
    let (steel_columns, explicit_tables) = inspect_script_refs(&rule.condition_script, table_name);
    if let Some(other) = explicit_tables.iter().find(|table| table.as_str() != table_name) {
        return Err(format!(
            "interaction scripts read only their own table {table_name}, not {other}"
        ));
    }
    for column in rule
        .only_when_changed_columns
        .iter()
        .map(String::as_str)
        .chain(rule.focus_column.as_deref())
        .chain(steel_columns.iter().map(String::as_str))
    {
        if !columns.contains_key(column) {
            return Err(format!("{column} is not a column of {table_name}"));
        }
    }
    Ok(())
}

/// Every column display name referenced by `rule` (changed columns, focus
/// column, and Steel condition column references).
pub fn all_referenced_columns(rule: &TableInteractionRule, table_name: &str) -> BTreeSet<String> {
    let mut columns: BTreeSet<String> = rule
        .only_when_changed_columns
        .iter()
        .cloned()
        .chain(rule.focus_column.iter().cloned())
        .collect();
    let (steel_columns, _) = inspect_script_refs(&rule.condition_script, table_name);
    columns.extend(steel_columns);
    columns
}

/// Whether `rule`'s Steel condition explicitly hardcodes `table_name` (such as
/// `@Orders.Price`, `(steel_get_column "Orders" "Price")`, or
/// `(blank? "Orders" "Price")`). Same-table shorthand `@Price` or
/// `(blank? "Price")` does not hardcode the table name.
pub fn rule_explicitly_names_table(rule: &TableInteractionRule, table_name: &str) -> bool {
    let (_, explicit_tables) = inspect_script_refs(&rule.condition_script, table_name);
    explicit_tables.contains(table_name)
}

fn string_literal(expr: &ExprKind) -> Option<String> {
    match SteelVal::try_from(expr.clone()) {
        Ok(SteelVal::StringV(text)) => Some(text.to_string()),
        _ => None,
    }
}

fn collect_steel_refs(
    expr: &ExprKind,
    sentinel_table: &str,
    columns: &mut BTreeSet<String>,
    explicit_tables: &mut BTreeSet<String>,
) {
    match expr {
        ExprKind::Atom(_)
        | ExprKind::Define(_)
        | ExprKind::Set(_)
        | ExprKind::Macro(_)
        | ExprKind::SyntaxRules(_)
        | ExprKind::Require(_)
        | ExprKind::Return(_)
        | ExprKind::Quote(_) => {}
        ExprKind::If(node) => {
            collect_steel_refs(&node.test_expr, sentinel_table, columns, explicit_tables);
            collect_steel_refs(&node.then_expr, sentinel_table, columns, explicit_tables);
            collect_steel_refs(&node.else_expr, sentinel_table, columns, explicit_tables);
        }
        ExprKind::Begin(node) => {
            for item in &node.exprs {
                collect_steel_refs(item, sentinel_table, columns, explicit_tables);
            }
        }
        ExprKind::Let(node) => {
            for (_, value) in &node.bindings {
                collect_steel_refs(value, sentinel_table, columns, explicit_tables);
            }
            collect_steel_refs(&node.body_expr, sentinel_table, columns, explicit_tables);
        }
        ExprKind::LambdaFunction(node) => {
            collect_steel_refs(&node.body, sentinel_table, columns, explicit_tables);
        }
        ExprKind::Vector(node) => {
            for item in &node.args {
                collect_steel_refs(item, sentinel_table, columns, explicit_tables);
            }
        }
        ExprKind::List(list) => {
            if let Some(ExprKind::Atom(atom)) = list.args.first() {
                if let Some(name) = atom.ident().map(|ident| ident.to_string()) {
                    match (name.as_str(), list.args.as_slice()) {
                        ("steel_get_column", [_, table, column]) => {
                            if let Some(column) = string_literal(column) {
                                columns.insert(column);
                            }
                            if let Some(table) = string_literal(table) {
                                if table != sentinel_table {
                                    explicit_tables.insert(table);
                                }
                            }
                        }
                        ("blank?" | "has-var?", [_, column]) => {
                            if let Some(column) = string_literal(column) {
                                columns.insert(column);
                            }
                        }
                        ("blank?", [_, table, column]) => {
                            if let Some(column) = string_literal(column) {
                                columns.insert(column);
                            }
                            if let Some(table) = string_literal(table) {
                                explicit_tables.insert(table);
                            }
                        }
                        _ => {}
                    }
                }
            }
            for item in &list.args {
                collect_steel_refs(item, sentinel_table, columns, explicit_tables);
            }
        }
    }
}

fn inspect_script_refs(script: &str, table_name: &str) -> (BTreeSet<String>, BTreeSet<String>) {
    let mut columns = BTreeSet::new();
    let mut explicit_tables = BTreeSet::new();
    if blank(script) {
        return (columns, explicit_tables);
    }
    let sentinel = format!("__interaction_self_{table_name}__");
    let expanded = expand_script_reference_shorthand(script, &sentinel);
    let mut runtime = shared_runtime();
    if let Ok(ast) = runtime.vm.emit_expanded_ast(&expanded, None) {
        for expr in &ast {
            collect_steel_refs(expr, &sentinel, &mut columns, &mut explicit_tables);
        }
    }
    (columns, explicit_tables)
}

// ---------------------------------------------------------------------------
// Sandboxed Steel evaluation & text interpolation
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default)]
struct SteelContext {
    table: String,
    values: HashMap<String, Result<ScriptValue, String>>,
}

impl SteelContext {
    fn from_request(request: &InteractionEvalRequest) -> Self {
        let values = request
            .columns
            .iter()
            .map(|(column, meta)| {
                let raw = request
                    .values
                    .get(column)
                    .map(String::as_str)
                    .unwrap_or_default();
                let parsed = parse_form_value(meta, raw)
                    .map_err(|error| format!("column {column}: {error}"));
                (column.clone(), parsed)
            })
            .collect();
        Self {
            table: request.table_name.clone(),
            values,
        }
    }

    fn value(&self, table: &str, column: &str) -> Result<&ScriptValue, String> {
        if table != self.table {
            return Err(format!(
                "Interaction scripts read only their own table, not '{table}.{column}'"
            ));
        }
        self.values
            .get(column)
            .ok_or_else(|| format!("Script requested undeclared column '{table}.{column}'"))?
            .as_ref()
            .map_err(Clone::clone)
    }

    fn blank(&self, table: &str, column: &str) -> Result<bool, String> {
        if table != self.table {
            return Err(format!(
                "Interaction scripts read only their own table, not '{table}.{column}'"
            ));
        }
        match self.values.get(column) {
            None => Err(format!(
                "Script requested undeclared column '{table}.{column}'"
            )),
            Some(Ok(ScriptValue::Empty)) => Ok(true),
            Some(Ok(ScriptValue::Text(text))) => Ok(blank(text)),
            Some(Ok(_)) | Some(Err(_)) => Ok(false),
        }
    }
}

fn parse_form_value(meta: &ColumnEvalMeta, raw: &str) -> Result<ScriptValue, String> {
    if blank(raw) {
        return Ok(ScriptValue::Empty);
    }
    let trimmed = if meta.field_type == FieldType::Text {
        raw
    } else {
        raw.trim()
    };
    if meta.field_type.is_money() {
        let (amount, currency) = match trimmed.split_once(char::is_whitespace) {
            Some((amount, code)) => (amount.trim(), Some(code.trim())),
            None => (trimmed, None),
        };
        let amount = crate::decimal::parse_decimal_exact(amount)
            .map_err(|error| format!("'{raw}' is not an amount: {error}"))?;
        let currency = match (currency, meta.currency.as_deref()) {
            (Some(written), Some(fixed)) if written != fixed => {
                return Err(format!("'{raw}' is in {written}, not in {fixed}"));
            }
            (Some(written), _) => {
                crate::money::require_iso_currency_code(written)?;
                written
            }
            (None, Some(fixed)) => fixed,
            (None, None) => return Err(format!("'{raw}' names no currency")),
        };
        return crate::iso_money::money_from_decimal(amount, currency).map(ScriptValue::Money);
    }
    ScriptValue::from_input(trimmed, &meta.field_type, meta.currency.as_deref())
}

fn script_values_equal(left: &ScriptValue, right: &ScriptValue) -> bool {
    match (left, right) {
        (ScriptValue::Empty, ScriptValue::Empty) => true,
        (ScriptValue::Text(l), ScriptValue::Text(r)) => l == r,
        (ScriptValue::Boolean(l), ScriptValue::Boolean(r)) => l == r,
        (ScriptValue::Decimal(l), ScriptValue::Decimal(r)) => l.normalize() == r.normalize(),
        (ScriptValue::Money(l), ScriptValue::Money(r)) => {
            l.currency().iso_alpha_code == r.currency().iso_alpha_code
                && l.amount().normalize() == r.amount().normalize()
        }
        _ => false,
    }
}

fn column_changed(request: &InteractionEvalRequest, column: &str) -> bool {
    let now = request
        .values
        .get(column)
        .map(String::as_str)
        .unwrap_or_default();
    let before = request
        .original_values
        .get(column)
        .map(String::as_str)
        .unwrap_or_default();
    let Some(meta) = request.columns.get(column) else {
        return now != before;
    };
    match (parse_form_value(meta, now), parse_form_value(meta, before)) {
        (Ok(now), Ok(before)) => !script_values_equal(&now, &before),
        _ => now != before,
    }
}

/// Puts column values into a warning's text: `{Price}` becomes the formatted
/// value of `Price`. `{{` and `}}` write a literal brace, and an unknown name
/// stays as written.
pub fn interpolate_dialog_text(
    template: &str,
    values: &HashMap<String, String>,
    columns: &HashMap<String, ColumnEvalMeta>,
) -> String {
    let mut text = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(index) = rest.find(['{', '}']) {
        text.push_str(&rest[..index]);
        let tail = &rest[index..];
        if tail.starts_with("{{") || tail.starts_with("}}") {
            text.push_str(&tail[..1]);
            rest = &tail[2..];
            continue;
        }
        if tail.starts_with('}') {
            text.push('}');
            rest = &tail[1..];
            continue;
        }
        match tail[1..].find(['{', '}']) {
            Some(end) if tail[1 + end..].starts_with('}') => {
                let name = &tail[1..1 + end];
                if columns.contains_key(name) || values.contains_key(name) {
                    let raw = values.get(name).map(String::as_str).unwrap_or_default();
                    let formatted = columns
                        .get(name)
                        .and_then(|meta| parse_form_value(meta, raw).ok())
                        .map(|value| value.text())
                        .unwrap_or_else(|| raw.to_string());
                    text.push_str(&formatted);
                } else {
                    text.push_str(&tail[..end + 2]);
                }
                rest = &tail[end + 2..];
            }
            _ => {
                text.push('{');
                rest = &tail[1..];
            }
        }
    }
    text.push_str(rest);
    text
}

type SharedContext = Arc<RwLock<SteelContext>>;

fn read_context(context: &SharedContext) -> std::sync::RwLockReadGuard<'_, SteelContext> {
    match context.read() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

fn write_context(context: &SharedContext) -> std::sync::RwLockWriteGuard<'_, SteelContext> {
    match context.write() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

fn steel_error(message: impl Into<String>) -> steel::SteelErr {
    steel::SteelErr::new(steel::rerrs::ErrorKind::Generic, message.into())
}

fn string_arg(args: &[SteelVal], index: usize, function: &str) -> steel::rvals::Result<String> {
    match args.get(index) {
        Some(SteelVal::StringV(text)) => Ok(text.to_string()),
        Some(other) => Err(steel_error(format!("{function} takes text, got {other}"))),
        None => Err(steel_error(format!("{function} is missing an argument"))),
    }
}

struct InteractionRuntime {
    vm: Engine,
    context: SharedContext,
    baseline: GlobalCheckpoint,
}

impl InteractionRuntime {
    fn new() -> Self {
        let context = Arc::new(RwLock::new(SteelContext::default()));
        let mut vm = Engine::new();
        vm.register_fn("steel_get_column", {
            let ctx = Arc::clone(&context);
            move |table: String, column: String| -> Result<SteelVal, String> {
                read_context(&ctx)
                    .value(&table, &column)?
                    .clone()
                    .into_steel_value()
                    .map_err(|error| error.to_string())
            }
        });
        vm.register_fn("has-var?", {
            let ctx = Arc::clone(&context);
            move |column: String| -> bool {
                let ctx = read_context(&ctx);
                let table = ctx.table.clone();
                ctx.blank(&table, &column).is_ok_and(|is_blank| !is_blank)
            }
        });
        for name in [
            "steel_related_aggregate",
            "steel_related_count_rows",
            "steel_related_exists",
        ] {
            vm.register_value(
                name,
                SteelVal::anonymous_boxed_function(Arc::new(
                    move |_args: &[SteelVal]| -> steel::rvals::Result<SteelVal> {
                        Err(steel_error(format!(
                            "{name} is not available in interaction scripts"
                        )))
                    },
                )),
            );
        }
        let ctx = Arc::clone(&context);
        vm.register_value(
            "blank?",
            SteelVal::anonymous_boxed_function(Arc::new(move |args: &[SteelVal]| {
                let ctx = read_context(&ctx);
                let (table, column) = match args.len() {
                    1 => (ctx.table.clone(), string_arg(args, 0, "blank?")?),
                    2 => (string_arg(args, 0, "blank?")?, string_arg(args, 1, "blank?")?),
                    _ => return Err(steel_error("blank? takes a column, or a table and a column")),
                };
                ctx.blank(&table, &column)
                    .map(SteelVal::BoolV)
                    .map_err(steel_error)
            })),
        );
        steel_decimal::FunctionRegistry::register_all(&mut vm);
        crate::steel::money::register(&mut vm);
        let baseline = vm.environment_offset();
        Self {
            vm,
            context,
            baseline,
        }
    }

    fn validate(&mut self, script: &str, table_name: &str) -> Result<String, String> {
        if blank(script) {
            return Err("The condition script is empty".into());
        }
        let script = expand_script_reference_shorthand(script, table_name);
        whitelist::validate_script_with_extra_names(&mut self.vm, &script, INTERACTION_FUNCTIONS)
            .map_err(|error| format!("Unsafe Steel script rejected: {error}"))?;
        Ok(script)
    }

    fn eval_bool(
        &mut self,
        script: &str,
        table_name: &str,
        context: SteelContext,
    ) -> Result<bool, String> {
        let script = self.validate(script, table_name)?;
        let _ = self.vm.rollback_to_checkpoint(self.baseline);
        *write_context(&self.context) = context;
        let results = self
            .vm
            .call_function_by_name_with_args("clear-precision", Vec::new())
            .and_then(|_| self.vm.compile_and_run_raw_program(script))
            .map_err(|error| error.to_string());
        let _ = self.vm.rollback_to_checkpoint(self.baseline);
        *write_context(&self.context) = SteelContext::default();

        match results?.pop().unwrap_or(SteelVal::Void) {
            SteelVal::BoolV(value) => Ok(value),
            SteelVal::Void => Ok(false),
            value => Err(format!(
                "An interaction condition returns #true or #false, not {value}"
            )),
        }
    }
}

fn shared_runtime() -> std::sync::MutexGuard<'static, InteractionRuntime> {
    static RUNTIME: OnceLock<Mutex<InteractionRuntime>> = OnceLock::new();
    let runtime = RUNTIME.get_or_init(|| Mutex::new(InteractionRuntime::new()));
    match runtime.lock() {
        Ok(guard) => guard,
        Err(poisoned) => {
            let mut runtime = poisoned.into_inner();
            *runtime = InteractionRuntime::new();
            runtime
        }
    }
}

/// Checks an interaction condition script before it is stored.
pub fn validate_interaction_steel_script(script: &str, table_name: &str) -> Result<(), String> {
    shared_runtime().validate(script, table_name).map(|_| ())
}

/// Evaluates all applicable save-warning rules in `(position, name)` order and
/// returns the rendered warnings whose Steel conditions returned `#true`.
pub fn evaluate_save_warnings(
    rules: &[TableInteractionRule],
    request: &InteractionEvalRequest,
) -> Result<Vec<TriggeredWarning>, String> {
    let mut ordered: Vec<&TableInteractionRule> = rules.iter().collect();
    ordered.sort_by(|left, right| (left.position, &left.name).cmp(&(right.position, &right.name)));

    let context = SteelContext::from_request(request);
    let mut runtime = shared_runtime();
    let mut warnings = Vec::new();
    for rule in ordered {
        if !rule.enabled {
            continue;
        }
        if !request.is_new_row
            && !rule.only_when_changed_columns.is_empty()
            && !rule
                .only_when_changed_columns
                .iter()
                .any(|column| column_changed(request, column))
        {
            continue;
        }
        let triggered = runtime
            .eval_bool(&rule.condition_script, &request.table_name, context.clone())
            .map_err(|error| format!("interaction rule {}: {error}", rule.name))?;
        if triggered {
            warnings.push(TriggeredWarning {
                rule_name: rule.name.clone(),
                title: interpolate_dialog_text(&rule.title, &request.values, &request.columns),
                body: interpolate_dialog_text(&rule.body, &request.values, &request.columns),
                tone: rule.tone,
                focus_column: rule.focus_column.clone(),
            });
        }
    }
    Ok(warnings)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn columns() -> HashMap<String, ColumnEvalMeta> {
        HashMap::from([
            (
                "PC".into(),
                ColumnEvalMeta::new(FieldType::Money, Some("EUR".into())),
            ),
            (
                "NC".into(),
                ColumnEvalMeta::new(FieldType::Money, Some("EUR".into())),
            ),
            ("Note".into(), ColumnEvalMeta::new(FieldType::Text, None)),
        ])
    }

    fn zero_price_rule() -> TableInteractionRule {
        TableInteractionRule {
            name: "zero price".into(),
            description: "warn about a missing or zero price".into(),
            enabled: true,
            position: 1,
            only_when_changed_columns: vec!["PC".into()],
            condition_script: "(or (blank? \"PC\") (money-eq @PC (money-new \"EUR\" 0)))".into(),
            title: "Price is {PC}".into(),
            body: "Purchase price is {NC}. Save anyway?".into(),
            tone: DialogTone::Warning,
            focus_column: Some("PC".into()),
        }
    }

    fn request(form: &[(&str, &str)], original: &[(&str, &str)], is_new_row: bool) -> InteractionEvalRequest {
        InteractionEvalRequest {
            table_name: "Items".into(),
            is_new_row,
            columns: columns(),
            values: form.iter().map(|(k, v)| ((*k).into(), (*v).into())).collect(),
            original_values: original.iter().map(|(k, v)| ((*k).into(), (*v).into())).collect(),
        }
    }

    #[test]
    fn rule_round_trips_through_proto_and_serde() {
        let rule = zero_price_rule();
        let proto = proto::TableInteractionRule::from(&rule);
        assert_eq!(TableInteractionRule::try_from(proto), Ok(rule.clone()));

        let json = serde_json::to_value(&rule).unwrap();
        assert_eq!(serde_json::from_value::<TableInteractionRule>(json).unwrap(), rule);

        let mut bad_tone = proto::TableInteractionRule::from(&rule);
        bad_tone.tone = 0;
        assert!(TableInteractionRule::try_from(bad_tone).is_err());
    }

    #[test]
    fn validates_structure_columns_and_sandbox() {
        let cols = columns();
        let rule = zero_price_rule();
        assert_eq!(validate_table_interactions(std::slice::from_ref(&rule)), Ok(()));
        assert_eq!(validate_rule_against_columns("Items", &rule, &cols), Ok(()));
        assert_eq!(validate_interaction_steel_script(&rule.condition_script, "Items"), Ok(()));

        let mut bad_col = rule.clone();
        bad_col.condition_script = "(blank? \"Missing\")".into();
        assert!(validate_rule_against_columns("Items", &bad_col, &cols).is_err());

        let mut cross_table = rule.clone();
        cross_table.condition_script = "(blank? \"Other\" \"PC\")".into();
        assert!(validate_rule_against_columns("Items", &cross_table, &cols).is_err());

        assert!(validate_interaction_steel_script("(define x 1)", "Items").is_err());
        assert!(validate_interaction_steel_script("(display \"hi\")", "Items").is_err());
    }

    #[test]
    fn evaluates_warnings_with_interpolation_and_change_filter() {
        let rules = vec![zero_price_rule()];

        // New row with 0 price triggers warning with padded money text.
        let warnings = evaluate_save_warnings(&rules, &request(&[("PC", "0"), ("NC", "7.5")], &[], true)).unwrap();
        assert_eq!(warnings.len(), 1);
        assert_eq!(warnings[0].title, "Price is 0.00");
        assert_eq!(warnings[0].body, "Purchase price is 7.50. Save anyway?");
        assert_eq!(warnings[0].focus_column.as_deref(), Some("PC"));

        // Empty price also triggers warning.
        assert_eq!(evaluate_save_warnings(&rules, &request(&[], &[], true)).unwrap().len(), 1);

        // Non-zero price does not trigger.
        assert!(evaluate_save_warnings(&rules, &request(&[("PC", "12.50")], &[], true)).unwrap().is_empty());

        // Update where PC stayed equal (0 vs 0.00) is skipped by only_when_changed_columns.
        assert!(
            evaluate_save_warnings(&rules, &request(&[("PC", "0")], &[("PC", "0.00")], false))
                .unwrap()
                .is_empty()
        );

        // Update where PC changed to 0 triggers.
        assert_eq!(
            evaluate_save_warnings(&rules, &request(&[("PC", "0")], &[("PC", "5")], false))
                .unwrap()
                .len(),
            1
        );
    }

    #[test]
    fn inspects_column_and_explicit_table_references() {
        let shorthand = zero_price_rule();
        let refs = all_referenced_columns(&shorthand, "Items");
        assert!(refs.contains("PC"));
        assert!(!rule_explicitly_names_table(&shorthand, "Items"));

        let mut explicit = zero_price_rule();
        explicit.condition_script = "(blank? \"Items\" \"Note\")".into();
        assert!(rule_explicitly_names_table(&explicit, "Items"));
        assert!(all_referenced_columns(&explicit, "Items").contains("Note"));
    }
}
