//! What the ECB page renders.
//!
//! Dates stay strings: the backend derived them from the accounting calendar,
//! and reparsing them here would only create a second opinion about what
//! "today" means. Timestamps are reparsed, but only to be printed — an
//! RFC 3339 instant with fractional seconds is not something a reader should
//! have to decode, and how long a batch took is only knowable by subtracting
//! two of them. A string that will not parse is shown as it arrived.

use crate::{i18n::Locale, tr};
use jiff::{SignedDuration, Timestamp};

/// `2026-08-12T17:00:04.512Z` → `2026-08-12 17:00 UTC`.
fn moment(raw: &str) -> String {
    match raw.parse::<Timestamp>() {
        Ok(timestamp) => timestamp.strftime("%Y-%m-%d %H:%M UTC").to_string(),
        Err(_) => raw.to_string(),
    }
}

/// The clock part alone, for a column whose neighbour already says the day.
fn time_of_day(raw: &str) -> String {
    match raw.parse::<Timestamp>() {
        Ok(timestamp) => timestamp.strftime("%H:%M:%S").to_string(),
        Err(_) => raw.to_string(),
    }
}

/// Coarse duration, largest unit first and never more than two of them.
fn coarse(locale: Locale, duration: SignedDuration) -> String {
    let seconds = duration.as_secs().max(0);
    let days = seconds / 86_400;
    let hours = (seconds % 86_400) / 3600;
    let minutes = (seconds % 3600) / 60;
    if days > 0 {
        format!("{days}d {hours}h")
    } else if hours > 0 {
        format!("{hours}h {minutes}m")
    } else if minutes > 0 {
        format!("{minutes}m {}s", seconds % 60)
    } else if seconds > 0 {
        format!("{seconds}s")
    } else {
        // A run that finished inside the same second is fast, not instant, and
        // "0s" reads like a missing measurement.
        tr!(locale, "ecb-less-than-1s")
    }
}

fn elapsed_between(locale: Locale, from: &str, to: &str) -> Option<String> {
    let (from, to) = (
        from.parse::<Timestamp>().ok()?,
        to.parse::<Timestamp>().ok()?,
    );
    Some(coarse(locale, from.duration_until(to)))
}

/// How far a timestamp is from now, phrased for whichever side of now it is on.
fn from_now(locale: Locale, raw: &str) -> Option<String> {
    let timestamp = raw.parse::<Timestamp>().ok()?;
    let now = Timestamp::now();
    Some(if timestamp >= now {
        tr!(
            locale,
            "ecb-in",
            "time" => coarse(locale, now.duration_until(timestamp)),
        )
    } else {
        tr!(
            locale,
            "ecb-ago",
            "time" => coarse(locale, timestamp.duration_until(now)),
        )
    })
}

/// One import attempt, as the audit log recorded it.
pub(crate) struct ImportBatchView {
    pub batch_id: i64,
    pub status: String,
    pub requested_from: String,
    pub requested_through: String,
    pub endpoint: String,
    pub started_at: String,
    pub completed_at: Option<String>,
    pub verified_through_date: Option<String>,
    pub observation_count: Option<i32>,
    pub inserted_observation_count: Option<i32>,
    pub error_message: Option<String>,
}

impl ImportBatchView {
    pub(crate) fn succeeded(&self) -> bool {
        self.status == "succeeded"
    }

    pub(crate) fn running(&self) -> bool {
        self.status == "running"
    }

    pub(crate) fn failed(&self) -> bool {
        self.status == "failed"
    }

    pub(crate) fn started(&self) -> String {
        moment(&self.started_at)
    }

    /// The finish reads as a clock time: it is all but always the same day as
    /// the start, and repeating the date buys nothing.
    pub(crate) fn finished(&self) -> Option<String> {
        self.completed_at.as_deref().map(time_of_day)
    }

    /// How long the attempt took. A run that suddenly takes minutes instead of
    /// seconds is the first sign the endpoint is struggling.
    pub(crate) fn took(&self, locale: &Locale) -> Option<String> {
        elapsed_between(*locale, &self.started_at, self.completed_at.as_deref()?)
    }

    /// The row's own date range, collapsed when it covers a single day.
    pub(crate) fn window(&self) -> String {
        if self.requested_from == self.requested_through {
            self.requested_from.clone()
        } else {
            format!("{} → {}", self.requested_from, self.requested_through)
        }
    }

