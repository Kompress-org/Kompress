//! What an `fx_rules` row must hold before it is saved, shared by every client
//! so they all refuse the same rows with the same message.

/// The table holding one currency revaluation decision per account.
pub const TABLE: &str = "fx_rules";

const DESTINATIONS: [&str; 3] = ["adjustment_account", "gain_account", "loss_account"];

/// Why an `fx_rules` row cannot be saved yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FxRuleIssue {
    SelectAccount,
    ModeRequired,
    ReasonRequired,
    DestinationsRequired,
    DestinationsDistinct,
    PolicyRequired,
    PeriodInvalid,
    ClearAutomatic,
}

impl FxRuleIssue {
    /// The translation key both clients show for this issue.
    pub const fn message_key(self) -> &'static str {
        match self {
            Self::SelectAccount => "forms-fx-select-account",
            Self::ModeRequired => "forms-fx-mode-required",
            Self::ReasonRequired => "forms-fx-reason-required",
            Self::DestinationsRequired => "forms-fx-destinations-required",
            Self::DestinationsDistinct => "forms-fx-destinations-distinct",
            Self::PolicyRequired => "forms-fx-policy-required",
            Self::PeriodInvalid => "forms-fx-period-invalid",
            Self::ClearAutomatic => "forms-fx-clear-automatic",
        }
    }
}

/// Checks an `fx_rules` row, reading each column's value through `value`
/// (an empty string when the column is missing).
pub fn validate<'a>(value: impl Fn(&str) -> &'a str) -> Result<(), FxRuleIssue> {
    let link = |key| value(key).parse::<i64>().ok().filter(|id| *id > 0);
    if link("account").is_none() {
        return Err(FxRuleIssue::SelectAccount);
    }
    let mode = value("mode");
    match mode {
        "manual" | "automatic" => {}
        "not_applicable" if !value("reason").trim().is_empty() => {}
        "not_applicable" => return Err(FxRuleIssue::ReasonRequired),
        _ => return Err(FxRuleIssue::ModeRequired),
    }
    if mode == "automatic" {
        let [Some(adjustment), Some(gain), Some(loss)] = DESTINATIONS.map(link) else {
            return Err(FxRuleIssue::DestinationsRequired);
        };
        if adjustment == gain || adjustment == loss || gain == loss {
            return Err(FxRuleIssue::DestinationsDistinct);
        }
        if !matches!(value("policy"), "official" | "saved_custom") {
            return Err(FxRuleIssue::PolicyRequired);
        }
        if !matches!(value("period"), "" | "year" | "period") {
            return Err(FxRuleIssue::PeriodInvalid);
        }
    } else if DESTINATIONS
        .into_iter()
        .chain(["policy", "rate_source", "period"])
        .any(|key| !value(key).is_empty())
    {
        return Err(FxRuleIssue::ClearAutomatic);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{FxRuleIssue, validate};
    use std::collections::HashMap;

    fn check(row: &HashMap<&str, &str>) -> Result<(), FxRuleIssue> {
        validate(|key| row.get(key).copied().unwrap_or_default())
    }

    #[test]
    fn manual_exemption_and_automatic_rules_require_explicit_valid_configuration() {
        let mut row = HashMap::from([("account", "1")]);
        assert_eq!(check(&row), Err(FxRuleIssue::ModeRequired));
        row.insert("mode", "manual");
        assert_eq!(check(&row), Ok(()));
        row.insert("mode", "not_applicable");
        row.insert("reason", "  ");
        assert_eq!(check(&row), Err(FxRuleIssue::ReasonRequired));
        row.insert("reason", "Accountant's classification");
        assert_eq!(check(&row), Ok(()));
        row.insert("mode", "automatic");
        assert_eq!(check(&row), Err(FxRuleIssue::DestinationsRequired));
        row.extend([("adjustment_account", "2"), ("gain_account", "3"), ("loss_account", "4")]);
        assert_eq!(check(&row), Err(FxRuleIssue::PolicyRequired));
        row.insert("policy", "official");
        assert_eq!(check(&row), Ok(()));
        row.insert("loss_account", "03");
        assert_eq!(check(&row), Err(FxRuleIssue::DestinationsDistinct));
        row.insert("loss_account", "4");
        row.insert("period", "monthly");
        assert_eq!(check(&row), Err(FxRuleIssue::PeriodInvalid));
        row.insert("period", "period");
        assert_eq!(check(&row), Ok(()));
        row.insert("mode", "manual");
        assert_eq!(check(&row), Err(FxRuleIssue::ClearAutomatic));
        for key in ["adjustment_account", "gain_account", "loss_account", "policy", "period"] {
            row.insert(key, "");
        }
        assert_eq!(check(&row), Ok(()));
    }

    #[test]
    fn a_missing_or_invalid_account_comes_first() {
        assert_eq!(check(&HashMap::new()), Err(FxRuleIssue::SelectAccount));
        assert_eq!(
            check(&HashMap::from([("account", "0"), ("mode", "manual")])),
            Err(FxRuleIssue::SelectAccount)
        );
    }
}
