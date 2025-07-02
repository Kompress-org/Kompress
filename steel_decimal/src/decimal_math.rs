// src/decimal_math.rs

use rust_decimal::prelude::*;
use rust_decimal::MathematicalOps;
use std::str::FromStr;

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