    /// New observations against those the response carried. They differ when a
    /// batch re-fetched days an earlier one already owned.
    pub(crate) fn observations(&self, locale: &Locale) -> String {
        match (self.inserted_observation_count, self.observation_count) {
            (Some(inserted), Some(total)) if inserted == total => inserted.to_string(),
            (Some(inserted), Some(total)) => tr!(
                *locale,
                "ecb-new-of",
                "inserted" => inserted as i64,
                "total" => total as i64,
            ),
            (None, Some(total)) => total.to_string(),
            _ => "—".to_string(),
        }
    }
}

pub(crate) struct EcbPageState {
    pub nav: crate::ui::Nav,
    pub verified_through_date: Option<String>,
    pub latest_verifiable_date: String,
    pub healthy: bool,
    pub days_behind: i32,
    pub import_running: bool,
    pub next_import_at: String,
    pub batches: Vec<ImportBatchView>,
    pub covered_currencies: Vec<String>,
    pub transactions_postable_through: Option<String>,
    pub statements_postable_through: Option<String>,
}

impl EcbPageState {
    /// The headline. Three states, because "behind" and "never ran" need
    /// different things done about them.
    pub(crate) fn headline(&self) -> String {
        let locale = self.nav.locale;
        if self.healthy {
            tr!(locale, "ecb-headline-current")
        } else if self.verified_through_date.is_none() {
            tr!(locale, "ecb-headline-never-ran")
        } else {
            tr!(locale, "ecb-headline-behind")
        }
    }

    /// What a reader should do about it, in one sentence.
    pub(crate) fn explanation(&self) -> String {
        let locale = self.nav.locale;
        if self.healthy {
            tr!(locale, "ecb-explanation-current")
        } else if self.verified_through_date.is_none() {
            tr!(locale, "ecb-explanation-never-ran")
        } else {
            tr!(
                locale,
                "ecb-explanation-behind",
                "count" => self.days_behind as i64,
            )
        }
    }

    /// The "3 publication days behind" tag in the coverage row.
    pub(crate) fn behind_label(&self) -> String {
        tr!(
            self.nav.locale,
            "ecb-behind-count",
            "count" => self.days_behind as i64,
        )
    }

    /// "2 failed" above the attempts table.
    pub(crate) fn failed_count_label(&self) -> String {
        tr!(
            self.nav.locale,
            "ecb-failed-count",
            "count" => self.failure_count() as i64,
        )
    }

    /// The class the status card is painted with.
    pub(crate) fn health_class(&self) -> &'static str {
        if self.healthy { "healthy" } else { "unhealthy" }
    }

    /// While a batch is running the card polls; otherwise it sits still. There
    /// is nothing to watch between the scheduled 17:00 runs.
    pub(crate) fn should_poll(&self) -> bool {
        self.import_running
    }

    pub(crate) fn last_failure(&self) -> Option<&ImportBatchView> {
        self.batches.iter().find(|batch| batch.failed())
    }

    /// When the scheduler next wakes, and how long that is from now — the
    /// second half is what tells a reader whether waiting is an option.
    pub(crate) fn next_import(&self) -> String {
        match from_now(self.nav.locale, &self.next_import_at) {
            Some(relative) => format!("{} ({relative})", moment(&self.next_import_at)),
            None => self.next_import_at.clone(),
        }
    }

    /// The newest attempt of any outcome, which is what "has the importer run
    /// at all lately" asks about.
    pub(crate) fn last_attempt(&self) -> Option<String> {
        let batch = self.batches.first()?;
        let when = batch.completed_at.as_deref().unwrap_or(&batch.started_at);
        Some(match from_now(self.nav.locale, when) {
            Some(relative) => format!("{} ({relative})", moment(when)),
            None => moment(when),
        })
    }

    /// Successes are what move coverage; a run of failures on top of an old
    /// success is a different picture from no runs at all.
    pub(crate) fn last_success(&self) -> Option<String> {
        let batch = self.batches.iter().find(|batch| batch.succeeded())?;
        let when = batch.completed_at.as_deref().unwrap_or(&batch.started_at);
        Some(match from_now(self.nav.locale, when) {
            Some(relative) => format!("{} ({relative})", moment(when)),
            None => moment(when),
        })
    }

    /// Failures among the attempts on the page. One is an incident; several in
    /// a row is a broken pipeline, and the count is the only thing that
    /// distinguishes them at a glance.
    pub(crate) fn failure_count(&self) -> usize {
        self.batches.iter().filter(|batch| batch.failed()).count()
    }

    /// Alphabetical, because the reader is looking one up rather than reading
    /// the list through.
    pub(crate) fn currencies(&self) -> Vec<String> {
        let mut currencies = self.covered_currencies.clone();
        currencies.sort();
        currencies
    }
}

#[derive(Debug)]
pub(crate) enum LoadError {
    Unauthenticated,
    Forbidden,
    Backend(String),
}
