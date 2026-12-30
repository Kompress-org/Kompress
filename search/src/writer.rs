//! Writing a profile index: encoding rows as documents, deleting them, and
//! the writer's commit, rollback and merge policy.

mod thread;

pub use thread::{WriterHandle, WriterThread};

use std::collections::{BTreeMap, HashMap};
use std::fs::create_dir_all;
use std::path::Path;

use common::search::normalize_column_name;
use tantivy::indexer::{IndexWriterOptions, LogMergePolicy};
use tantivy::schema::{OwnedValue, Term};
use tantivy::{Index, IndexWriter, TantivyDocument};

use crate::schema::{
    SchemaFields, create_search_schema, register_tokenizers, search_row_key,
};
use crate::{SearchError, search_index_path, search_index_root};

const INDEX_WRITER_MEMORY_BYTES: usize = 50_000_000;
const INDEX_WRITER_THREADS: usize = 1;
const INDEX_MERGE_THREADS: usize = 1;
const DELETED_DOCS_RATIO_BEFORE_MERGE: f32 = 0.25;

/// One row as the index stores it. Each value is already the search spelling
/// of its column.
#[derive(Clone, Copy, Debug)]
pub struct RowDocument<'a> {
    pub row_revision: u64,
    /// Values by physical column.
    pub values: &'a HashMap<String, String>,
    /// Link ids by physical column: exact matches find rows by the id while
    /// text searches see the label in `values`.
    pub link_ids: &'a HashMap<String, String>,
}

/// The single writer of one profile index.
pub struct ProfileIndexWriter {
    writer: IndexWriter,
    fields: SchemaFields,
}

impl ProfileIndexWriter {
    /// Opens the profile's index, creating it when it does not exist yet.
    pub fn open(profile_name: &str) -> Result<Self, SearchError> {
        let index_path = search_index_path(&search_index_root(), profile_name);
        create_dir_all(&index_path)
            .map_err(SearchError::index("Failed to create index directory"))?;

        let index = if index_path.join("meta.json").exists() {
            Index::open_in_dir(&index_path).map_err(SearchError::index("Failed to open index"))?
        } else {
            Index::create_in_dir(&index_path, create_search_schema())
                .map_err(SearchError::index("Failed to create index"))?
        };
        Self::from_index(index)
    }

    /// Creates a new, empty index at `path`.
    pub fn create_at(path: &Path) -> Result<Self, SearchError> {
        create_dir_all(path).map_err(SearchError::index("Failed to create index directory"))?;
        let index = Index::create_in_dir(path, create_search_schema())
            .map_err(SearchError::index("Failed to create index"))?;
        Self::from_index(index)
    }

    pub(crate) fn from_index(index: Index) -> Result<Self, SearchError> {
        register_tokenizers(&index).map_err(SearchError::index("Failed to register tokenizers"))?;
        let schema = index.schema();
        let fields = SchemaFields::from(&schema)
            .map_err(|error| SearchError::SchemaMismatch(error.into()))?;
        let options = IndexWriterOptions::builder()
            .memory_budget_per_thread(INDEX_WRITER_MEMORY_BYTES)
            .num_worker_threads(INDEX_WRITER_THREADS)
            .num_merge_threads(INDEX_MERGE_THREADS)
            .build();
        let writer = index
            .writer_with_options(options)
            .map_err(SearchError::index("Failed to open index writer"))?;
        Self::configure_merge_policy(&writer);
        Ok(Self { writer, fields })
    }

    fn configure_merge_policy(writer: &IndexWriter) {
        let mut merge_policy = LogMergePolicy::default();
        merge_policy.set_del_docs_ratio_before_merge(DELETED_DOCS_RATIO_BEFORE_MERGE);
        writer.set_merge_policy(Box::new(merge_policy));
    }

    pub fn commit(&mut self) -> Result<(), SearchError> {
        self.writer
            .commit()
            .map_err(SearchError::index("Index commit failed"))?;
        Ok(())
    }

