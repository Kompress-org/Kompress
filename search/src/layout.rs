//! Where profile indexes live on disk.

use std::path::{Path, PathBuf};

/// The on-disk index format. A new format lives in its own directory, so an
/// executable with new projection semantics never opens old documents.
pub const SEARCH_INDEX_FORMAT_DIRECTORY: &str = "v8";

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

#[cfg(test)]
mod tests {
    use crate::schema::create_search_schema;
    use crate::{IndexedTerm, ProfileIndex, RowDocument};
    use std::collections::HashMap;
    use tantivy::Index;

    /// The Tantivy file format of the indexes in `v8`.
    const TANTIVY_FORMAT: u32 = 7;

    /// `meta.json` of an index in `v8` without documents, as Tantivy 0.26 wrote it.
    const TANTIVY_0_26_META: &str = r#"{"index_settings":{"docstore_compression":"lz4","docstore_blocksize":16384},"segments":[],"schema":[
        {"name":"pg_id","type":"u64","options":{"indexed":true,"fieldnorms":true,"fast":true,"stored":true}},
        {"name":"row_revision","type":"u64","options":{"indexed":false,"fieldnorms":false,"fast":true,"stored":true}},
        {"name":"table_name","type":"text","options":{"indexing":{"record":"basic","fieldnorms":true,"tokenizer":"raw"},"stored":true,"fast":true}},
        {"name":"row_key","type":"text","options":{"indexing":{"record":"basic","fieldnorms":true,"tokenizer":"raw"},"stored":true,"fast":false}},
        {"name":"all_text","type":"text","options":{"indexing":{"record":"position","fieldnorms":true,"tokenizer":"kw_word"},"stored":false,"fast":false}},
        {"name":"data_word","type":"json_object","options":{"stored":false,"indexing":{"record":"position","fieldnorms":true,"tokenizer":"kw_word"},"fast":false,"expand_dots_enabled":false}},
        {"name":"data_ngram","type":"json_object","options":{"stored":false,"indexing":{"record":"position","fieldnorms":true,"tokenizer":"kw_ngram"},"fast":false,"expand_dots_enabled":false}},
        {"name":"data_exact","type":"json_object","options":{"stored":false,"indexing":{"record":"basic","fieldnorms":true,"tokenizer":"kw_exact"},"fast":false,"expand_dots_enabled":false}}
    ],"opstamp":0}"#;

    fn stored_index() -> tempfile::TempDir {
        let directory = tempfile::tempdir().unwrap();
        std::fs::write(directory.path().join("meta.json"), TANTIVY_0_26_META).unwrap();
        directory
    }

    // When one of these fails, `SEARCH_INDEX_FORMAT_DIRECTORY` needs a new name:
    // this build cannot go on with the indexes that are on disk.

    #[test]
    fn tantivy_reads_the_files_of_stored_indexes() {
        let readable = tantivy::INDEX_FORMAT_OLDEST_SUPPORTED_VERSION..=tantivy::INDEX_FORMAT_VERSION;
        assert!(readable.contains(&TANTIVY_FORMAT), "{readable:?}");
    }

    #[test]
    fn a_stored_index_has_the_schema_of_a_new_one() {
        let directory = stored_index();
        let index = Index::open_in_dir(directory.path()).unwrap();
        assert_eq!(index.schema(), create_search_schema());
    }

    #[test]
    fn a_stored_index_takes_new_rows() {
        let directory = stored_index();
        let profile = ProfileIndex::open(directory.path()).unwrap();
        let mut writer = profile.writer().unwrap();
        let values = HashMap::from([("1".to_string(), "Žltý kôň".to_string())]);
        let row = RowDocument {
            row_revision: 1,
            values: &values,
            link_ids: &HashMap::new(),
        };
        writer.replace_current("customers", 7, Some(&row)).unwrap();
        writer.commit().unwrap();
        profile.reload().unwrap();

        let word = IndexedTerm::Word {
            column: "1",
            token: "zlty",
        };
        assert_eq!(profile.document_frequency(word).unwrap(), 1);
    }
}
