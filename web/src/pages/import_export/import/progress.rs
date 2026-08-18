//! Where a running import has got to, while it is still running.
//!
//! An import of a large file is one long chunked walk through the prepared
//! rows, and until now the browser saw none of it: the POST simply did not
//! answer until the last chunk was in. The walk now runs as its own task and
//! records what it has done here, so the page can ask — every second, through
//! the ordinary poll-until-finished shape `admin/ecb` already uses — and show
//! it.
//!
//! The registry is this process's memory and nothing more. A job is readable
//! only by the session that started it, and finished jobs are dropped shortly
//! after they are read: the durable record of an import is the rows it wrote.

use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

use axum::http::StatusCode;

/// How long a finished import stays readable. Long enough for the poll that is
/// already in flight to collect it, and for a reload to still find it.
const KEEP_FINISHED: Duration = Duration::from_secs(300);

/// How an import ended.
///
/// Kept as what happened rather than as rendered markup: the import runs in a
/// task with no request behind it, and the words belong to whoever asks —
/// in their language, in whichever alert their page expects.
#[derive(Clone, Debug)]
pub(crate) enum Outcome {
    /// Every chunk was accepted.
    Succeeded,
    /// The backend stopped on one row. `inserted` on the snapshot says how much
    /// of the file went in before it, and stays true: those rows remain.
    RowFailed {
        status: StatusCode,
        /// One-based row of the file the user handed over, header included.
        csv_row: usize,
        backend: String,
    },
    /// The backend refused the batch, or could not be reached at all.
    Refused { status: StatusCode, message: String },
    /// The session went away while the import ran, so the remaining chunks
    /// could not be sent.
    SessionLost,
}

/// One import, from the first chunk to whatever ended it.
struct Job {
    /// The session that started it, so a job id alone does not read someone
    /// else's import.
    session: String,
    table_name: String,
    total_rows: usize,
    inserted: usize,
    started: Instant,
    finished: Option<(Instant, Outcome)>,
}

/// What one poll shows.
pub(crate) struct Snapshot {
    pub table_name: String,
    pub inserted: usize,
    pub total_rows: usize,
    pub elapsed: Duration,
    /// `None` while the import is still walking through the file.
    pub outcome: Option<Outcome>,
}

impl Snapshot {
    /// How far along, as whole percent. A file with no rows is finished.
    pub(crate) fn percent(&self) -> u64 {
        if self.total_rows == 0 {
            return 100;
        }
        (self.inserted as u64 * 100 / self.total_rows as u64).min(100)
    }

    /// Rows per second so far, or `None` before there is anything to divide:
    /// a rate measured over no elapsed time or no rows is not a rate.
    pub(crate) fn rows_per_second(&self) -> Option<u64> {
        let seconds = self.elapsed.as_secs_f64();
        if self.inserted == 0 || seconds < 0.5 {
            return None;
        }
        Some((self.inserted as f64 / seconds).round() as u64)
    }

    /// How long the rest should take at the rate measured so far.
    pub(crate) fn remaining(&self) -> Option<Duration> {
        let rate = self.rows_per_second()?;
        if rate == 0 {
            return None;
        }
        let left = self.total_rows.saturating_sub(self.inserted) as u64;
        Some(Duration::from_secs(left.div_ceil(rate)))
    }
}

/// Every import this process is running or has just finished.
#[derive(Clone, Default)]
pub(crate) struct ImportJobs {
    jobs: Arc<Mutex<HashMap<String, Job>>>,
}

impl ImportJobs {
    /// Registers an import about to start, and hands back the id the page polls.
    pub(crate) fn start(&self, session: &str, table_name: &str, total_rows: usize) -> String {
        let id = next_id();
        let mut jobs = self.lock();
        prune(&mut jobs);
        jobs.insert(
            id.clone(),
            Job {
                session: session.to_string(),
                table_name: table_name.to_string(),
                total_rows,
                inserted: 0,
                started: Instant::now(),
                finished: None,
            },
        );
        id
    }

    /// Records the running total after a chunk was accepted.
    pub(crate) fn advance(&self, id: &str, inserted: usize) {
        if let Some(job) = self.lock().get_mut(id) {
            job.inserted = inserted;
        }
    }

    /// Records how the import ended. `inserted` is the final count, which for a
    /// failure is what went in before the row that stopped it.
    pub(crate) fn finish(&self, id: &str, inserted: usize, outcome: Outcome) {
        if let Some(job) = self.lock().get_mut(id) {
            job.inserted = inserted;
            job.finished = Some((Instant::now(), outcome));
        }
    }