    /// Discards everything since the last commit.
    pub fn rollback(&mut self) -> Result<(), SearchError> {
        self.writer
            .rollback()
            .map_err(SearchError::index("Index rollback failed"))?;
        Self::configure_merge_policy(&self.writer);
        Ok(())
    }

    /// Waits for merges and releases the index lock.
    pub fn finish(self) -> Result<(), SearchError> {
        self.writer
            .wait_merging_threads()
            .map_err(SearchError::index("Index merge failed"))
    }

    /// Removes the current document of a row.
    pub fn delete_current(&mut self, table_name: &str, row_id: i64) {
        let row_key = search_row_key(table_name, row_id);
        self.writer
            .delete_term(Term::from_field_text(self.fields.row_key, &row_key));
    }

    /// Removes every document of a table.
    pub fn delete_table(&mut self, table_name: &str) {
        self.writer
            .delete_term(Term::from_field_text(self.fields.table_name, table_name));
    }

    /// Replaces the current document of a row. `None`, or a row with no
    /// searchable value, leaves the row out. True when a document was added.
    pub fn replace_current(
        &mut self,
        table_name: &str,
        row_id: i64,
        row: Option<&RowDocument<'_>>,
    ) -> Result<bool, SearchError> {
        self.delete_current(table_name, row_id);
        let Some(row) = row else {
            return Ok(false);
        };
        let row_key = search_row_key(table_name, row_id);
        self.add_document(table_name, row_id, &row_key, row)
    }

    fn add_document(
        &mut self,
        table_name: &str,
        row_id: i64,
        row_key: &str,
        row: &RowDocument<'_>,
    ) -> Result<bool, SearchError> {
        let object = indexed_object(row.values);
        if object.is_empty() {
            return Ok(false);
        }

        let fields = &self.fields;
        let mut document = TantivyDocument::default();
        document.add_u64(fields.pg_id, row_id as u64);
        document.add_u64(fields.row_revision, row.row_revision);
        document.add_text(fields.table_name, table_name);
        document.add_text(fields.row_key, row_key);
        document.add_text(fields.all_text, aggregate_text(&object));
        document.add_object(fields.data_word, object.clone());
        document.add_object(fields.data_ngram, object.clone());
        let mut exact = object;
        exact.extend(
            row.link_ids
                .iter()
                .map(|(key, id)| (normalize_column_name(key), OwnedValue::from(id.clone()))),
        );
        document.add_object(fields.data_exact, exact);

        self.writer
            .add_document(document)
            .map_err(SearchError::index("Adding a document failed"))?;
        Ok(true)
    }
}

/// Builds the indexable JSON view of a row.
fn indexed_object(values: &HashMap<String, String>) -> BTreeMap<String, OwnedValue> {
    values
        .iter()
        .filter_map(|(key, value)| {
            let trimmed = value.trim();
            (!trimmed.is_empty()).then(|| {
                (
                    normalize_column_name(key),
                    OwnedValue::from(trimmed.to_string()),
                )
            })
        })
        .collect()
}

