use steel::steel_vm::{engine::Engine, register_fn::RegisterFn};

use crate::decimal::{format_decimal, parse_decimal_exact};

/// Keep the library's arithmetic and precision controls behind our text boundary.
pub fn register(engine: &mut Engine) {
    engine.register_fn("set-precision", steel_decimal::set_precision);
    engine.register_fn("get-precision", steel_decimal::get_precision);
    engine.register_fn("clear-precision", steel_decimal::clear_precision);

    macro_rules! numeric {
        ($name:literal, $operation:ident, $($argument:ident),+) => {
            engine.register_fn($name, |$($argument: String),+| -> Result<String, String> {
                $(let $argument = format_decimal(&parse_decimal_exact(&$argument)?);)+
                let result = steel_decimal::$operation($($argument),+)?;
                Ok(format_decimal(&parse_decimal_exact(&result)?))
            });
        };
    }
    numeric!("to-decimal", to_decimal, value);
    numeric!("decimal-add", decimal_add, left, right);
    numeric!("decimal-sub", decimal_sub, left, right);
    numeric!("decimal-mul", decimal_mul, left, right);
    numeric!("decimal-div", decimal_div, left, right);
    numeric!("decimal-pow", decimal_pow, left, right);
    numeric!("decimal-sqrt", decimal_sqrt, value);
    numeric!("decimal-ln", decimal_ln, value);
    numeric!("decimal-log10", decimal_log10, value);
    numeric!("decimal-exp", decimal_exp, value);
    numeric!("decimal-sin", decimal_sin, value);
    numeric!("decimal-cos", decimal_cos, value);
    numeric!("decimal-tan", decimal_tan, value);
    numeric!("decimal-abs", decimal_abs, value);
    numeric!("decimal-min", decimal_min, left, right);
    numeric!("decimal-max", decimal_max, left, right);
    numeric!("decimal-percentage", decimal_percentage, amount, percentage);
    numeric!("decimal-compound", decimal_compound, principal, rate, time);

    macro_rules! comparison {
        ($name:literal, $operation:ident) => {
            engine.register_fn(
                $name,
                |left: String, right: String| -> Result<bool, String> {
                    let left = parse_decimal_exact(&left)?;
                    let right = parse_decimal_exact(&right)?;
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
        |value: String, places: i32| -> Result<String, String> {
            let value = format_decimal(&parse_decimal_exact(&value)?);
            let result = steel_decimal::decimal_round(value, places)?;
            Ok(format_decimal(&parse_decimal_exact(&result)?))
        },
    );
    engine.register_fn(
        "decimal-format",
        |value: String, precision: u32| -> Result<String, String> {
            let value = format_decimal(&parse_decimal_exact(&value)?);
            let result = steel_decimal::decimal_format(value, precision)?;
            Ok(format_decimal(&parse_decimal_exact(&result)?))
        },
    );
    engine.register_fn("decimal-zero", || {
        format_decimal(&rust_decimal::Decimal::ZERO)
    });
    engine.register_fn("decimal-one", || {
        format_decimal(&rust_decimal::Decimal::ONE)
    });
    engine.register_fn("decimal-pi", || format_decimal(&rust_decimal::Decimal::PI));
    engine.register_fn("decimal-e", || format_decimal(&rust_decimal::Decimal::E));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scripts_use_the_shared_exact_boundary() {
        let mut engine = Engine::new();
        register(&mut engine);
        let result = engine
            .compile_and_run_raw_program(r#"(decimal-add "1.50" "+5")"#)
            .unwrap();
        let steel::rvals::SteelVal::StringV(result) = result.last().unwrap() else {
            panic!("expected decimal text");
        };
        assert_eq!(result.as_str(), "6.50");
        assert!(
            engine
                .compile_and_run_raw_program(r#"(decimal-add "1e2" "0")"#)
                .is_err()
        );
        assert!(
            engine
                .compile_and_run_raw_program(
                    r#"(decimal-eq "0.00000000000000000000000000001" "0")"#
                )
                .is_err()
        );
    }
}
