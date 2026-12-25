use crate::field_type::FieldType;
use crate::proto::kompress::table_definition::MoneyRounding;
use crate::script_operations::AggregateOperation;
use crate::steel::whitelist;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, Once, OnceLock, RwLock};
use steel::rerrs::{ErrorKind, SteelErr};
use steel::rvals::{FromSteelVal, SteelVal};
use steel::steel_vm::engine::{Engine, GlobalCheckpoint};
use steel::steel_vm::register_fn::RegisterFn;
use steel_decimal::{Precision, ScriptDecimal};
use crate::iso_money::round_money;

use super::money::{ScriptMoney, script_number};

type SharedClientSteelContext = Arc<RwLock<ClientSteelContext>>;

thread_local! {
    static ACTIVE_CLIENT_CONTEXT: RefCell<Option<SharedClientSteelContext>> = const { RefCell::new(None) };
}

struct ActiveClientContextGuard {
    previous: Option<SharedClientSteelContext>,
}

impl ActiveClientContextGuard {
    fn enter(context: SharedClientSteelContext) -> Self {
        let previous = ACTIVE_CLIENT_CONTEXT.with(|slot| slot.borrow_mut().replace(context));
        Self { previous }
    }
}

impl Drop for ActiveClientContextGuard {
    fn drop(&mut self) {
        let previous = self.previous.take();
        ACTIVE_CLIENT_CONTEXT.with(|slot| *slot.borrow_mut() = previous);
    }
}

fn active_client_context() -> steel::rvals::Result<SharedClientSteelContext> {
    ACTIVE_CLIENT_CONTEXT
        .with(|slot| slot.borrow().clone())
        .ok_or_else(|| {
            SteelErr::new(
                ErrorKind::Generic,
                "No active client script context".to_string(),
            )
        })
}

fn steel_get_column_builtin(args: &[SteelVal]) -> steel::rvals::Result<SteelVal> {
    let ctx = active_client_context()?;
    match args {
        [column] => {
            let column = String::from_steelval(column)?;
            read_context(&ctx)
                .steel_get_own_column(&column)
                .map_err(|e| SteelErr::new(ErrorKind::Generic, e.to_string()))
        }
        [table, column] => {
            let table = String::from_steelval(table)?;
            let column = String::from_steelval(column)?;
            read_context(&ctx)
                .steel_get_column(&table, &column)
                .map_err(|e| SteelErr::new(ErrorKind::Generic, e.to_string()))
        }
        other => Err(SteelErr::new(
            ErrorKind::ArityMismatch,
            format!(
                "steel_get_column expects 1 or 2 arguments, got {}",
                other.len()
            ),
        )),
    }
}

#[derive(Debug, Clone, Default)]
pub struct ClientSteelContext {
    own_column_values: HashMap<String, ScriptValue>,
    presence_only_columns: HashSet<String>,
    column_values: HashMap<(String, String), ScriptValue>,
    aggregate_values: HashMap<(AggregateOperation, String, String, String), ScriptValue>,
    /// A related money sum lacks an amount, so the script has no result.
    missing_money_sum: bool,
    present_variables: HashSet<String>,
    /// The type and currency of the column the result is for.
    target: Option<(FieldType, Option<String>)>,
    target_money_rounding: MoneyRounding,
    target_column: Option<(String, String)>,
    current_table: String,
}

pub use super::ScriptValue;

struct ClientSteelRuntime {
    vm: Engine,
    context: SharedClientSteelContext,
    baseline: GlobalCheckpoint,
}

pub fn warm_client_runtime() {
    static WARM_CLIENT_RUNTIME: Once = Once::new();

    WARM_CLIENT_RUNTIME.call_once(|| {
        let builder = std::thread::Builder::new().name("client-steel-warmup".to_string());
        if builder
            .spawn(|| {
                let _ = shared_runtime();
            })
            .is_err()
        {
            let _ = shared_runtime();
        }
    });
}

