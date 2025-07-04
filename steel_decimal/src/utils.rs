// src/utils.rs
use steel::rvals::SteelVal;
use rust_decimal::prelude::*;
use std::str::FromStr;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ConversionError {
    #[error("Invalid decimal format: {0}")]
    InvalidDecimal(String),
    #[error("Unsupported SteelVal type: {0:?}")]
    UnsupportedType(SteelVal),
    #[error("Type conversion failed: {0}")]
    ConversionFailed(String),
}

/// Utility functions for converting between Rust types and Steel values
pub struct TypeConverter;

impl TypeConverter {
    /// Convert a SteelVal to a Decimal
    pub fn steel_val_to_decimal(val: &SteelVal) -> Result<Decimal, ConversionError> {
        match val {
            SteelVal::StringV(s) => {
                Decimal::from_str(&s.to_string())
                    .map_err(|e| ConversionError::InvalidDecimal(format!("{}: {}", s, e)))
            }
            SteelVal::NumV(n) => {
                Decimal::try_from(*n)
                    .map_err(|e| ConversionError::InvalidDecimal(format!("{}: {}", n, e)))
            }
            SteelVal::IntV(i) => {
                Ok(Decimal::from(*i))
            }
            _ => Err(ConversionError::UnsupportedType(val.clone()))
        }
    }

    /// Convert a Decimal to a SteelVal string
    pub fn decimal_to_steel_val(decimal: Decimal) -> SteelVal {
        SteelVal::StringV(decimal.to_string().into())
    }

    /// Convert multiple SteelVals to strings
    pub fn steel_vals_to_strings(vals: Vec<SteelVal>) -> Result<Vec<String>, ConversionError> {
        vals.into_iter()
            .map(|val| Self::steel_val_to_string(val))
            .collect()
    }

    /// Convert a single SteelVal to a string
    pub fn steel_val_to_string(val: SteelVal) -> Result<String, ConversionError> {
        match val {
            SteelVal::StringV(s) => Ok(s.to_string()),
            SteelVal::NumV(n) => Ok(n.to_string()),
            SteelVal::IntV(i) => Ok(i.to_string()),
            SteelVal::BoolV(b) => Ok(b.to_string()),
            SteelVal::VectorV(v) => {
                let string_values: Result<Vec<String>, _> = v.iter()
                    .map(|item| Self::steel_val_to_string(item.clone()))
                    .collect();
                
                match string_values {
                    Ok(strings) => Ok(strings.join(",")),
                    Err(e) => Err(e),
                }
            }
            _ => Err(ConversionError::UnsupportedType(val))
        }
    }

    /// Convert a string to a validated decimal string
    pub fn validate_decimal_string(s: &str) -> Result<String, ConversionError> {
        Decimal::from_str(s)
            .map(|d| d.to_string())
            .map_err(|e| ConversionError::InvalidDecimal(format!("{}: {}", s, e)))
    }

    /// Convert common Rust types to decimal strings
    pub fn f64_to_decimal_string(f: f64) -> Result<String, ConversionError> {
        Decimal::try_from(f)
            .map(|d| d.to_string())
            .map_err(|e| ConversionError::ConversionFailed(format!("f64 to decimal: {}", e)))
    }

    pub fn i64_to_decimal_string(i: i64) -> String {
        Decimal::from(i).to_string()
    }

    pub fn u64_to_decimal_string(u: u64) -> String {
        Decimal::from(u).to_string()
    }
}

/// Utility functions for script validation and analysis
pub struct ScriptAnalyzer;

impl ScriptAnalyzer {
    /// Check if a string looks like a valid decimal number
    pub fn is_decimal_like(s: &str) -> bool {
        Decimal::from_str(s.trim()).is_ok()
    }

