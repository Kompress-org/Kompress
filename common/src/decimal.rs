// common/src/decimal.rs
//!
//! The one canonical decimal spelling shared by the client and the server.
//!
//! Every `NUMERIC` column travels the wire as a string so no value passes
//! through `f64`. Both ends parse that string with [`parse_decimal_exact`], so
//! the client rejects exactly what the server would reject and a value that
//! parses locally is guaranteed to be accepted.

use rust_decimal::Decimal;

/// Parses boundary text exactly using rust_decimal's native syntax and range.
pub fn parse_decimal_exact(value: &str) -> Result<Decimal, String> {
    Decimal::from_str_exact(value).map_err(|error| error.to_string())
}

/// Writes boundary text while preserving the decimal's scale.
pub fn format_decimal(value: &Decimal) -> String {
    value.to_string()
}

/// Decimal JSON values are strings, parsed and written by the boundary API.
pub mod serde {
    use super::*;
    use ::serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub fn serialize<S: Serializer>(value: &Decimal, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&format_decimal(value))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Decimal, D::Error> {
        let value = String::deserialize(deserializer)?;
        parse_decimal_exact(&value).map_err(D::Error::custom)
    }
}

/// True for the `NUMERIC` data type reported by `GetTableStructure`.
pub fn is_decimal_data_type(data_type: &str) -> bool {
    data_type.trim().eq_ignore_ascii_case(DECIMAL_DATA_TYPE)
}

const DECIMAL_DATA_TYPE: &str = "NUMERIC";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_parser_rejects_ambiguous_or_non_finite_input() {
        for value in [
            "",
            " 1",
            "1 ",
            "1,00",
            "1e2",
            "NaN",
            "inf",
            "+inf",
            "--1",
            "-",
            "1.2.3",
            "79228162514264337593543950336",
            "8000000000000000000000000000.1",
            "0.00000000000000000000000000001",
        ] {
            assert!(
                parse_decimal_exact(value).is_err(),
                "unexpectedly accepted {value:?}"
            );
        }
    }

    #[test]
    fn parser_uses_native_syntax() {
        for (value, expected) in [("+5", "5"), ("1_000", "1000"), (".5", "0.5"), ("1.", "1")] {
            assert_eq!(format_decimal(&parse_decimal_exact(value).unwrap()), expected);
        }
    }

    #[test]
    fn canonical_parser_preserves_the_written_scale() {
        for value in [
            "0",
            "-0.01",
            "12.50",
            "12.500",
            "123456789012345678901.25",
            "-79228162514264337593543950335",
        ] {
            assert_eq!(
                parse_decimal_exact(value).unwrap().to_string(),
                value,
                "round trip changed {value:?}"
            );
        }
    }

    #[test]
    fn native_format_preserves_scale_and_parses_back() {
        for (value, written) in [
            ("0", "0"),
            ("0.00", "0.00"),
            ("-0.00", "0.00"),
            ("12.50", "12.50"),
            ("-0.010", "-0.010"),
            ("100", "100"),
            ("1000.000", "1000.000"),
            ("-79228162514264337593543950335", "-79228162514264337593543950335"),
        ] {
            let parsed = parse_decimal_exact(value).unwrap();
            assert_eq!(format_decimal(&parsed), written, "formatted {value:?}");
            assert_eq!(parse_decimal_exact(written).unwrap(), parsed);
        }
    }

    #[test]
    fn decimal_data_type_matches_only_unconstrained_numeric() {
        assert!(is_decimal_data_type("NUMERIC"));
        assert!(is_decimal_data_type("numeric"));
        for data_type in ["NUMERIC(12)", "NUMERIC(12,3)", "TEXT", "INT8", ""] {
            assert!(!is_decimal_data_type(data_type), "matched {data_type}");
        }
    }
}
