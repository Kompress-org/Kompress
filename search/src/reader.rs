//! Reading a profile index: the reader cache, running a query, and turning the
//! documents it ranks into typed candidates.

use std::collections::HashMap;
use std::future::Future;
use std::path::Path;
use std::sync::{Arc, Mutex};

use common::search::normalize_column_name;
use tantivy::collector::{Count, TopDocs};
use tantivy::query::{BooleanQuery, BoostQuery, EmptyQuery, Occur, Query, TermQuery, TermSetQuery};
use tantivy::schema::{IndexRecordOption, Term};
use tantivy::{DocAddress, Index, IndexReader, ReloadPolicy, Searcher};

use crate::query_builder::{IndexQuery, build_master_query};
use crate::schema::{
    F_IS_SAVED_VERSION, F_PG_ID, F_ROW_REVISION, F_TABLE_DEFINITION_ID, F_TABLE_NAME,
    F_VERSION_NUMBER, SchemaFields, create_search_schema, json_path_term, normalize_exact,
    register_tokenizers, saved_version_search_row_key, search_row_key,
};
use crate::{ProfileIndexWriter, SearchError, search_index_path, search_index_root};

const SEARCH_SCORE_RELATIVE_FLOOR: f32 = 0.25;
const SEARCH_SCORE_GROUP_WIDTH: f32 = 0.25;

/// Open profile indexes, shared by every search. A reader is opened on first
/// use and kept until its profile index is replaced.
#[derive(Default)]
pub struct IndexCache {
    profiles: Mutex<HashMap<String, Arc<ProfileIndex>>>,
}

impl IndexCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// The profile's index, or `None` when the profile has none on disk.
    pub fn profile(&self, profile_name: &str) -> Result<Option<Arc<ProfileIndex>>, SearchError> {
        let path = search_index_path(&search_index_root(), profile_name);
        if !path.exists() {
            return Ok(None);
        }
        let mut cache_guard = self
            .profiles
            .lock()
            .map_err(|_| SearchError::Poisoned("Profile index cache"))?;
        if let Some(index) = cache_guard.get(profile_name) {
            return Ok(Some(index.clone()));
        }
        let opened = Arc::new(ProfileIndex::open(&path)?);
        cache_guard.insert(profile_name.to_string(), opened.clone());
        Ok(Some(opened))
    }

    /// Forgets the cached reader and runs `replace` while no search can open a
    /// new one, so the next search reads the replacement.
    pub fn replace_profile_index(
        &self,
        profile_name: &str,
        replace: impl FnOnce() -> anyhow::Result<()>,
    ) -> anyhow::Result<()> {
        let mut profiles = self
            .profiles
            .lock()
            .map_err(|_| anyhow::anyhow!("Profile index cache lock poisoned"))?;
        profiles.remove(profile_name);
        replace()
    }
}

/// One profile's index, opened for reading.
pub struct ProfileIndex {
    index: Index,
    reader: IndexReader,
    fields: SchemaFields,
}

impl ProfileIndex {
    pub fn open(path: &Path) -> Result<Self, SearchError> {
        let index = Index::open_in_dir(path).map_err(SearchError::index("Failed to open index"))?;
        Self::from_index(index)
    }

    /// An empty index held in memory, for tests and tools.
    pub fn in_memory() -> Result<Self, SearchError> {
        Self::from_index(Index::create_in_ram(create_search_schema()))
    }

    fn from_index(index: Index) -> Result<Self, SearchError> {
        register_tokenizers(&index).map_err(SearchError::index("Failed to register tokenizers"))?;
        let reader = index
            .reader_builder()
            .reload_policy(ReloadPolicy::OnCommitWithDelay)
            .try_into()
            .map_err(SearchError::index("Failed to build index reader"))?;
        let fields = SchemaFields::from(&index.schema())
            .map_err(|error| SearchError::SchemaMismatch(error.into()))?;

        Ok(Self {
            index,
            reader,
            fields,
        })
    }