    /// Extract all string literals from a script (simple regex-based approach)
    pub fn extract_string_literals(script: &str) -> Vec<String> {
        let re = regex::Regex::new(r#""([^"]*)"#).unwrap();
        re.captures_iter(script)
            .map(|cap| cap[1].to_string())
            .collect()
    }

    /// Count function calls in a script
    pub fn count_function_calls(script: &str, function_name: &str) -> usize {
        let pattern = format!(r"\({}\s+", regex::escape(function_name));
        let re = regex::Regex::new(&pattern).unwrap();
        re.find_iter(script).count()
    }

    /// Check if script contains any decimal functions
    pub fn contains_decimal_functions(script: &str) -> bool {
        let decimal_functions = [
            "decimal-add", "decimal-sub", "decimal-mul", "decimal-div",
            "decimal-pow", "decimal-sqrt", "decimal-ln", "decimal-log10", "decimal-exp",
            "decimal-sin", "decimal-cos", "decimal-tan",
            "decimal-gt", "decimal-gte", "decimal-lt", "decimal-lte", "decimal-eq",
            "decimal-abs", "decimal-round", "decimal-min", "decimal-max",
        ];

        decimal_functions.iter().any(|func| script.contains(func))
    }
}

/// Utility functions for working with decimal precision
pub struct DecimalPrecision;

impl DecimalPrecision {
    /// Set precision for a decimal string
    pub fn set_precision(decimal_str: &str, precision: u32) -> Result<String, ConversionError> {
        let decimal = Decimal::from_str(decimal_str)
            .map_err(|e| ConversionError::InvalidDecimal(format!("{}: {}", decimal_str, e)))?;
        
        Ok(decimal.round_dp(precision).to_string())
    }

    /// Get the number of decimal places in a decimal string
    pub fn get_decimal_places(decimal_str: &str) -> Result<u32, ConversionError> {
        let decimal = Decimal::from_str(decimal_str)
            .map_err(|e| ConversionError::InvalidDecimal(format!("{}: {}", decimal_str, e)))?;
        
        Ok(decimal.scale())
    }

    /// Normalize decimal string (remove trailing zeros)
    pub fn normalize(decimal_str: &str) -> Result<String, ConversionError> {
        let decimal = Decimal::from_str(decimal_str)
            .map_err(|e| ConversionError::InvalidDecimal(format!("{}: {}", decimal_str, e)))?;
        
        Ok(decimal.normalize().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_steel_val_to_decimal() {
        let string_val = SteelVal::StringV("123.456".into());
        let result = TypeConverter::steel_val_to_decimal(&string_val);
        assert!(result.is_ok());
        assert_eq!(result.unwrap().to_string(), "123.456");

        let int_val = SteelVal::IntV(42);
        let result = TypeConverter::steel_val_to_decimal(&int_val);
        assert!(result.is_ok());
        assert_eq!(result.unwrap().to_string(), "42");
    }

    #[test]
    fn test_decimal_to_steel_val() {
        let decimal = Decimal::from_str("123.456").unwrap();
        let result = TypeConverter::decimal_to_steel_val(decimal);
        
        if let SteelVal::StringV(s) = result {
            assert_eq!(s.to_string(), "123.456");
        } else {
            panic!("Expected StringV");
        }
    }

    #[test]
    fn test_validate_decimal_string() {
        assert!(TypeConverter::validate_decimal_string("123.456").is_ok());
        assert!(TypeConverter::validate_decimal_string("invalid").is_err());
    }

    #[test]
    fn test_script_analyzer() {
        let script = r#"(decimal-add "1.5" "2.3")"#;
        
        assert!(ScriptAnalyzer::contains_decimal_functions(script));
        assert_eq!(ScriptAnalyzer::count_function_calls(script, "decimal-add"), 1);
        
        let literals = ScriptAnalyzer::extract_string_literals(script);
        assert_eq!(literals, vec!["1.5", "2.3"]);
    }

    #[test]
    fn test_decimal_precision() {
        let result = DecimalPrecision::set_precision("123.456789", 2);
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), "123.46");

        let places = DecimalPrecision::get_decimal_places("123.456");
        assert!(places.is_ok());
        assert_eq!(places.unwrap(), 3);
    }

    #[test]
    fn test_type_conversions() {
        assert_eq!(TypeConverter::i64_to_decimal_string(42), "42");
        assert_eq!(TypeConverter::u64_to_decimal_string(42), "42");
        
        let f64_result = TypeConverter::f64_to_decimal_string(123.456);
        assert!(f64_result.is_ok());
    }
}