pub fn execute_client_script_typed(
    script: &str,
    current_table: &str,
    context: ClientSteelContext,
) -> Result<Option<String>, String> {
    let runtime = shared_runtime();
    let mut runtime = match runtime.lock() {
        Ok(guard) => guard,
        Err(poisoned) => {
            let mut runtime = poisoned.into_inner();
            *runtime = ClientSteelRuntime::new();
            runtime
        }
    };
    runtime.execute(script, current_table, context)
}

pub use super::references::expand_script_reference_shorthand;

impl ClientSteelContext {
    pub fn new(
        column_values: HashMap<(String, String), ScriptValue>,
        aggregate_values: HashMap<(AggregateOperation, String, String, String), ScriptValue>,
        present_variables: HashSet<String>,
        target_type: FieldType,
        target_currency: Option<String>,
    ) -> Self {
        Self {
            own_column_values: HashMap::new(),
            presence_only_columns: HashSet::new(),
            column_values,
            aggregate_values,
            missing_money_sum: false,
            present_variables,
            target: Some((target_type, target_currency)),
            target_money_rounding: MoneyRounding::None,
            target_column: None,
            current_table: String::new(),
        }
    }

    pub fn with_own_column_values(
        mut self,
        own_column_values: HashMap<String, ScriptValue>,
    ) -> Self {
        self.own_column_values = own_column_values;
        self
    }

    pub fn with_presence_only_columns(mut self, columns: HashSet<String>) -> Self {
        self.presence_only_columns = columns;
        self
    }

    pub fn with_missing_money_sum(mut self, missing: bool) -> Self {
        self.missing_money_sum = missing;
        self
    }

    pub fn with_target_column(mut self, table: &str, column: &str) -> Self {
        self.target_column = Some((table.to_owned(), column.to_owned()));
        self
    }

    pub fn with_money_rounding(mut self, rounding: MoneyRounding) -> Self {
        self.target_money_rounding = rounding;
        self
    }

    fn steel_get_own_column(&self, column: &str) -> Result<SteelVal, SteelVal> {
        self.own_column_values
            .get(column)
            .cloned()
            .ok_or_else(|| {
                SteelVal::StringV(
                    format!(
                        "Script requested undeclared column '{}.{}'",
                        self.current_table, column
                    )
                    .into(),
                )
            })?
            .into_steel_value()
    }

    fn steel_get_column(&self, table: &str, column: &str) -> Result<SteelVal, SteelVal> {
        self.column_values
            .get(&(table.to_string(), column.to_string()))
            .cloned()
            .ok_or_else(|| {
                SteelVal::StringV(
                    format!("Script requested undeclared column '{table}.{column}'").into(),
                )
            })?
            .into_steel_value()
    }

    fn has_var(&self, var_name: &str) -> bool {
        self.present_variables.contains(var_name)
    }

    fn aggregate_value(
        &self,
        operation: AggregateOperation,
        table: &str,
        column: &str,
        anchor: &str,
    ) -> Result<ScriptValue, String> {
        self.aggregate_values
            .get(&(
                operation,
                table.to_string(),
                column.to_string(),
                anchor.to_string(),
            ))
            .cloned()
            .ok_or_else(|| {
                format!(
                    "Script requested undeclared aggregate '{}' on '{}' via '{}'",
                    operation, table, anchor
                )
            })
    }

    fn target_money_currency(&self) -> Option<&str> {
        self.target
            .as_ref()
            .filter(|(field_type, _)| field_type.is_money())
            .and_then(|(_, currency)| currency.as_deref())
    }
}

impl ClientSteelRuntime {
    fn new() -> Self {
        let context = Arc::new(RwLock::new(ClientSteelContext::default()));
        let mut vm = Engine::new();
        register_steel_functions(&mut vm, Arc::clone(&context));
        register_decimal_math_functions(&mut vm);
        register_money_functions(&mut vm);
        super::einvoice::register(&mut vm);
        let baseline = vm.environment_offset();

        Self {
            vm,
            context,
            baseline,
        }
    }

