#[cfg(test)]
use rust_decimal::Decimal;
use std::fmt::Debug;
use steel::rvals::{Custom, FromSteelVal, SteelVal};
use steel::steel_vm::engine::Engine;
use steel::steel_vm::register_fn::RegisterFn;

use steel_decimal::ScriptDecimal;
pub use crate::iso_money::{
    IsoMoney, money_from_decimal, money_from_strings, parse_decimal_exact,
    require_iso_currency_code,
};
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SteelValue<T>(T);

impl<T: Clone + Debug + Send + Sync + 'static> Custom for SteelValue<T> {}

impl<T> SteelValue<T> {
    pub fn new(value: T) -> Self {
        Self(value)
    }

    pub fn into_inner(self) -> T {
        self.0
    }

    pub fn inner(&self) -> &T {
        &self.0
    }
}

pub type ScriptMoney = SteelValue<IsoMoney>;

pub fn register(engine: &mut Engine) {
    engine.register_type::<ScriptMoney>("money?");
    engine.register_fn("einvoice-counting-factor", |code: String| InvoiceKind::from_code(&code).factor());
    engine.register_fn("money-new", money_new);
    engine.register_fn("money-add", money_add);
    engine.register_fn("money-sub", money_sub);
    engine.register_fn("money-mul", money_mul);
    engine.register_fn("money-div", money_div);
    engine.register_fn("money-abs", money_abs);
    engine.register_fn("money-amount", money_amount);
    engine.register_fn("money-eq", money_eq);
    engine.register_fn("money-gt", money_gt);
    engine.register_fn("money-gte", money_gte);
    engine.register_fn("money-lt", money_lt);
    engine.register_fn("money-lte", money_lte);
}

/// The economic effect of a Peppol document, shared by issued and received rows.
enum InvoiceKind {
    Invoice,
    CreditNote,
    NonTax,
    Correction,
}

impl InvoiceKind {
    fn from_code(code: &str) -> Self {
        match code {
            "81" | "83" | "261" | "381" | "396" | "532" => Self::CreditNote,
            "71" | "386" => Self::NonTax,
            "384" => Self::Correction,
            _ => Self::Invoice,
        }
    }

    fn factor(self) -> isize {
        match self {
            Self::CreditNote => -1,
            Self::NonTax | Self::Correction => 0,
            Self::Invoice => 1,
        }
    }
}

/// A number a script passed: a decimal, or a whole number such as `10`,
/// which whole-number arithmetic gives as a Steel integer. Decimal text is
/// not a number: a script writes `(decimal "2.5")`.
pub fn script_number(value: &SteelVal) -> Result<rust_decimal::Decimal, String> {
    match value {
        SteelVal::IntV(whole) => Ok(rust_decimal::Decimal::from(*whole as i64)),
        _ => ScriptDecimal::from_steelval(value)
            .map(ScriptDecimal::get)
            .map_err(|_| format!("Expected a decimal or a whole number, got {value}")),
    }
}

pub fn money_new(currency: String, amount: SteelVal) -> Result<ScriptMoney, String> {
    money_from_decimal(script_number(&amount)?, &currency)
        .map(SteelValue::new)
}

pub fn money_add(left: ScriptMoney, right: ScriptMoney) -> Result<ScriptMoney, String> {
    left.into_inner()
        .add(right.into_inner())
        .map_err(|error| error.to_string())
        .map(SteelValue::new)
}

pub fn money_sub(left: ScriptMoney, right: ScriptMoney) -> Result<ScriptMoney, String> {
    left.into_inner()
        .sub(right.into_inner())
        .map_err(|error| error.to_string())
        .map(SteelValue::new)
}

pub fn money_mul(money: ScriptMoney, scalar: SteelVal) -> Result<ScriptMoney, String> {
    let scalar = script_number(&scalar)?;
    money
        .into_inner()
        .mul(scalar)
        .map_err(|error| error.to_string())
        .map(SteelValue::new)
}

pub fn money_div(money: ScriptMoney, scalar: SteelVal) -> Result<ScriptMoney, String> {
    let scalar = script_number(&scalar)?;
    money
        .into_inner()
        .div(scalar)
        .map_err(|error| error.to_string())
        .map(SteelValue::new)
}

