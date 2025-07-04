// src/functions.rs
use rust_decimal::prelude::*;
use rust_decimal::MathematicalOps;
use std::str::FromStr;

// Basic arithmetic operations
pub fn decimal_add(a: String, b: String) -> Result<String, String> {
    let a_dec = Decimal::from_str(&a).map_err(|e| format!("Invalid decimal '{}': {}", a, e))?;
    let b_dec = Decimal::from_str(&b).map_err(|e| format!("Invalid decimal '{}': {}", b, e))?;
    Ok((a_dec + b_dec).to_string())
}

pub fn decimal_sub(a: String, b: String) -> Result<String, String> {
    let a_dec = Decimal::from_str(&a).map_err(|e| format!("Invalid decimal '{}': {}", a, e))?;
    let b_dec = Decimal::from_str(&b).map_err(|e| format!("Invalid decimal '{}': {}", b, e))?;
    Ok((a_dec - b_dec).to_string())
}

pub fn decimal_mul(a: String, b: String) -> Result<String, String> {
    let a_dec = Decimal::from_str(&a).map_err(|e| format!("Invalid decimal '{}': {}", a, e))?;
    let b_dec = Decimal::from_str(&b).map_err(|e| format!("Invalid decimal '{}': {}", b, e))?;
    Ok((a_dec * b_dec).to_string())
}

pub fn decimal_div(a: String, b: String) -> Result<String, String> {
    let a_dec = Decimal::from_str(&a).map_err(|e| format!("Invalid decimal '{}': {}", a, e))?;
    let b_dec = Decimal::from_str(&b).map_err(|e| format!("Invalid decimal '{}': {}", b, e))?;

    if b_dec.is_zero() {
        return Err("Division by zero".to_string());
    }

    Ok((a_dec / b_dec).to_string())
}

// Advanced mathematical functions
pub fn decimal_pow(base: String, exp: String) -> Result<String, String> {
    let base_dec = Decimal::from_str(&base).map_err(|e| format!("Invalid decimal '{}': {}", base, e))?;
    let exp_dec = Decimal::from_str(&exp).map_err(|e| format!("Invalid decimal '{}': {}", exp, e))?;

    base_dec.checked_powd(exp_dec)
        .map(|result| result.to_string())
        .ok_or_else(|| "Power operation failed or overflowed".to_string())
}

pub fn decimal_sqrt(a: String) -> Result<String, String> {
    let a_dec = Decimal::from_str(&a).map_err(|e| format!("Invalid decimal '{}': {}", a, e))?;

    a_dec.sqrt()
        .map(|result| result.to_string())
        .ok_or_else(|| "Square root failed (negative number?)".to_string())
}

pub fn decimal_ln(a: String) -> Result<String, String> {
    let a_dec = Decimal::from_str(&a).map_err(|e| format!("Invalid decimal '{}': {}", a, e))?;

    a_dec.checked_ln()
        .map(|result| result.to_string())
        .ok_or_else(|| "Natural log failed (non-positive number?)".to_string())
}

pub fn decimal_log10(a: String) -> Result<String, String> {
    let a_dec = Decimal::from_str(&a).map_err(|e| format!("Invalid decimal '{}': {}", a, e))?;

    a_dec.checked_log10()
        .map(|result| result.to_string())
        .ok_or_else(|| "Log10 failed (non-positive number?)".to_string())
}

pub fn decimal_exp(a: String) -> Result<String, String> {
    let a_dec = Decimal::from_str(&a).map_err(|e| format!("Invalid decimal '{}': {}", a, e))?;

    a_dec.checked_exp()
        .map(|result| result.to_string())
        .ok_or_else(|| "Exponential failed or overflowed".to_string())
}

// Trigonometric functions
pub fn decimal_sin(a: String) -> Result<String, String> {
    let a_dec = Decimal::from_str(&a).map_err(|e| format!("Invalid decimal '{}': {}", a, e))?;

    a_dec.checked_sin()
        .map(|result| result.to_string())
        .ok_or_else(|| "Sine calculation failed or overflowed".to_string())
}

pub fn decimal_cos(a: String) -> Result<String, String> {
    let a_dec = Decimal::from_str(&a).map_err(|e| format!("Invalid decimal '{}': {}", a, e))?;

    a_dec.checked_cos()
        .map(|result| result.to_string())
        .ok_or_else(|| "Cosine calculation failed or overflowed".to_string())
}

pub fn decimal_tan(a: String) -> Result<String, String> {
    let a_dec = Decimal::from_str(&a).map_err(|e| format!("Invalid decimal '{}': {}", a, e))?;

    a_dec.checked_tan()
        .map(|result| result.to_string())
        .ok_or_else(|| "Tangent calculation failed or overflowed".to_string())
}