fn aggregate_text(object: &BTreeMap<String, OwnedValue>) -> String {
    object
        .values()
        .filter_map(|value| match value {
            OwnedValue::Str(text) => Some(text.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{IndexedTerm, ProfileIndex};

    fn values(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs
            .iter()
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .collect()
    }

    fn document(values: &HashMap<String, String>) -> RowDocument<'_> {
        RowDocument {
            row_revision: 1,
            values,
            link_ids: EMPTY.get_or_init(HashMap::new),
        }
    }

    static EMPTY: std::sync::OnceLock<HashMap<String, String>> = std::sync::OnceLock::new();

    fn frequency(profile: &ProfileIndex, term: IndexedTerm<'_>) -> u64 {
        profile.reload().expect("reader should reload");
        profile
            .document_frequency(term)
            .expect("doc frequency lookup should succeed")
    }

    fn index_rows_with_single_row_commits(rows: &[(i64, HashMap<String, String>)]) -> ProfileIndex {
        let profile = ProfileIndex::in_memory().expect("test index should open");
        for (row_id, row) in rows {
            let mut writer = profile.writer().expect("test writer should open");
            writer
                .replace_current("table1", *row_id, Some(&document(row)))
                .expect("single row indexing should succeed");
            writer.commit().expect("single row commit should succeed");
        }
        profile
    }

    fn index_rows_with_one_bulk_commit(rows: &[(i64, HashMap<String, String>)]) -> ProfileIndex {
        let profile = ProfileIndex::in_memory().expect("test index should open");
        let mut writer = profile.writer().expect("test writer should open");
        for (row_id, row) in rows {
            writer
                .replace_current("table1", *row_id, Some(&document(row)))
                .expect("bulk row indexing should succeed");
        }
        writer.commit().expect("bulk commit should succeed");
        profile
    }

    #[test]
    fn bulk_indexing_has_same_terms_as_single_row_indexing() {
        let rows = vec![
            (
                1,
                values(&[
                    ("id", "1"),
                    ("Name", "Alpha Beta"),
                    ("Amount", "42"),
                    ("Whitespace", "   "),
                    ("Flag", "true"),
                ]),
            ),
            (
                2,
                values(&[
                    ("id", "2"),
                    ("Name", "Cafe Delta"),
                    ("Amount", "17"),
                    ("Note", "Alpha again"),
                ]),
            ),
        ];

        let single = index_rows_with_single_row_commits(&rows);
        let bulk = index_rows_with_one_bulk_commit(&rows);

        for term in [
            IndexedTerm::CurrentRow {
                table_name: "table1",
                row_id: 1,
            },
            IndexedTerm::CurrentRow {
                table_name: "table1",
                row_id: 2,
            },
            IndexedTerm::AllText("alpha"),
            IndexedTerm::AllText("beta"),
            IndexedTerm::AllText("42"),
            IndexedTerm::Word {
                column: "name",
                token: "alpha",
            },
            IndexedTerm::Word {
                column: "amount",
                token: "42",
            },
            IndexedTerm::Ngram {
                column: "name",
                token: "alp",
            },
            IndexedTerm::Exact {
                column: "name",
                value: "alpha beta",
            },
        ] {
            assert_eq!(frequency(&single, term), frequency(&bulk, term));
        }
    }

    #[test]
    fn deleted_row_removes_existing_document() {
        let profile = ProfileIndex::in_memory().expect("test index should open");
        let row = values(&[("Name", "Indexed")]);
        let mut writer = profile.writer().expect("test writer should open");
        writer
            .replace_current("table1", 1, Some(&document(&row)))
            .expect("active row should index");
        writer.commit().expect("initial commit should succeed");
        drop(writer);

        let row_key = IndexedTerm::CurrentRow {
            table_name: "table1",
            row_id: 1,
        };
        assert_eq!(frequency(&profile, row_key), 1);

        let mut writer = profile.writer().expect("test writer should reopen");
        let indexed = writer
            .replace_current("table1", 1, None)
            .expect("deleted row should synchronize");
        writer.commit().expect("delete commit should succeed");

        assert!(!indexed);
        assert_eq!(frequency(&profile, row_key), 0);
    }

    #[test]
    fn journal_name_is_indexed_under_the_virtual_journal_table() {
        let profile = ProfileIndex::in_memory().expect("test index should open");
        let row = values(&[("journal_name", "Sales 2026"), ("currency", "EUR")]);
        let mut writer = profile.writer().expect("test writer should open");
        writer
            .replace_current(
                common::search::JOURNAL_TABLE_NAME,
                42,
                Some(&document(&row)),
            )
            .expect("journal should index");
        writer
            .commit()
            .expect("journal index commit should succeed");

        assert_eq!(
            frequency(
                &profile,
                IndexedTerm::CurrentRow {
                    table_name: "journal_books",
                    row_id: 42,
                }
            ),
            1
        );
        assert_eq!(
            frequency(
                &profile,
                IndexedTerm::Word {
                    column: "journal_name",
                    token: "sales",
                }
            ),
            1
        );
    }

}
