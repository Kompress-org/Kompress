use crate::proto::komp_ac::table_definition::MoneyRounding;
use rust_decimal::Decimal;
use rusty_money::{Money, Round, iso};

/// The canonical decimal parser and currency validator live in `common` so the
/// client rejects exactly what this server rejects.
pub use crate::decimal::parse_decimal_exact;
pub use crate::money::require_iso_currency_code;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IsoMoney(Money<'static, iso::Currency>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IsoExchangeRate {
    from: &'static iso::Currency,
    to: &'static iso::Currency,
    rate: Decimal,
}
impl IsoExchangeRate {
    pub fn new(
        from: &'static iso::Currency,
        to: &'static iso::Currency,
        rate: Decimal,
    ) -> Result<Self, String> {
        if from == to || rate <= Decimal::ZERO {
            return Err("Invalid exchange currencies or rate".into());
        }
        Ok(Self { from, to, rate })
    }
}

#[derive(Default)]
pub struct IsoExchange(std::collections::BTreeMap<(&'static str, &'static str), IsoExchangeRate>);
impl IsoExchange {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn set_rate(&mut self, rate: &IsoExchangeRate) {
        self.0
            .insert((rate.from.iso_alpha_code, rate.to.iso_alpha_code), *rate);
    }
    pub fn get_rate(&self, from: &iso::Currency, to: &iso::Currency) -> Option<IsoExchangeRate> {
        self.0
            .get(&(from.iso_alpha_code, to.iso_alpha_code))
            .copied()
    }
}

impl IsoMoney {
    pub fn from_decimal(amount: Decimal, currency: &'static iso::Currency) -> Self {
        Self(Money::from_decimal(amount, currency))
    }

    pub fn amount(&self) -> &Decimal {
        self.0.amount()
    }
    pub fn currency(&self) -> &'static iso::Currency {
        self.0.currency()
    }
    pub fn is_zero(&self) -> bool {
        self.0.is_zero()
    }
    pub fn is_positive(&self) -> bool {
        self.0.is_positive()
    }
    pub fn is_negative(&self) -> bool {
        self.0.is_negative()
    }
    pub fn abs(&self) -> Self {
        Self(self.0.abs())
    }
    pub fn negated(&self) -> Self {
        Self(-self.0)
    }
    pub fn round(&self, digits: u32, strategy: Round) -> Self {
        Self(self.0.round(digits, strategy))
    }
    pub fn add(&self, other: Self) -> Result<Self, String> {
        MoneyCalculation::from(*self)
            .add(other.into())?
            .finish(MoneyRounding::None)
    }
    pub fn sub(&self, other: Self) -> Result<Self, String> {
        MoneyCalculation::from(*self)
            .sub(other.into())?
            .finish(MoneyRounding::None)
    }
    pub fn mul(&self, scalar: Decimal) -> Result<Self, String> {
        MoneyCalculation::from(*self)
            .mul(scalar)?
            .finish(MoneyRounding::None)
    }
    pub fn div(&self, scalar: Decimal) -> Result<Self, String> {
        MoneyCalculation::from(*self)
            .div(scalar)?
            .finish(MoneyRounding::None)
    }
    pub fn compare(&self, other: &Self) -> Result<std::cmp::Ordering, String> {
        self.0.compare(&other.0).map_err(|error| error.to_string())
    }

    pub fn split(&self, count: u32) -> Result<Vec<Self>, String> {
        if count == 0 || count > 1_000_000 {
            return Err("Invalid money split count".into());
        }
        self.allocate(vec![1; count as usize])
    }

    pub fn allocate(&self, shares: Vec<u32>) -> Result<Vec<Self>, String> {
        if shares.is_empty() || shares.len() > 1_000_000 {
            return Err("Invalid money allocation count".into());
        }
        self.allocate_decimal(&shares.into_iter().map(Decimal::from).collect::<Vec<_>>())
    }

    pub fn allocate_decimal(&self, shares: &[Decimal]) -> Result<Vec<Self>, String> {
        if shares.is_empty() || shares.len() > 1_000_000 {
            return Err("Invalid money allocation count".into());
        }
        self.allocate_ratios(
            &shares
                .iter()
                .map(|value| super::money_calculation::MoneyRatio::from_decimal(*value))
                .collect::<Vec<_>>(),
        )
    }

    pub fn allocate_ratios(
        &self,
        shares: &[super::money_calculation::MoneyRatio],
    ) -> Result<Vec<Self>, String> {
        super::money_calculation::allocate(*self, shares)
    }

    pub fn convert_with_rate(&self, rate: &IsoExchangeRate) -> Result<Self, String> {
        MoneyCalculation::convert(*self, rate.from, rate.to, rate.rate, Decimal::ONE)?
            .finish(MoneyRounding::None)
    }

    pub fn exchange_to(
        &self,
        target: &'static iso::Currency,
        exchange: &IsoExchange,
    ) -> Result<Self, String> {
        if self.currency() == target {
            return Ok(*self);
        }
        let rate = exchange
            .get_rate(self.currency(), target)
            .ok_or("Missing direct exchange rate")?;
        self.convert_with_rate(&rate)
    }

    pub fn eq(&self, other: &Self) -> Result<bool, String> {
        self.0.eq(&other.0).map_err(|e| e.to_string())
    }
    pub fn gt(&self, other: &Self) -> Result<bool, String> {
        self.0.gt(&other.0).map_err(|e| e.to_string())
    }
    pub fn gte(&self, other: &Self) -> Result<bool, String> {
        self.0.gte(&other.0).map_err(|e| e.to_string())
    }
    pub fn lt(&self, other: &Self) -> Result<bool, String> {
        self.0.lt(&other.0).map_err(|e| e.to_string())
    }
    pub fn lte(&self, other: &Self) -> Result<bool, String> {
        self.0.lte(&other.0).map_err(|e| e.to_string())
    }
}

pub fn money_from_decimal(amount: Decimal, currency_code: &str) -> Result<IsoMoney, String> {
    Ok(IsoMoney::from_decimal(
        amount,
        require_iso_currency_code(currency_code)?,
    ))
}

pub fn money_from_strings(currency_code: String, amount: String) -> Result<IsoMoney, String> {
    money_from_decimal(parse_decimal_exact(&amount)?, &currency_code)
}

pub fn add_money(left: IsoMoney, right: IsoMoney) -> Result<IsoMoney, String> {
    left.add(right)
}

pub fn subtract_money(left: IsoMoney, right: IsoMoney) -> Result<IsoMoney, String> {
    left.sub(right)
}

pub fn divide_money(money: IsoMoney, scalar: Decimal) -> Result<IsoMoney, String> {
    money.div(scalar)
}

pub use super::money_calculation::MoneyCalculation;

pub fn round_money(money: IsoMoney, rounding: MoneyRounding) -> IsoMoney {
    match rounding {
        MoneyRounding::None => money,
        MoneyRounding::HalfUp => money.round(money.currency().exponent, Round::HalfUp),
    }
}
