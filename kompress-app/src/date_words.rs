//! Words a date field reads as a date, from config.toml's `[date_words]`:
//!
//! ```toml
//! [date_words]
//! today = ["today", "dnes"]
//! ```
//!
//! Like the `[commands]` aliases, the words are the user's to remap.
//!
//! Today is only filled in when the user's timezone is known: a guessed zone
//! can be a day off around midnight, so without one the word stays and the
//! field shows [`TODAY_WORD_HINT`] instead.

use jiff::{Timestamp, civil::Date, tz::TimeZone};
use serde::{Deserialize, Serialize};

/// Shown on a date field that still holds a today word.
pub const TODAY_WORD_HINT: &str = "Can't fill in today's date: your timezone is missing or not recognised. Sign in again; if it stays, ask an admin to fix your timezone.";

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct DateWords {
    #[serde(default)]
    pub today: Vec<String>,
}

impl DateWords {
    /// The `[date_words]` section of a whole config.toml; no words without one.
    pub fn from_config(source: &str) -> Result<Self, toml::de::Error> {
        #[derive(Deserialize)]
        struct Config {
            #[serde(default)]
            date_words: DateWords,
        }
        Ok(toml::from_str::<Config>(source)?.date_words)
    }

    /// Whether `raw` is one of the today words, ignoring case and surrounding spaces.
    pub fn is_today(&self, raw: &str) -> bool {
        let typed = raw.trim().to_lowercase();
        !typed.is_empty()
            && self
                .today
                .iter()
                .any(|word| word.trim().to_lowercase() == typed)
    }

    /// Today's date in `timezone` when `raw` is a today word, `None` otherwise.
    /// A missing or unknown timezone is an error carrying [`TODAY_WORD_HINT`].
    pub fn today(
        &self,
        raw: &str,
        timezone: Option<&str>,
        now: Timestamp,
    ) -> Option<Result<Date, &'static str>> {
        if !self.is_today(raw) {
            return None;
        }
        let zone = timezone
            .map(str::trim)
            .filter(|timezone| !timezone.is_empty())
            .and_then(|timezone| TimeZone::get(timezone).ok());
        Some(
            zone.map(|zone| now.to_zoned_datetime(zone).date())
                .ok_or(TODAY_WORD_HINT),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words() -> DateWords {
        DateWords::from_config("[date_words]\ntoday = [\"today\", \"dnes\"]").unwrap()
    }

    // 2026-11-15 23:30 UTC is already 2026-11-16 in Bratislava.
    fn late_evening_utc() -> Timestamp {
        "2026-11-15T23:30:00Z".parse().unwrap()
    }

    #[test]
    fn configured_words_in_any_case_give_today_in_the_users_timezone() {
        for word in ["dnes", "today", "DNES", " Today "] {
            assert_eq!(
                words().today(word, Some("Europe/Bratislava"), late_evening_utc()),
                Some(Ok("2026-11-16".parse().unwrap()))
            );
        }
        assert_eq!(
            words().today("dnes", Some("UTC"), late_evening_utc()),
            Some(Ok("2026-11-15".parse().unwrap()))
        );
    }

    #[test]
    fn a_missing_or_unknown_timezone_gives_the_hint_instead_of_a_guess() {
        for timezone in [None, Some(""), Some("Mars/Olympus")] {
            assert_eq!(
                words().today("dnes", timezone, late_evening_utc()),
                Some(Err(TODAY_WORD_HINT))
            );
        }
    }

    #[test]
    fn other_input_is_not_a_today_word() {
        for raw in ["", "dne", "todays", "16.11.2026", "zajtra"] {
            assert_eq!(words().today(raw, Some("UTC"), late_evening_utc()), None);
        }
    }

    #[test]
    fn the_words_are_remappable_and_absent_without_the_section() {
        let remapped = DateWords::from_config("[date_words]\ntoday = [\"heute\"]").unwrap();
        assert!(remapped.is_today("heute"));
        assert!(!remapped.is_today("dnes"));

        let none = DateWords::from_config("[commands]\nsave = [\"w\"]").unwrap();
        assert!(!none.is_today("today"));
    }
}
