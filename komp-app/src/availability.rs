//! What a user can open now, and what stays hidden until a setup step or a grant.
//!
//! Frontends show only `Ready` parts. Everything else is listed in one place, so a user
//! knows the page is not complete and what unlocks the rest.
use serde::{Deserialize, Serialize};

/// Who has to act before a hidden part appears.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Actor {
    You,
    AccountingAdministrator,
    ProfileAdministrator,
    Administrator,
}

/// The setup step that unlocks a hidden part.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SetupStep {
    AccountingDates,
    YearClosingModule,
    EnableModule,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Availability {
    Ready,
    NeedsSetup { step: SetupStep, by: Actor },
    NoAccess { ask: Actor },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AccountingSection {
    Balances,
    Reports,
    Journal,
    Opening,
    YearClosing,
    Periods,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct SectionAvailability {
    pub section: AccountingSection,
    pub availability: Availability,
}

/// What the double-entry accounting page knows about its profile and its user.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountingFacts {
    pub has_period: bool,
    pub year_closing_enabled: bool,
    pub can_manage_accounting: bool,
    pub can_manage_profile: bool,
}

/// Every accounting section waits for the profile's accounting dates; year closing also
/// needs its module.
pub fn accounting_sections(facts: AccountingFacts) -> Vec<SectionAvailability> {
    let dates = if facts.has_period {
        Availability::Ready
    } else {
        Availability::NeedsSetup {
            step: SetupStep::AccountingDates,
            by: if facts.can_manage_accounting { Actor::You } else { Actor::AccountingAdministrator },
        }
    };
    let year_closing = match dates {
        Availability::Ready if !facts.year_closing_enabled => Availability::NeedsSetup {
            step: SetupStep::YearClosingModule,
            by: profile_actor(facts.can_manage_profile),
        },
        other => other,
    };
    [
        (AccountingSection::Balances, dates),
        (AccountingSection::Reports, dates),
        (AccountingSection::Journal, dates),
        (AccountingSection::Opening, dates),
        (AccountingSection::YearClosing, year_closing),
        (AccountingSection::Periods, dates),
    ]
    .into_iter()
    .map(|(section, availability)| SectionAvailability { section, availability })
    .collect()
}

/// What the menu knows about one of its entries.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NavFacts {
    pub permitted: bool,
    /// `None` for entries that belong to no module.
    pub module_enabled: Option<bool>,
}

/// A missing grant wins over a missing module: enabling the module would not open it.
pub fn nav_entry(facts: NavFacts, can_manage_profile: bool) -> Availability {
    if !facts.permitted {
        Availability::NoAccess { ask: Actor::Administrator }
    } else if facts.module_enabled == Some(false) {
        Availability::NeedsSetup { step: SetupStep::EnableModule, by: profile_actor(can_manage_profile) }
    } else {
        Availability::Ready
    }
}

fn profile_actor(can_manage_profile: bool) -> Actor {
    if can_manage_profile { Actor::You } else { Actor::ProfileAdministrator }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(has_period: bool, year_closing_enabled: bool) -> AccountingFacts {
        AccountingFacts { has_period, year_closing_enabled, can_manage_accounting: false, can_manage_profile: true }
    }

    #[test]
    fn without_dates_every_section_waits_for_them() {
        for entry in accounting_sections(facts(false, true)) {
            assert_eq!(
                entry.availability,
                Availability::NeedsSetup { step: SetupStep::AccountingDates, by: Actor::AccountingAdministrator }
            );
        }
    }

    #[test]
    fn with_dates_only_year_closing_can_wait_for_its_module() {
        let sections = accounting_sections(facts(true, false));
        for entry in &sections {
            let expected = if entry.section == AccountingSection::YearClosing {
                Availability::NeedsSetup { step: SetupStep::YearClosingModule, by: Actor::You }
            } else {
                Availability::Ready
            };
            assert_eq!(entry.availability, expected);
        }
        assert!(accounting_sections(facts(true, true)).iter().all(|entry| entry.availability == Availability::Ready));
    }

    #[test]
    fn missing_grant_wins_over_missing_module() {
        let entry = NavFacts { permitted: false, module_enabled: Some(false) };
        assert_eq!(nav_entry(entry, true), Availability::NoAccess { ask: Actor::Administrator });
        let entry = NavFacts { permitted: true, module_enabled: Some(false) };
        assert_eq!(
            nav_entry(entry, false),
            Availability::NeedsSetup { step: SetupStep::EnableModule, by: Actor::ProfileAdministrator }
        );
        assert_eq!(nav_entry(NavFacts { permitted: true, module_enabled: None }, false), Availability::Ready);
    }
}