    /// A writer on this same index.
    pub fn writer(&self) -> Result<ProfileIndexWriter, SearchError> {
        ProfileIndexWriter::from_index(self.index.clone())
    }

    /// Makes the latest commit visible now instead of shortly after it.
    pub fn reload(&self) -> Result<(), SearchError> {
        self.reader
            .reload()
            .map_err(SearchError::index("Failed to reload index reader"))
    }

    /// How many documents the reader sees.
    pub fn num_docs(&self) -> u64 {
        self.reader.searcher().num_docs()
    }

    /// Prepares `query` against the documents the reader sees now.
    pub fn search(&self, query: IndexQuery<'_>) -> Result<QueryRun, SearchError> {
        self.search_in_tables(query, None)
    }

    /// Restrict candidates before scoring and pagination. An empty list grants no access.
    pub fn search_in_tables(
        &self,
        query: IndexQuery<'_>,
        tables: Option<&[String]>,
    ) -> Result<QueryRun, SearchError> {
        let mut query_tree = build_master_query(
            &self.index,
            &self.fields,
            query.free_query,
            query.constraints,
            query.table_name,
            query.version_scope,
            query.allowed_ids,
        )?;
        if let Some(tables) = tables {
            if tables.is_empty() {
                query_tree = Box::new(EmptyQuery);
            } else {
                let terms = tables.iter().map(|name| Term::from_field_text(self.fields.table_name, name));
                let filter = BoostQuery::new(Box::new(TermSetQuery::new(terms)), 0.0);
                query_tree = Box::new(BooleanQuery::new(vec![
                    (Occur::Must, query_tree),
                    (Occur::Must, Box::new(filter)),
                ]));
            }
        }
        Ok(QueryRun {
            searcher: self.reader.searcher(),
            query: query_tree,
        })
    }

    /// How many documents hold `term`, for checking what was indexed.
    pub fn document_frequency(&self, term: IndexedTerm<'_>) -> Result<u64, SearchError> {
        let fields = &self.fields;
        let term = match term {
            IndexedTerm::CurrentRow { table_name, row_id } => {
                Term::from_field_text(fields.row_key, &search_row_key(table_name, row_id))
            }
            IndexedTerm::SavedVersion {
                table_definition_id,
                row_id,
                version,
            } => Term::from_field_text(
                fields.row_key,
                &saved_version_search_row_key(table_definition_id, row_id, version),
            ),
            IndexedTerm::AllText(token) => Term::from_field_text(fields.all_text, token),
            IndexedTerm::Word { column, token } => {
                json_path_term(fields.data_word, &normalize_column_name(column), token)
            }
            IndexedTerm::Ngram { column, token } => {
                json_path_term(fields.data_ngram, &normalize_column_name(column), token)
            }
            IndexedTerm::Exact { column, value } => json_path_term(
                fields.data_exact,
                &normalize_column_name(column),
                &normalize_exact(value),
            ),
        };
        // Raw doc_freq includes deleted documents until the segment is merged.
        self.reader
            .searcher()
            .search(&TermQuery::new(term, IndexRecordOption::Basic), &Count)
            .map(|count| count as u64)
            .map_err(SearchError::index("Term lookup failed"))
    }

    #[cfg(test)]
    pub(crate) fn into_parts(self) -> (Index, SchemaFields) {
        (self.index, self.fields)
    }
}

/// One indexed term, named the way it was written.
#[derive(Clone, Copy, Debug)]
pub enum IndexedTerm<'a> {
    /// The document of a row as it is now.
    CurrentRow { table_name: &'a str, row_id: i64 },
    /// The document of one saved version.
    SavedVersion {
        table_definition_id: i64,
        row_id: i64,
        version: i64,
    },
    /// A word token in the text of every column.
    AllText(&'a str),
    /// A word token of one column.
    Word { column: &'a str, token: &'a str },
    /// A three-character token of one column.
    Ngram { column: &'a str, token: &'a str },
    /// A whole value of one column, normalized like exact constraints.
    Exact { column: &'a str, value: &'a str },
}

/// The saved version a document holds.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct SavedVersion {
    pub table_definition_id: i64,
    pub version: i64,
}

