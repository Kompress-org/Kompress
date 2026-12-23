//! The thread that owns every index writer. Tantivy writers block, so they
//! live on one dedicated thread and async callers send it work.

use std::collections::HashMap;
use std::path::PathBuf;

use tokio::sync::{mpsc, oneshot};

use super::ProfileIndexWriter;

const MAX_ACTIVE_INDEX_WRITERS: usize = 8;

/// The open writers by profile, least recently used closed first.
#[derive(Default)]
pub(crate) struct IndexWriterRegistry {
    writers: HashMap<String, (ProfileIndexWriter, u64)>,
    usage_clock: u64,
}

impl IndexWriterRegistry {
    fn get_or_open(&mut self, profile_name: &str) -> anyhow::Result<&mut ProfileIndexWriter> {
        self.usage_clock = self.usage_clock.wrapping_add(1);
        if !self.writers.contains_key(profile_name) {
            if self.writers.len() >= MAX_ACTIVE_INDEX_WRITERS {
                let least_recently_used = self
                    .writers
                    .iter()
                    .min_by_key(|(_, (_, last_used))| *last_used)
                    .map(|(name, _)| name.clone())
                    .expect("a full writer registry cannot be empty");
                if let Some((writer, _)) = self.writers.remove(&least_recently_used) {
                    writer.finish()?;
                }
            }
            self.writers.insert(
                profile_name.to_string(),
                (ProfileIndexWriter::open(profile_name)?, self.usage_clock),
            );
        }
        let (writer, last_used) = self
            .writers
            .get_mut(profile_name)
            .expect("writer was just inserted");
        *last_used = self.usage_clock;
        Ok(writer)
    }

    fn finish(self) -> anyhow::Result<()> {
        let mut first_error = None;
        for (_, (writer, _)) in self.writers {
            if let Err(error) = writer.finish()
                && first_error.is_none()
            {
                first_error = Some(error);
            }
        }
        if let Some(error) = first_error {
            return Err(error.into());
        }
        Ok(())
    }

    fn close(&mut self, profile_name: &str) -> anyhow::Result<()> {
        if let Some((writer, _)) = self.writers.remove(profile_name) {
            writer.finish()?;
        }
        Ok(())
    }

