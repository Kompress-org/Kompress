//! The full-text search index. This crate owns everything Tantivy: the
//! schema and tokenizers, writing and deleting documents, the reader cache,
//! and building, running and scoring queries. Deciding what rows mean, which
//! of them a caller may see, and whether a candidate is still current is left
//! to the caller.

mod error;
mod layout;
mod query_builder;
mod reader;
mod schema;
mod writer;

pub use error::SearchError;
pub use layout::{SEARCH_INDEX_FORMAT_DIRECTORY, search_index_path, search_index_root};
pub use query_builder::{
    ConstraintMode, IndexQuery, SearchConstraint, SearchConstraintTarget, VersionScope,
};
pub use reader::{
    Candidate, CandidateKey, CandidateValidator, IndexCache, IndexedTerm, PageError, ProfileIndex,
    QueryRun, SavedVersion, ValidCandidate, relevance_group,
};
pub use writer::{ProfileIndexWriter, RowDocument, WriterHandle, WriterThread};