/// A document the index ranked. It still has to be checked against the source
/// data: the row may have changed or gone since it was indexed.
#[derive(Clone, Debug)]
pub struct Candidate {
    pub score: f32,
    pub table_name: String,
    pub row_id: i64,
    /// The row revision the document was built from.
    pub row_revision: i64,
    /// `None` for the row as it is now.
    pub saved_version: Option<SavedVersion>,
}

impl Candidate {
    pub fn key(&self) -> CandidateKey {
        match self.saved_version {
            Some(saved) => CandidateKey::SavedVersion {
                table_definition_id: saved.table_definition_id,
                row_id: self.row_id,
                version: saved.version,
            },
            None => CandidateKey::Current {
                table_name: self.table_name.clone(),
                row_id: self.row_id,
                row_revision: self.row_revision,
            },
        }
    }
}

/// What makes a candidate valid: a current row must still have the indexed
/// revision, and a saved version must still exist.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum CandidateKey {
    Current {
        table_name: String,
        row_id: i64,
        row_revision: i64,
    },
    SavedVersion {
        table_definition_id: i64,
        row_id: i64,
        version: i64,
    },
}

/// Checks candidates against the source data.
pub trait CandidateValidator {
    type Error;

    /// The version each still valid candidate has: the current one of a
    /// current row, or the saved one. Candidates left out are not valid.
    fn valid_versions(
        &self,
        candidates: &[Candidate],
    ) -> impl Future<Output = Result<HashMap<CandidateKey, i64>, Self::Error>> + Send;
}

/// A candidate the source data confirmed, at the version it has there.
#[derive(Clone, Debug)]
pub struct ValidCandidate {
    pub candidate: Candidate,
    pub version: i64,
}

/// A query bound to one reader snapshot. Every page read from it sees the
/// same documents.
pub struct QueryRun {
    searcher: Searcher,
    query: Box<dyn Query>,
}

impl QueryRun {
    /// Every candidate that scores within the relevance floor of the best
    /// one, best first.
    pub fn ranked_candidates(&self) -> Result<Vec<Candidate>, SearchError> {
        let num_docs = self.searcher.num_docs() as usize;
        if num_docs == 0 {
            return Ok(Vec::new());
        }
        let (documents, _) = self.top_documents(num_docs)?;
        self.candidates_from_documents(documents)
    }

    /// The valid candidates from `offset` on, at most `limit` of them, best
    /// first. The window of ranked documents grows until it holds enough valid
    /// ones, reaches the relevance floor, or covers the whole index.
    pub async fn valid_page<V>(
        &self,
        offset: usize,
        limit: usize,
        validator: &V,
    ) -> Result<Vec<ValidCandidate>, PageError<V::Error>>
    where
        V: CandidateValidator + Sync,
    {
        let num_docs = self.searcher.num_docs() as usize;
        if num_docs == 0 {
            return Ok(Vec::new());
        }

        let requested_candidates = offset.saturating_add(limit).max(1);
        let mut window_limit = requested_candidates.min(num_docs);
        loop {
            let (documents, window) = self.top_documents(window_limit).map_err(PageError::Index)?;
            if window.collected == 0 {
                return Ok(Vec::new());
            }
            let candidates = self
                .candidates_from_documents(documents)
                .map_err(PageError::Index)?;
            let versions = validator
                .valid_versions(&candidates)
                .await
                .map_err(PageError::Validator)?;
            let valid = candidates
                .into_iter()
                .filter_map(|candidate| {
                    let version = *versions.get(&candidate.key())?;
                    Some(ValidCandidate { candidate, version })
                })
                .collect::<Vec<_>>();
            if valid.len() >= requested_candidates
                || window_limit == num_docs
                || window.reached_score_floor
                || window.collected < window_limit
            {
                return Ok(valid.into_iter().skip(offset).take(limit).collect());
            }
            window_limit = window_limit.saturating_mul(2).min(num_docs);
        }
    }