    fn rollback(&mut self, profile_name: &str) -> anyhow::Result<()> {
        let Some((writer, _)) = self.writers.get_mut(profile_name) else {
            return Ok(());
        };
        if let Err(error) = writer.rollback() {
            if let Err(close_error) = self.close(profile_name) {
                return Err(anyhow::anyhow!(
                    "{error}; failed to close discarded search-index writer: {close_error}"
                ));
            }
            return Err(error.into());
        }
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn insert(&mut self, profile_name: &str, writer: ProfileIndexWriter) {
        self.writers
            .insert(profile_name.to_string(), (writer, self.usage_clock));
    }
}

// A lost reply stops this owner before any later command can reuse its writers.
type Command = Box<dyn FnOnce(&mut IndexWriterRegistry) -> bool + Send>;

/// The writer thread. Every call waits for the thread to finish its work.
pub struct WriterThread {
    sender: mpsc::Sender<Command>,
    stopped: oneshot::Receiver<anyhow::Result<()>>,
}

impl WriterThread {
    pub fn start() -> anyhow::Result<Self> {
        // The coordinator awaits every reply; this also bounds accidental extra submissions.
        let (sender, mut receiver) = mpsc::channel::<Command>(1);
        let (stopped_tx, stopped) = oneshot::channel();
        std::thread::Builder::new()
            .name("tantivy-writer".to_string())
            .spawn(move || {
                let mut writers = IndexWriterRegistry::default();
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    while let Some(command) = receiver.blocking_recv() {
                        if !command(&mut writers) {
                            break;
                        }
                    }
                }));
                receiver.close();
                let finish_result = writers.finish();
                let result = match result {
                    Ok(()) => finish_result,
                    Err(payload) => Err(anyhow::anyhow!(
                        "Tantivy writer thread panicked: {}",
                        panic_detail(payload.as_ref())
                    )),
                };
                if let Err(error) = &result {
                    tracing::error!(%error, "Tantivy writer thread stopped with an error");
                }
                let _ = stopped_tx.send(result);
            })?;
        Ok(Self { sender, stopped })
    }

    pub fn is_closed(&self) -> bool {
        self.sender.is_closed()
    }

    pub(crate) async fn execute<T: Send + 'static>(
        &self,
        operation: impl FnOnce(&mut IndexWriterRegistry) -> anyhow::Result<T> + Send + 'static,
    ) -> anyhow::Result<T> {
        execute(&self.sender, operation).await
    }

    /// Runs blocking work, such as moving index directories, on the writer
    /// thread, in order with every writer operation.
    pub async fn run_blocking<T: Send + 'static>(
        &self,
        operation: impl FnOnce() -> anyhow::Result<T> + Send + 'static,
    ) -> anyhow::Result<T> {
        self.execute(move |_| operation()).await
    }

    pub async fn get_or_open(&self, profile_name: &str) -> anyhow::Result<WriterHandle> {
        let name = profile_name.to_string();
        self.execute(move |writers| writers.get_or_open(&name).map(|_| ()))
            .await?;
        Ok(WriterHandle {
            profile_name: profile_name.to_string(),
            sender: self.sender.clone(),
        })
    }

    /// Writes the profile into a new index at `path` instead of its own.
    pub async fn create_at(
        &self,
        profile_name: &str,
        path: PathBuf,
    ) -> anyhow::Result<WriterHandle> {
        let name = profile_name.to_string();
        self.execute(move |writers| {
            writers.close(&name)?;
            let writer = ProfileIndexWriter::create_at(&path)?;
            writers.writers.insert(name, (writer, writers.usage_clock));
            Ok(())
        })
        .await?;
        Ok(WriterHandle {
            profile_name: profile_name.to_string(),
            sender: self.sender.clone(),
        })
    }

    pub async fn close(&self, profile_name: &str) -> anyhow::Result<()> {
        let name = profile_name.to_string();
        self.execute(move |writers| writers.close(&name)).await
    }

    pub async fn rollback(&self, profile_name: &str) -> anyhow::Result<()> {
        let name = profile_name.to_string();
        self.execute(move |writers| writers.rollback(&name)).await
    }

    /// Applies `apply` and commits, or rolls the writer back when either fails.
    pub async fn apply_and_commit(
        &self,
        profile_name: &str,
        apply: impl FnOnce(&mut ProfileIndexWriter) -> anyhow::Result<()> + Send + 'static,
    ) -> anyhow::Result<()> {
        let name = profile_name.to_string();
        self.execute(move |writers| {
            let writer = writers.get_or_open(&name)?;
            // Application, commit and failure recovery are one indivisible command.
            let result = apply(writer).and_then(|()| Ok(writer.commit()?));
            if let Err(error) = result {
                if let Err(rollback_error) = writers.rollback(&name) {
                    return Err(anyhow::anyhow!(
                        "{error}; writer rollback also failed: {rollback_error}"
                    ));
                }
                return Err(error);
            }
            Ok(())
        })
        .await
    }

    pub async fn finish(self) -> anyhow::Result<()> {
        drop(self.sender);
        self.stopped
            .await
            .map_err(|_| anyhow::anyhow!("Tantivy writer shutdown reply was lost"))?
    }
}

async fn execute<T: Send + 'static>(
    sender: &mpsc::Sender<Command>,
    operation: impl FnOnce(&mut IndexWriterRegistry) -> anyhow::Result<T> + Send + 'static,
) -> anyhow::Result<T> {
    let (reply, completion) = oneshot::channel();
    sender
        .send(Box::new(move |writers| {
            if reply.is_closed() {
                return false;
            }
            let result = operation(writers);
            reply.send(result).is_ok()
        }))
        .await
        .map_err(|_| anyhow::anyhow!("Tantivy writer thread is not running"))?;
    completion
        .await
        .map_err(|_| anyhow::anyhow!("Tantivy writer command reply was lost"))?
}

fn panic_detail(payload: &(dyn std::any::Any + Send)) -> &str {
    if let Some(message) = payload.downcast_ref::<String>() {
        message.as_str()
    } else if let Some(message) = payload.downcast_ref::<&str>() {
        message
    } else {
        "panic with a non-string payload"
    }
}

/// One profile's open writer on the writer thread.
pub struct WriterHandle {
    profile_name: String,
    sender: mpsc::Sender<Command>,
}

