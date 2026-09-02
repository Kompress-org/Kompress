// common/src/money.rs
//!
//! The one canonical currency spelling shared by the client and the server.
//!
//! A currency code is stored, sent and compared as its canonical uppercase
//! ISO-4217 alphabetic code. Both ends resolve it with
//! [`require_iso_currency_code`], so the client rejects exactly what the server
//! would reject, and each side renders the shared error as its own error type.

pub use rusty_money::iso;

/// Resolves a canonical uppercase ISO-4217 alphabetic code to its currency.
///
/// Rejects anything not already canonical: lowercase (`eur`), surrounding
/// whitespace, and any length but three. Normalising here instead would let a
/// value be written in one spelling and compared in another.
pub fn require_iso_currency_code(currency_code: &str) -> Result<&'static iso::Currency, String> {
    iso::find(currency_code).ok_or_else(|| format!("Unknown ISO-4217 currency: {currency_code}"))
}

/// Returns every currency accepted by [`require_iso_currency_code`], ordered by
/// its canonical alphabetic code.
pub fn iso_currency_codes() -> Vec<&'static str> {
    let mut currencies = Vec::new();
    for first in b'A'..=b'Z' {
        for second in b'A'..=b'Z' {
            for third in b'A'..=b'Z' {
                let bytes = [first, second, third];
                let code = std::str::from_utf8(&bytes).expect("uppercase ASCII currency code");
                if let Some(currency) = iso::find(code) {
                    currencies.push(currency.iso_alpha_code);
                }
            }
        }
    }
    currencies
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_codes_resolve_to_their_currency() {
        assert_eq!(require_iso_currency_code("EUR").unwrap(), iso::EUR);
        assert_eq!(
            require_iso_currency_code("USD").unwrap().iso_alpha_code,
            "USD"
        );
    }

    #[test]
    fn non_canonical_or_unknown_codes_are_rejected() {
        for currency_code in [
            "",
            "E",
            "EU",
            "EURO",
            "eur",
            "Eur",
            " EUR",
            "EUR ",
            "E R",
            "E\u{20AC}R",
            "AAA",
            "123",
        ] {
            assert!(
                require_iso_currency_code(currency_code).is_err(),
                "unexpectedly accepted {currency_code:?}"
            );
        }
    }
}