    /// The best `limit` documents, without those scoring below the relevance
    /// floor.
    fn top_documents(&self, limit: usize) -> Result<(Vec<(f32, DocAddress)>, Window), SearchError> {
        // DocAddress is local to this exact Searcher snapshot. Every address
        // returned here must be loaded through the same searcher.
        let top_docs = self
            .searcher
            .search(&*self.query, &TopDocs::with_limit(limit).order_by_score())
            .map_err(SearchError::index("Search failed"))?;
        let collected = top_docs.len();
        let best_score = top_docs
            .first()
            .map(|(score, _)| *score)
            .unwrap_or_default();
        let score_floor = if best_score > 0.0 {
            best_score * SEARCH_SCORE_RELATIVE_FLOOR
        } else {
            0.0
        };
        let reached_score_floor = top_docs
            .last()
            .is_some_and(|(score, _)| *score < score_floor);
        let eligible = top_docs
            .into_iter()
            .filter(|(score, _)| *score >= score_floor)
            .collect();
        Ok((
            eligible,
            Window {
                collected,
                reached_score_floor,
            },
        ))
    }

    fn candidates_from_documents(
        &self,
        documents: Vec<(f32, DocAddress)>,
    ) -> Result<Vec<Candidate>, SearchError> {
        let mut fields_by_segment = HashMap::new();
        for (_, address) in &documents {
            if !fields_by_segment.contains_key(&address.segment_ord) {
                fields_by_segment.insert(
                    address.segment_ord,
                    candidate_segment_fields(&self.searcher, address.segment_ord)?,
                );
            }
        }

        let mut candidates = Vec::with_capacity(documents.len());
        for (score, address) in documents {
            let fields = fields_by_segment.get_mut(&address.segment_ord).ok_or_else(|| {
                SearchError::CorruptDocument(
                    "Search candidate segment fields were not loaded".to_string(),
                )
            })?;
            candidates.push(fields.candidate(score, address.doc_id)?);
        }
        Ok(candidates)
    }
}

/// Why [`QueryRun::valid_page`] failed.
#[derive(Debug)]
pub enum PageError<E> {
    /// Reading the index failed.
    Index(SearchError),
    /// The caller's validator failed.
    Validator(E),
}

struct Window {
    collected: usize,
    reached_score_floor: bool,
}

/// Groups scores into four bands relative to the best one, so an ordered
/// search keeps near-equal hits together before ordering by column.
pub fn relevance_group(score: f32, best_score: f32) -> i32 {
    if best_score <= 0.0 || !best_score.is_finite() || !score.is_finite() {
        return 0;
    }

    ((score.max(0.0) / best_score / SEARCH_SCORE_GROUP_WIDTH).floor() as i32).clamp(0, 3)
}

struct CandidateSegmentFields {
    pg_ids: tantivy::columnar::Column<u64>,
    revisions: tantivy::columnar::Column<u64>,
    saved_version_flags: tantivy::columnar::Column<u64>,
    definition_ids: tantivy::columnar::Column<u64>,
    versions: tantivy::columnar::Column<u64>,
    table_names: tantivy::columnar::StrColumn,
    /// Table names already read from the dictionary, by their ordinal. A
    /// segment holds few tables and many documents of each.
    read_table_names: HashMap<u64, String>,
}