impl WriterHandle {
    pub async fn execute<T: Send + 'static>(
        &self,
        operation: impl FnOnce(&mut ProfileIndexWriter) -> anyhow::Result<T> + Send + 'static,
    ) -> anyhow::Result<T> {
        let name = self.profile_name.clone();
        execute(&self.sender, move |writers| {
            let (writer, _) = writers
                .writers
                .get_mut(&name)
                .ok_or_else(|| anyhow::anyhow!("Search-index writer for '{name}' is closed"))?;
            operation(writer)
        })
        .await
    }

    pub async fn commit(&self) -> anyhow::Result<()> {
        self.execute(|writer| Ok(writer.commit()?)).await
    }

    pub async fn rollback(&self) -> anyhow::Result<()> {
        let name = self.profile_name.clone();
        execute(&self.sender, move |writers| writers.rollback(&name)).await
    }

    pub async fn finish(self) -> anyhow::Result<()> {
        let name = self.profile_name;
        execute(&self.sender, move |writers| writers.close(&name)).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{IndexedTerm, ProfileIndex, RowDocument};

    fn write_row(writer: &mut ProfileIndexWriter, value: &str) -> anyhow::Result<()> {
        let values = HashMap::from([("name".to_string(), value.to_string())]);
        let row = RowDocument {
            row_revision: 1,
            values: &values,
            link_ids: &HashMap::new(),
        };
        writer.replace_current("customers", 7, Some(&row))?;
        let original = HashMap::from([("name".to_string(), "original".to_string())]);
        let saved = RowDocument {
            values: &original,
            ..row
        };
        writer.replace_saved_version("customers", 40, 7, 1, Some(&saved))?;
        Ok(())
    }

    async fn install_index(worker: &WriterThread) -> std::sync::Arc<ProfileIndex> {
        let profile = std::sync::Arc::new(ProfileIndex::in_memory().unwrap());
        let installed = profile.clone();
        worker
            .execute(move |writers| {
                writers.insert("profile", installed.writer()?);
                Ok(())
            })
            .await
            .expect("in-memory writer should open");
        profile
    }

    fn current_documents(profile: &ProfileIndex) -> u64 {
        profile.reload().unwrap();
        profile
            .document_frequency(IndexedTerm::CurrentRow {
                table_name: "customers",
                row_id: 7,
            })
            .unwrap()
    }

    #[tokio::test]
    async fn writer_thread_commits_replayed_batches_without_duplicates() {
        let worker = WriterThread::start().unwrap();
        let profile = install_index(&worker).await;
        let handle = worker.get_or_open("profile").await.unwrap();
        let caller = std::thread::current().id();
        for _ in 0..2 {
            worker
                .apply_and_commit("profile", move |writer| {
                    assert_ne!(std::thread::current().id(), caller);
                    write_row(writer, "current")
                })
                .await
                .unwrap();
            assert_eq!(current_documents(&profile), 1);
            assert_eq!(profile.num_docs(), 2);
        }
        handle.finish().await.unwrap();
        worker.finish().await.unwrap();
        let _reopened = profile
            .writer()
            .expect("shutdown must release the writer lock");
    }

    #[tokio::test]
    async fn writer_thread_rolls_back_failed_work_before_next_commit() {
        let worker = WriterThread::start().unwrap();
        let profile = install_index(&worker).await;
        let handle = worker.get_or_open("profile").await.unwrap();
        worker
            .apply_and_commit("profile", |writer| write_row(writer, "committed"))
            .await
            .unwrap();
        let result = worker
            .apply_and_commit("profile", |writer| {
                write_row(writer, "uncommitted")?;
                Err(anyhow::anyhow!("injected batch failure"))
            })
            .await;
        assert!(result.is_err());
        handle.commit().await.unwrap();
        profile.reload().unwrap();
        for (value, expected) in [("committed", 1), ("uncommitted", 0), ("original", 1)] {
            assert_eq!(
                profile
                    .document_frequency(IndexedTerm::AllText(value))
                    .unwrap(),
                expected
            );
        }
        handle.finish().await.unwrap();
        worker.finish().await.unwrap();
    }

    #[tokio::test]
    async fn writer_thread_reports_panics_and_rejects_more_work() {
        let worker = WriterThread::start().unwrap();
        let result: anyhow::Result<()> = worker.execute(|_| panic!("injected worker panic")).await;
        assert!(result.is_err());
        assert!(worker.execute(|_| Ok(())).await.is_err());
        assert!(worker.finish().await.is_err());
    }

    #[tokio::test]
    async fn writer_thread_stops_after_a_lost_reply() {
        let worker = WriterThread::start().unwrap();
        let (started_tx, started_rx) = oneshot::channel();
        let (release_tx, release_rx) = std::sync::mpsc::channel();
        let sender = worker.sender.clone();
        let request = tokio::spawn(async move {
            execute(&sender, move |_| {
                let _ = started_tx.send(());
                release_rx.recv().unwrap();
                Ok(())
            })
            .await
        });
        started_rx.await.unwrap();
        request.abort();
        assert!(request.await.unwrap_err().is_cancelled());
        release_tx.send(()).unwrap();
        worker.finish().await.unwrap();
    }
}