// Comparison functions
pub fn decimal_gt(a: String, b: String) -> Result<bool, String> {
    let a_dec = Decimal::from_str(&a).map_err(|e| format!("Invalid decimal '{}': {}", a, e))?;
    let b_dec = Decimal::from_str(&b).map_err(|e| format!("Invalid decimal '{}': {}", b, e))?;
    Ok(a_dec > b_dec)
}

pub fn decimal_gte(a: String, b: String) -> Result<bool, String> {
    let a_dec = Decimal::from_str(&a).map_err(|e| format!("Invalid decimal '{}': {}", a, e))?;
    let b_dec = Decimal::from_str(&b).map_err(|e| format!("Invalid decimal '{}': {}", b, e))?;
    Ok(a_dec >= b_dec)
}

pub fn decimal_lt(a: String, b: String) -> Result<bool, String> {
    let a_dec = Decimal::from_str(&a).map_err(|e| format!("Invalid decimal '{}': {}", a, e))?;
    let b_dec = Decimal::from_str(&b).map_err(|e| format!("Invalid decimal '{}': {}", b, e))?;
    Ok(a_dec < b_dec)
}

pub fn decimal_lte(a: String, b: String) -> Result<bool, String> {
    let a_dec = Decimal::from_str(&a).map_err(|e| format!("Invalid decimal '{}': {}", a, e))?;
    let b_dec = Decimal::from_str(&b).map_err(|e| format!("Invalid decimal '{}': {}", b, e))?;
    Ok(a_dec <= b_dec)
}

pub fn decimal_eq(a: String, b: String) -> Result<bool, String> {
    let a_dec = Decimal::from_str(&a).map_err(|e| format!("Invalid decimal '{}': {}", a, e))?;
    let b_dec = Decimal::from_str(&b).map_err(|e| format!("Invalid decimal '{}': {}", b, e))?;
    Ok(a_dec == b_dec)
}

// Utility functions
pub fn decimal_abs(a: String) -> Result<String, String> {
    let a_dec = Decimal::from_str(&a).map_err(|e| format!("Invalid decimal '{}': {}", a, e))?;
    Ok(a_dec.abs().to_string())
}

pub fn decimal_round(a: String, places: i32) -> Result<String, String> {
    let a_dec = Decimal::from_str(&a).map_err(|e| format!("Invalid decimal '{}': {}", a, e))?;
    Ok(a_dec.round_dp(places as u32).to_string())
}

pub fn decimal_min(a: String, b: String) -> Result<String, String> {
    let a_dec = Decimal::from_str(&a).map_err(|e| format!("Invalid decimal '{}': {}", a, e))?;
    let b_dec = Decimal::from_str(&b).map_err(|e| format!("Invalid decimal '{}': {}", b, e))?;
    Ok(a_dec.min(b_dec).to_string())
}

pub fn decimal_max(a: String, b: String) -> Result<String, String> {
    let a_dec = Decimal::from_str(&a).map_err(|e| format!("Invalid decimal '{}': {}", a, e))?;
    let b_dec = Decimal::from_str(&b).map_err(|e| format!("Invalid decimal '{}': {}", b, e))?;
    Ok(a_dec.max(b_dec).to_string())
}

// Constants
pub fn decimal_zero() -> String {
    "0".to_string()
}

pub fn decimal_one() -> String {
    "1".to_string()
}

pub fn decimal_pi() -> String {
    "3.1415926535897932384626433833".to_string()
}

pub fn decimal_e() -> String {
    "2.7182818284590452353602874714".to_string()
}

// Financial functions
pub fn decimal_percentage(amount: String, percentage: String) -> Result<String, String> {
    let amount_dec = Decimal::from_str(&amount)
        .map_err(|e| format!("Invalid amount: {}", e))?;
    let percentage_dec = Decimal::from_str(&percentage)
        .map_err(|e| format!("Invalid percentage: {}", e))?;
    let hundred = Decimal::from(100);

    Ok((amount_dec * percentage_dec / hundred).to_string())
}

pub fn decimal_compound(principal: String, rate: String, time: String) -> Result<String, String> {
    let principal_dec = Decimal::from_str(&principal)
        .map_err(|e| format!("Invalid principal: {}", e))?;
    let rate_dec = Decimal::from_str(&rate)
        .map_err(|e| format!("Invalid rate: {}", e))?;
    let time_dec = Decimal::from_str(&time)
        .map_err(|e| format!("Invalid time: {}", e))?;

    let one = Decimal::ONE;
    let compound_factor = (one + rate_dec).checked_powd(time_dec)
        .ok_or("Compound calculation overflow")?;

    Ok((principal_dec * compound_factor).to_string())
}

// Type conversion helper
pub fn to_decimal(s: String) -> Result<String, String> {
    Decimal::from_str(&s)
        .map(|d| d.to_string())
        .map_err(|e| format!("Invalid decimal: {}", e))
}
