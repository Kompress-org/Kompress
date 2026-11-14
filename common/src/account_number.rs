//! The account number as a client sends it to the server: ASCII digits only.
use crate::field_type::{AccountingField, FieldType};

/// Drops the `/` separators account numbers are written with (`311/40/2` is
/// `311402`) and rejects anything that is not digits.
pub fn normalize_account_number(value: &str) -> Result<String, String> {
    let number = value.replace('/', "");
    if number.is_empty() || !number.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("Account number must contain ASCII digits only (0–9)".into());
    }
    Ok(number)
}

/// Whether a column's text is an account number: the account types, and the
/// link to the ledger accounts that accounting generates.
pub fn is_account_number_column(field_type: &FieldType, generated_from: &str) -> bool {
    is_account_number_type(field_type)
        || (matches!(field_type, FieldType::Link(target) if target == "ledger_accounts")
            && generated_from == "accounting")
}

/// The types whose value is an account number wherever the column comes from.
pub fn is_account_number_type(field_type: &FieldType) -> bool {
    matches!(
        field_type,
        FieldType::Accounting(
            AccountingField::Account
                | AccountingField::RevaluationAdjustment
                | AccountingField::RevaluationGain
                | AccountingField::RevaluationLoss
        )
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slashes_are_dropped_and_only_digits_pass() {
        for input in ["311402", "311/402", "311/40/2"] {
            assert_eq!(normalize_account_number(input).unwrap(), "311402");
        }
        assert_eq!(normalize_account_number("013/1").unwrap(), "0131");
        for input in ["", "/", "311a", "311 402", "311-402", "３１１"] {
            assert!(normalize_account_number(input).is_err(), "accepted {input:?}");
        }
    }

    #[test]
    fn account_columns_are_the_account_types_and_the_accounting_ledger_link() {
        let account = FieldType::parse("account").unwrap();
        let ledger_link = FieldType::parse("link(ledger_accounts)").unwrap();
        let other_link = FieldType::parse("link(customers)").unwrap();

        assert!(is_account_number_column(&account, ""));
        assert!(is_account_number_column(&ledger_link, "accounting"));
        assert!(!is_account_number_column(&ledger_link, ""));
        assert!(!is_account_number_column(&other_link, "accounting"));
        assert!(!is_account_number_column(&FieldType::Text, "accounting"));
        assert!(!is_account_number_type(&ledger_link));
    }
}