fn candidate_segment_fields(
    searcher: &Searcher,
    segment_ord: u32,
) -> Result<CandidateSegmentFields, SearchError> {
    let segment = searcher.segment_reader(segment_ord);
    let fast_fields = segment.fast_fields();
    let u64_column = |field_name: &str| {
        fast_fields.u64(field_name).map_err(|error| {
            SearchError::CorruptDocument(format!(
                "Search candidate fast field '{field_name}' failed: {error}"
            ))
        })
    };
    let table_names = fast_fields
        .str(F_TABLE_NAME)
        .map_err(|error| {
            SearchError::CorruptDocument(format!(
                "Search candidate fast field '{F_TABLE_NAME}' failed: {error}"
            ))
        })?
        .ok_or_else(|| {
            SearchError::CorruptDocument(format!(
                "Search candidate fast field '{F_TABLE_NAME}' is missing"
            ))
        })?;
    Ok(CandidateSegmentFields {
        pg_ids: u64_column(F_PG_ID)?,
        revisions: u64_column(F_ROW_REVISION)?,
        saved_version_flags: u64_column(F_IS_SAVED_VERSION)?,
        definition_ids: u64_column(F_TABLE_DEFINITION_ID)?,
        versions: u64_column(F_VERSION_NUMBER)?,
        table_names,
        read_table_names: HashMap::new(),
    })
}

impl CandidateSegmentFields {
    fn candidate(&mut self, score: f32, doc_id: u32) -> Result<Candidate, SearchError> {
        let read = |column: &tantivy::columnar::Column<u64>, field_name: &str| {
            column
                .first(doc_id)
                .and_then(|value| i64::try_from(value).ok())
                .ok_or_else(|| {
                    SearchError::CorruptDocument(format!(
                        "Search candidate document has no valid '{field_name}'"
                    ))
                })
        };
        let row_id = read(&self.pg_ids, F_PG_ID)?;
        let row_revision = read(&self.revisions, F_ROW_REVISION)?;
        let is_saved_version = read(&self.saved_version_flags, F_IS_SAVED_VERSION)? != 0;
        let saved_version = if is_saved_version {
            Some(SavedVersion {
                table_definition_id: read(&self.definition_ids, F_TABLE_DEFINITION_ID)?,
                version: read(&self.versions, F_VERSION_NUMBER)?,
            })
        } else {
            None
        };
        Ok(Candidate {
            score,
            table_name: self.table_name(doc_id)?,
            row_id,
            row_revision,
            saved_version,
        })
    }

    fn table_name(&mut self, doc_id: u32) -> Result<String, SearchError> {
        let ord = self.table_names.ords().first(doc_id).ok_or_else(|| {
            SearchError::CorruptDocument("Search candidate document has no table name".to_string())
        })?;
        if let Some(table_name) = self.read_table_names.get(&ord) {
            return Ok(table_name.clone());
        }
        let mut table_name = String::new();
        if !self
            .table_names
            .ord_to_str(ord, &mut table_name)
            .map_err(|error| {
                SearchError::CorruptDocument(format!(
                    "Search candidate table name read failed: {error}"
                ))
            })?
        {
            return Err(SearchError::CorruptDocument(
                "Search candidate table name dictionary entry is missing".to_string(),
            ));
        }
        self.read_table_names.insert(ord, table_name.clone());
        Ok(table_name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranked_candidates_are_empty_for_an_empty_index() {
        let profile = ProfileIndex::in_memory().expect("in-memory index should open");
        let run = profile
            .search(IndexQuery {
                free_query: "anything",
                ..IndexQuery::default()
            })
            .expect("query should build");

        assert!(
            run.ranked_candidates()
                .expect("empty count should not construct a zero-limit collector")
                .is_empty()
        );
    }

    #[test]
    fn relevance_groups_nearby_high_scores_and_separates_low_scores() {
        let best_score = 8.7;

        assert_eq!(relevance_group(8.7, best_score), 3);
        assert_eq!(relevance_group(8.6, best_score), 3);
        assert_eq!(relevance_group(8.4, best_score), 3);
        assert_eq!(relevance_group(7.0, best_score), 3);
        assert_eq!(relevance_group(3.0, best_score), 1);
    }
}