    /// The job as `session` may see it: its own, or nothing.
    pub(crate) fn snapshot(&self, id: &str, session: &str) -> Option<Snapshot> {
        let mut jobs = self.lock();
        prune(&mut jobs);
        let job = jobs.get(id).filter(|job| job.session == session)?;
        Some(Snapshot {
            table_name: job.table_name.clone(),
            inserted: job.inserted,
            total_rows: job.total_rows,
            elapsed: job
                .finished
                .as_ref()
                .map_or_else(|| job.started.elapsed(), |(at, _)| *at - job.started),
            outcome: job.finished.as_ref().map(|(_, outcome)| outcome.clone()),
        })
    }

    /// Whether this session already has an import walking through a file.
    ///
    /// One at a time per session: the Import button used to be unusable until
    /// the whole import had answered, and now that it answers immediately a
    /// second click would send the same file again.
    pub(crate) fn is_running(&self, session: &str) -> bool {
        let mut jobs = self.lock();
        prune(&mut jobs);
        jobs.values()
            .any(|job| job.session == session && job.finished.is_none())
    }

    /// A poisoned registry is one panicked handler, not a reason to refuse
    /// every later import: the map itself is plain data.
    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, Job>> {
        self.jobs.lock().unwrap_or_else(|error| error.into_inner())
    }
}

fn prune(jobs: &mut HashMap<String, Job>) {
    jobs.retain(|_, job| match &job.finished {
        Some((at, _)) => at.elapsed() < KEEP_FINISHED,
        None => true,
    });
}

/// A per-process counter, which is all the uniqueness an id needs: what keeps
/// one session from reading another's import is the session check, not an
/// unguessable id.
fn next_id() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_job_is_readable_only_by_the_session_that_started_it() {
        let jobs = ImportJobs::default();
        let id = jobs.start("session-a", "customers", 10);

        assert!(jobs.snapshot(&id, "session-a").is_some());
        assert!(jobs.snapshot(&id, "session-b").is_none());
        assert!(jobs.snapshot("does-not-exist", "session-a").is_none());
    }

    #[test]
    fn progress_is_what_the_last_chunk_reported() {
        let jobs = ImportJobs::default();
        let id = jobs.start("session", "customers", 400);

        jobs.advance(&id, 300);
        let snapshot = jobs.snapshot(&id, "session").unwrap();

        assert_eq!(snapshot.inserted, 300);
        assert_eq!(snapshot.percent(), 75);
        assert!(snapshot.outcome.is_none());
    }

    /// A failure keeps the count it reached: those rows are in the table, and
    /// the message about what to do next is built from that number.
    #[test]
    fn a_finished_job_keeps_its_count_and_its_outcome() {
        let jobs = ImportJobs::default();
        let id = jobs.start("session", "customers", 400);

        jobs.advance(&id, 300);
        jobs.finish(
            &id,
            340,
            Outcome::RowFailed {
                status: StatusCode::UNPROCESSABLE_ENTITY,
                csv_row: 342,
                backend: "invalid value".to_string(),
            },
        );
        let snapshot = jobs.snapshot(&id, "session").unwrap();

        assert_eq!(snapshot.inserted, 340);
        assert!(matches!(
            snapshot.outcome,
            Some(Outcome::RowFailed { csv_row: 342, .. })
        ));
        assert!(!jobs.is_running("session"));
    }

    #[test]
    fn a_session_has_one_running_import_at_a_time() {
        let jobs = ImportJobs::default();
        let id = jobs.start("session", "customers", 10);

        assert!(jobs.is_running("session"));
        assert!(!jobs.is_running("other"));

        jobs.finish(&id, 10, Outcome::Succeeded);
        assert!(!jobs.is_running("session"));
    }

    /// Nothing to insert is not a stalled bar at 0%.
    #[test]
    fn an_empty_file_is_a_finished_bar() {
        let snapshot = Snapshot {
            table_name: "customers".to_string(),
            inserted: 0,
            total_rows: 0,
            elapsed: Duration::from_secs(1),
            outcome: Some(Outcome::Succeeded),
        };

        assert_eq!(snapshot.percent(), 100);
    }

    #[test]
    fn a_rate_needs_both_rows_and_time_before_it_means_anything() {
        let measured = Snapshot {
            table_name: "customers".to_string(),
            inserted: 500,
            total_rows: 2_000,
            elapsed: Duration::from_secs(10),
            outcome: None,
        };
        assert_eq!(measured.rows_per_second(), Some(50));
        assert_eq!(measured.remaining(), Some(Duration::from_secs(30)));

        let too_early = Snapshot {
            inserted: 0,
            elapsed: Duration::from_millis(100),
            ..measured
        };
        assert_eq!(too_early.rows_per_second(), None);
        assert_eq!(too_early.remaining(), None);
    }
}
