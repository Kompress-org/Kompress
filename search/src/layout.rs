//! Where profile indexes live on disk.

use std::path::{Path, PathBuf};

/// The on-disk index format. A new format lives in its own directory, so an
/// executable with new projection semantics never opens old documents.
pub const SEARCH_INDEX_FORMAT_DIRECTORY: &str = "v7";

/// Root for the current on-disk index format.
pub fn search_index_root() -> PathBuf {
    std::env::var_os("TANTIVY_INDEX_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("./tantivy_indexes"))
        .join(SEARCH_INDEX_FORMAT_DIRECTORY)
}

/// Returns the on-disk path for a profile search index.
pub fn search_index_path(root: &Path, profile_name: &str) -> PathBuf {
    root.join(profile_name)
}
