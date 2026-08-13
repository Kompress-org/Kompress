//! What the ECB page renders.
//!
//! Dates and timestamps arrive as strings and stay strings: the backend
//! derived them from the accounting calendar, and reparsing them here would
//! only create a second opinion about what "today" means.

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
    pub(crate) fn observations(&self) -> String {
        match (self.inserted_observation_count, self.observation_count) {
            (Some(inserted), Some(total)) if inserted == total => inserted.to_string(),
            (Some(inserted), Some(total)) => format!("{inserted} new of {total}"),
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
}

impl EcbPageState {
    /// The headline. Three states, because "behind" and "never ran" need
    /// different things done about them.
    pub(crate) fn headline(&self) -> &'static str {
        if self.healthy {
            "Rates are current"
        } else if self.verified_through_date.is_none() {
            "No rates have ever been imported"
        } else {
            "Rates are behind"
        }
    }

    /// What a reader should do about it, in one sentence.
    pub(crate) fn explanation(&self) -> String {
        if self.healthy {
            "Every publication day up to the latest one is verified, so conversions post normally.".to_string()
        } else if self.verified_through_date.is_none() {
            "Until one succeeds, every conversion in a foreign currency is refused for want of coverage.".to_string()
        } else {
            format!(
                "{} publication {} missing. A conversion dated inside the gap is refused until the importer catches up.",
                self.days_behind,
                if self.days_behind == 1 { "day is" } else { "days are" }
            )
        }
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
}

#[derive(Debug)]
pub(crate) enum LoadError {
    Unauthenticated,
    Forbidden,
    Backend(String),
}