pub fn money_abs(money: ScriptMoney) -> ScriptMoney {
    SteelValue::new(money.inner().abs())
}

pub fn money_amount(money: ScriptMoney, expected_currency: String) -> Result<ScriptDecimal, String> {
    let expected = require_iso_currency_code(&expected_currency)?;
    if money.inner().currency() != expected {
        return Err(format!(
            "Currency mismatch: expected {}, got {}",
            expected.iso_alpha_code,
            money.inner().currency().iso_alpha_code
        ));
    }
    Ok(ScriptDecimal::new(*money.inner().amount()))
}

pub fn money_eq(left: ScriptMoney, right: ScriptMoney) -> Result<bool, String> {
    left.inner()
        .compare(right.inner())
        .map(|ordering| ordering.is_eq())
        .map_err(|error| error.to_string())
}

pub fn money_gt(left: ScriptMoney, right: ScriptMoney) -> Result<bool, String> {
    left.inner()
        .compare(right.inner())
        .map(|ordering| ordering.is_gt())
        .map_err(|error| error.to_string())
}

pub fn money_gte(left: ScriptMoney, right: ScriptMoney) -> Result<bool, String> {
    left.inner()
        .compare(right.inner())
        .map(|ordering| ordering.is_ge())
        .map_err(|error| error.to_string())
}

pub fn money_lt(left: ScriptMoney, right: ScriptMoney) -> Result<bool, String> {
    left.inner()
        .compare(right.inner())
        .map(|ordering| ordering.is_lt())
        .map_err(|error| error.to_string())
}

pub fn money_lte(left: ScriptMoney, right: ScriptMoney) -> Result<bool, String> {
    left.inner()
        .compare(right.inner())
        .map(|ordering| ordering.is_le())
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    fn script_money(amount: Decimal, currency: &str) -> ScriptMoney {
        SteelValue::new(money_from_decimal(amount, currency).unwrap())
    }

    fn number(value: Decimal) -> SteelVal {
        steel::rvals::IntoSteelVal::into_steelval(ScriptDecimal::new(value)).unwrap()
    }

    #[test]
    fn money_operations_preserve_currency() {
        let result = money_mul(
            money_add(
                script_money(dec!(10), "EUR"),
                script_money(dec!(2.5), "EUR"),
            )
            .unwrap(),
            SteelVal::IntV(2),
        )
        .unwrap();

        assert_eq!(*result.inner().amount(), dec!(25));
        assert_eq!(result.inner().currency().iso_alpha_code, "EUR");
    }

    #[test]
    fn money_operations_reject_currency_mismatch() {
        let error =
            money_add(script_money(dec!(10), "EUR"), script_money(dec!(10), "USD")).unwrap_err();

        assert!(error.contains("Currency mismatch"));
    }

    #[test]
    fn money_rejects_non_canonical_currency_input() {
        for currency in ["eur", " EUR", "EUR ", "AAA"] {
            assert!(money_from_decimal(dec!(10), currency).is_err());
        }
    }

    #[test]
    fn money_arithmetic_reports_invalid_results_without_panicking() {
        let large = money_add(
            script_money(Decimal::MAX, "EUR"),
            script_money(Decimal::ONE, "EUR"),
        );
        assert!(large.is_err());
        let large = money_mul(script_money(Decimal::MAX, "EUR"), number(dec!(2)));
        assert!(large.is_err());
        let large = money_div(script_money(Decimal::MAX, "EUR"), number(dec!(0.1)));
        assert!(large.is_err());
        assert!(money_div(script_money(dec!(10), "EUR"), SteelVal::IntV(0)).is_err());
    }

    #[test]
    fn money_absolute_value_handles_decimal_extremes() {
        for amount in [Decimal::MIN, Decimal::MAX, Decimal::ZERO] {
            let result = std::panic::catch_unwind(|| money_abs(script_money(amount, "EUR")))
                .expect("money absolute value must not panic");
            assert_eq!(result.inner().currency(), rusty_money::iso::EUR);
            assert!(!result.inner().is_negative());
        }
    }
}
