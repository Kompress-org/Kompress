//! Identities, counters and tokens as types of their own, and the references
//! built from them.
//!
//! A protobuf message carries plain integers and text. The conversions here are
//! where they become values that cannot be confused or left out: a table
//! revision is no import revision, and a reviewed operation has no value
//! without the token of its review. `common/proto/VOCABULARY.md` explains the
//! words.
//!
//! These types describe a request and its answer. Saved data keeps its own
//! types and encodings.

mod document_revision;
mod import_contract;
mod posting_review;
mod review;
mod reviewed_link;
mod table_deletion;
mod values;

#[cfg(test)]
mod descriptor_tests;

pub use document_revision::DocumentRevisionRef;
pub use import_contract::ImportContractRef;
pub use review::{ReviewDigest, Reviewed};
pub use reviewed_link::ReviewedLink;
pub use values::{
    AnswerToken, DocumentId, DocumentRevision, ImportRevision, InvalidValue, PostingTemplateId,
    RecordId, RecordRevision, ReviewToken, SettingsToken, TableId, TableRevision,
};
