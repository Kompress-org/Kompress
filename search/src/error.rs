use std::fmt;

/// A failure of the search index. Invalid queries are the caller's fault;
/// every other variant is a failure of the index itself.
#[derive(Debug)]
pub enum SearchError {
    /// A column constraint resolved to no column to search.
    ConstraintWithoutTargets,
    /// An exact value is empty once normalized the way the index stores it.
    EmptyExactValue,
    /// A fuzzy value has no token the index could match.
    NoFuzzyTokens,
    /// The index on disk does not have the schema this build writes.
    SchemaMismatch(anyhow::Error),
    /// Tantivy failed while doing `context`.
    Index {
        context: &'static str,
        source: anyhow::Error,
    },
    /// A document is missing a value every document has.
    CorruptDocument(String),
    /// A lock guarding shared index state was poisoned by a panic.
    Poisoned(&'static str),
}

impl SearchError {
    /// True when the request asked for something the index cannot search.
    pub fn is_invalid_query(&self) -> bool {
        matches!(
            self,
            Self::ConstraintWithoutTargets | Self::EmptyExactValue | Self::NoFuzzyTokens
        )
    }

    pub(crate) fn index<E: Into<anyhow::Error>>(context: &'static str) -> impl FnOnce(E) -> Self {
        move |source| Self::Index {
            context,
            source: source.into(),
        }
    }
}

impl fmt::Display for SearchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ConstraintWithoutTargets => {
                f.write_str("constraint has no searchable column targets")
            }
            Self::EmptyExactValue => f.write_str("exact query is empty after normalization"),
            Self::NoFuzzyTokens => f.write_str("fuzzy query has no searchable tokens"),
            Self::SchemaMismatch(error) => write!(
                f,
                "Search index schema mismatch. Delete the stale index and create it again: {error}"
            ),
            Self::Index { context, source } => write!(f, "{context}: {source}"),
            Self::CorruptDocument(detail) => f.write_str(detail),
            Self::Poisoned(what) => write!(f, "{what} lock poisoned"),
        }
    }
}

// The message already carries the Tantivy detail, so no source is chained:
// callers that join an error with its sources would print it twice.
impl std::error::Error for SearchError {}