    fn execute(
        &mut self,
        script: &str,
        current_table: &str,
        mut context: ClientSteelContext,
    ) -> Result<Option<String>, String> {
        let is_present = |value: &ScriptValue| {
            !matches!(value, ScriptValue::Empty)
                && !matches!(value, ScriptValue::Text(text) if text.is_empty())
        };
        let inputs_present = context
            .own_column_values
            .iter()
            .filter(|(column, _)| !context.presence_only_columns.contains(*column))
            .filter(|(column, _)| {
                context
                    .target_column
                    .as_ref()
                    .is_none_or(|(table, target)| table != current_table || target != *column)
            })
            .map(|(_, value)| is_present(value))
            .chain(
                context
                    .column_values
                    .values()
                    .map(is_present),
            );
        if context.missing_money_sum
            || super::presence::derivation_decision(inputs_present)
                == super::presence::DerivationDecision::Empty
        {
            return Ok(Some(String::new()));
        }
        context.current_table = current_table.to_owned();
        let script = expand_script_reference_shorthand(script);
        whitelist::validate_script_against_whitelist(&mut self.vm, &script)
            .map_err(|error| format!("Unsafe Steel script rejected: {error}"))?;
        let target_money_rounding = context.target_money_rounding;
        let target_money_currency = context.target_money_currency().map(str::to_string);
        let target = context.target.clone();

        self.reset_runtime_state();
        *write_context(&self.context) = context;
        let _active_context = ActiveClientContextGuard::enter(Arc::clone(&self.context));

        // A script's `(set-precision n)` stays in the engine: clear it before
        // the run, and round the results with it after.
        let results = self
            .vm
            .call_function_by_name_with_args("clear-precision", Vec::new())
            .and_then(|_| self.vm.compile_and_run_raw_program(script))
            .map_err(|error| error.to_string())
            .and_then(|values| {
                let precision = Precision::of(&self.vm).map_err(|error| error.to_string())?;
                values.into_iter().map(|value| super::round_result(precision, value)).collect()
            });

        self.reset_runtime_state();
        *write_context(&self.context) = ClientSteelContext::default();

        let results = results?;
        Ok(process_string_results(
            results,
            target_money_currency.as_deref(),
            target_money_rounding,
            target.as_ref(),
        )?
        .pop())
    }

    fn reset_runtime_state(&mut self) {
        let _ = self.vm.rollback_to_checkpoint(self.baseline);
    }
}

fn shared_runtime() -> &'static Mutex<ClientSteelRuntime> {
    static CLIENT_STEEL_RUNTIME: OnceLock<Mutex<ClientSteelRuntime>> = OnceLock::new();

    CLIENT_STEEL_RUNTIME.get_or_init(|| Mutex::new(ClientSteelRuntime::new()))
}

fn read_context(
    context: &SharedClientSteelContext,
) -> std::sync::RwLockReadGuard<'_, ClientSteelContext> {
    match context.read() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

fn write_context(
    context: &SharedClientSteelContext,
) -> std::sync::RwLockWriteGuard<'_, ClientSteelContext> {
    match context.write() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

fn register_steel_functions(vm: &mut Engine, context: SharedClientSteelContext) {
    vm.register_value("steel_get_column", SteelVal::FuncV(steel_get_column_builtin));

    vm.register_fn("steel_related_aggregate", {
        let ctx = Arc::clone(&context);
        move |operation: String,
              table: String,
              column: String,
              anchor: String|
              -> Result<SteelVal, String> {
            let context = read_context(&ctx);
            let operation = operation
                .parse::<AggregateOperation>()
                .map_err(|error| error.to_string())?;
            let value = context.aggregate_value(operation, &table, &column, &anchor)?;
            value.into_steel_value().map_err(|error| error.to_string())
        }
    });
    vm.register_fn("steel_related_count_rows", {
        let ctx = Arc::clone(&context);
        move |table: String, anchor: String| -> Result<SteelVal, String> {
            let context = read_context(&ctx);
            let value =
                context.aggregate_value(AggregateOperation::CountRows, &table, "", &anchor)?;
            value.into_steel_value().map_err(|error| error.to_string())
        }
    });
    vm.register_fn("steel_related_exists", {
        let ctx = Arc::clone(&context);
        move |table: String, anchor: String| -> Result<SteelVal, String> {
            let context = read_context(&ctx);
            let value = context.aggregate_value(AggregateOperation::Exists, &table, "", &anchor)?;
            value.into_steel_value().map_err(|error| error.to_string())
        }
    });
    vm.register_fn(
        "quantity-add",
        |_table: String, _column: String, amount: SteelVal| preview_quantity_effect(amount),
    );
    vm.register_fn(
        "quantity-subtract",
        |_table: String, _column: String, amount: SteelVal| preview_quantity_effect(amount),
    );

    vm.register_fn(
        "boolean-contribute",
        |_table: String, _column: String, value: bool| value,
    );
    vm.register_fn(
        "enum-push",
        |_table: String, _column: String, option: String, _date: String| option,
    );

    vm.register_fn("has-var?", {
        let ctx = Arc::clone(&context);
        move |var_name: String| read_context(&ctx).has_var(&var_name)
    });
}

