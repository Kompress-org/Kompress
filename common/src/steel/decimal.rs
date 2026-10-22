use steel::steel_vm::{engine::Engine, register_fn::RegisterFn};

use crate::decimal::parse_decimal_exact;
use rust_decimal::{Decimal, MathematicalOps};

pub type ScriptDecimal = super::money::SteelValue<rust_decimal::Decimal>;

/// Register typed decimal arithmetic and the execution precision controls.
pub fn register(engine: &mut Engine) {
    engine.register_type::<ScriptDecimal>("decimal?");
    engine.register_fn("decimal", |value: String| {
        parse_decimal_exact(&value).map(ScriptDecimal::new)
    });
    engine.register_fn("set-precision", steel_decimal::set_precision);
    engine.register_fn("get-precision", steel_decimal::get_precision);
    engine.register_fn("clear-precision", steel_decimal::clear_precision);

    macro_rules! numeric {
        ($name:literal, $operation:ident, $($argument:ident),+) => {
            engine.register_fn($name, |$($argument: ScriptDecimal),+| -> Result<ScriptDecimal, String> {
                $(let $argument = $argument.into_inner();)+
                $operation($($argument),+)
                    .map(with_precision)
                    .ok_or_else(|| format!("{} failed or overflowed", $name))
            });
        };
    }
    numeric!("decimal-add", add, left, right);
    numeric!("decimal-sub", sub, left, right);
    numeric!("decimal-mul", mul, left, right);
    numeric!("decimal-div", div, left, right);
    numeric!("decimal-pow", pow, left, right);
    numeric!("decimal-sqrt", sqrt, value);
    numeric!("decimal-ln", ln, value);
    numeric!("decimal-log10", log10, value);
    numeric!("decimal-exp", exp, value);
    numeric!("decimal-sin", sin, value);
    numeric!("decimal-cos", cos, value);
    numeric!("decimal-tan", tan, value);
    numeric!("decimal-percentage", percentage, amount, percent);
    numeric!("decimal-compound", compound, principal, rate, time);
    engine.register_fn("to-decimal", |value: ScriptDecimal| with_precision(value.into_inner()));
    engine.register_fn("decimal-abs", |value: ScriptDecimal| with_precision(value.inner().abs()));
    engine.register_fn("decimal-min", |left: ScriptDecimal, right: ScriptDecimal| {
        with_precision(left.into_inner().min(right.into_inner()))
    });
    engine.register_fn("decimal-max", |left: ScriptDecimal, right: ScriptDecimal| {
        with_precision(left.into_inner().max(right.into_inner()))
    });

    macro_rules! comparison {
        ($name:literal, $operation:ident) => {
            engine.register_fn(
                $name,
                |left: ScriptDecimal, right: ScriptDecimal| -> Result<bool, String> {
                    let left = left.into_inner();
                    let right = right.into_inner();
                    Ok(left.$operation(&right))
                },
            );
        };
    }
    comparison!("decimal-eq", eq);
    comparison!("decimal-gt", gt);
    comparison!("decimal-gte", ge);
    comparison!("decimal-lt", lt);
    comparison!("decimal-lte", le);

    engine.register_fn(
        "decimal-round",
        |value: ScriptDecimal, places: i32| -> Result<ScriptDecimal, String> {
            Ok(ScriptDecimal::new(if places < 0 {
                value.into_inner()
            } else {
                value.inner().round_dp(places as u32)
            }))
        },
    );
    engine.register_fn(
        "decimal-format",
        |value: ScriptDecimal, precision: u32| -> Result<ScriptDecimal, String> {
            if precision > 28 {
                return Err("Maximum precision is 28 decimal places".to_string());
            }
            Ok(ScriptDecimal::new(value.inner().round_dp(precision)))
        },
    );
    engine.register_fn("decimal-zero", || {
        ScriptDecimal::new(rust_decimal::Decimal::ZERO)
    });
    engine.register_fn("decimal-one", || {
        ScriptDecimal::new(rust_decimal::Decimal::ONE)
    });
    engine.register_fn("decimal-pi", || ScriptDecimal::new(rust_decimal::Decimal::PI));
    engine.register_fn("decimal-e", || ScriptDecimal::new(rust_decimal::Decimal::E));
}

fn with_precision(value: Decimal) -> ScriptDecimal {
    ScriptDecimal::new(match steel_decimal::get_execution_precision() {
        Some(precision) => value.round_dp(precision),
        None => value,
    })
}

fn add(left: Decimal, right: Decimal) -> Option<Decimal> {
    left.checked_add(right)
}

fn sub(left: Decimal, right: Decimal) -> Option<Decimal> {
    left.checked_sub(right)
}

fn mul(left: Decimal, right: Decimal) -> Option<Decimal> {
    left.checked_mul(right)
}

fn div(left: Decimal, right: Decimal) -> Option<Decimal> {
    left.checked_div(right)
}

fn pow(left: Decimal, right: Decimal) -> Option<Decimal> {
    left.checked_powd(right)
}

fn sqrt(value: Decimal) -> Option<Decimal> {
    value.sqrt()
}

fn ln(value: Decimal) -> Option<Decimal> {
    value.checked_ln()
}

fn log10(value: Decimal) -> Option<Decimal> {
    value.checked_log10()
}

fn exp(value: Decimal) -> Option<Decimal> {
    value.checked_exp()
}

fn sin(value: Decimal) -> Option<Decimal> {
    value.checked_sin()
}

fn cos(value: Decimal) -> Option<Decimal> {
    value.checked_cos()
}

fn tan(value: Decimal) -> Option<Decimal> {
    value.checked_tan()
}

fn percentage(amount: Decimal, percent: Decimal) -> Option<Decimal> {
    amount.checked_mul(percent)?.checked_div(Decimal::from(100))
}

fn compound(principal: Decimal, rate: Decimal, time: Decimal) -> Option<Decimal> {
    principal.checked_mul(Decimal::ONE.checked_add(rate)?.checked_powd(time)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scripts_use_the_shared_exact_boundary() {
        let mut engine = Engine::new();
        register(&mut engine);
        let result = engine
            .compile_and_run_raw_program(super::super::decimal_transform::transform("(+ 1.50 5)").unwrap())
            .unwrap();
        use steel::rvals::FromSteelVal;
        let result = ScriptDecimal::from_steelval(result.last().unwrap()).unwrap();
        assert_eq!(crate::decimal::format_decimal(result.inner()), "6.50");
        assert!(engine.compile_and_run_raw_program(r#"(decimal-add "1" "2")"#).is_err());
        assert!(
            engine
                .compile_and_run_raw_program(r#"(decimal "1e2")"#)
                .is_err()
        );
        assert!(
            engine
                .compile_and_run_raw_program(
                    r#"(decimal "0.00000000000000000000000000001")"#
                )
                .is_err()
        );
    }
}