fn register_decimal_math_functions(vm: &mut Engine) {
    steel_decimal::FunctionRegistry::register_all(vm);
}

fn register_money_functions(vm: &mut Engine) {
    super::money::register(vm);
}

fn preview_quantity_effect(value: SteelVal) -> Result<SteelVal, String> {
    let amount = if let Ok(money) = ScriptMoney::from_steelval(&value) {
        *money.inner().amount()
    } else {
        script_number(&value)
            .map_err(|_| "Quantity ledger amount must be decimal or money".to_string())?
    };
    if amount <= rust_decimal::Decimal::ZERO {
        return Err("Quantity ledger amount must be greater than zero".to_string());
    }
    Ok(value)
}

/// The results as the text a form shows. With a target, each is first read
/// as a value of the target column, as the server reads it.
fn process_string_results(
    results: Vec<SteelVal>,
    target_money_currency: Option<&str>,
    target_money_rounding: MoneyRounding,
    target: Option<&(FieldType, Option<String>)>,
) -> Result<Vec<String>, String> {
    let mut strings = Vec::new();
    for result in results {
        let value = if matches!(result, SteelVal::Void) {
            ScriptValue::Empty
        } else if let Some(expected_currency) = target_money_currency {
            let money = ScriptMoney::from_steelval(&result)
                .map_err(|_| format!("Money target requires a money result, got {result:?}"))?;
            if money.inner().currency().iso_alpha_code != expected_currency {
                return Err(format!(
                    "Money target uses {}, but script returned {}",
                    expected_currency,
                    money.inner().currency().iso_alpha_code
                ));
            }
            ScriptValue::Money(round_money(*money.inner(), target_money_rounding))
        } else if let Ok(decimal) = ScriptDecimal::from_steelval(&result) {
            ScriptValue::Decimal(decimal.get())
        } else if let Ok(money) = ScriptMoney::from_steelval(&result) {
            ScriptValue::Money(*money.inner())
        } else {
            match result {
                SteelVal::StringV(s) => ScriptValue::Text(s.to_string()),
                SteelVal::NumV(n) => return Err(format!("Inexact numeric script result: {n:?}")),
                // Whole-number arithmetic gives a Steel integer.
                SteelVal::IntV(i) => ScriptValue::Decimal(i.into()),
                SteelVal::BoolV(b) => ScriptValue::Boolean(b),
                value => return Err(format!("Unsupported Steel script result: {value:?}")),
            }
        };
        let value = match target {
            Some((FieldType::Money, None)) if matches!(&value, ScriptValue::Money(money) if money.amount().is_zero()) => ScriptValue::Empty,
            Some((field_type, currency)) => value.for_column(field_type, currency.as_deref())?,
            None => value,
        };
        strings.push(value.text());
    }
    Ok(strings)
}

/// Column types a script may not read.
pub fn is_prohibited_type(field_type: &FieldType) -> bool {
    matches!(field_type, FieldType::BigInt)
}

#[cfg(test)]
include!("client_runtime_tests.rs");
