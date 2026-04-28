// common/src/search.rs

use std::path::{Path, PathBuf};
use tantivy::schema::*;
use tantivy::tokenizer::*;
use tantivy::Index;

/// Returns the on-disk path for a profile search index.
pub fn search_index_path(root: &Path, profile_name: &str) -> PathBuf {
    root.join(profile_name)
}

/// Returns the unique index key for one table row inside a profile index.
pub fn search_row_key(table_name: &str, row_id: i64) -> String {
    format!("{}:{}", table_name, row_id)
}

/// Normalizes user-entered search text while preserving letter case.
pub fn normalize_search_text(text: &str) -> String {
    text.chars()
        .map(|ch| match ch {
            'á' | 'à' | 'â' | 'ä' | 'ă' | 'ā' => 'a',
            'Á' | 'À' | 'Â' | 'Ä' | 'Ă' | 'Ā' => 'A',
            'é' | 'è' | 'ê' | 'ë' | 'ě' | 'ē' => 'e',
            'É' | 'È' | 'Ê' | 'Ë' | 'Ě' | 'Ē' => 'E',
            'í' | 'ì' | 'î' | 'ï' | 'ī' => 'i',
            'Í' | 'Ì' | 'Î' | 'Ï' | 'Ī' => 'I',
            'ó' | 'ò' | 'ô' | 'ö' | 'ō' | 'ő' => 'o',
            'Ó' | 'Ò' | 'Ô' | 'Ö' | 'Ō' | 'Ő' => 'O',
            'ú' | 'ù' | 'û' | 'ü' | 'ū' | 'ű' => 'u',
            'Ú' | 'Ù' | 'Û' | 'Ü' | 'Ū' | 'Ű' => 'U',
            'ý' | 'ỳ' | 'ŷ' | 'ÿ' => 'y',
            'Ý' | 'Ỳ' | 'Ŷ' | 'Ÿ' => 'Y',
            'č' => 'c',
            'Č' => 'C',
            'ď' => 'd',
            'Ď' => 'D',
            'ľ' => 'l',
            'Ľ' => 'L',
            'ň' => 'n',
            'Ň' => 'N',
            'ř' => 'r',
            'Ř' => 'R',
            'š' => 's',
            'Š' => 'S',
            'ť' => 't',
            'Ť' => 'T',
            'ž' => 'z',
            'Ž' => 'Z',
            _ => ch,
        })
        .collect()
}

/// Normalizes an exact-match value so indexed data and user input use the same form.
pub fn normalize_exact_value(text: &str) -> String {
    normalize_search_text(text).to_lowercase()
}

/// Creates a hybrid Slovak search schema with optimized prefix fields.
pub fn create_search_schema() -> Schema {
    let mut schema_builder = Schema::builder();

    schema_builder.add_u64_field("pg_id", INDEXED | STORED);
    schema_builder.add_text_field("table_name", STRING | STORED);
    schema_builder.add_text_field("row_key", STRING | STORED);
    schema_builder.add_text_field("column_exact", STRING);

    // For prefixes (1-4 chars).
    let short_prefix_indexing = TextFieldIndexing::default()
        .set_tokenizer("slovak_prefix_edge")
        .set_index_option(IndexRecordOption::WithFreqsAndPositions);
    let short_prefix_options = TextOptions::default()
        .set_indexing_options(short_prefix_indexing)
        .set_stored();
    schema_builder.add_text_field("prefix_edge", short_prefix_options);

    // For the full word.
    let full_word_indexing = TextFieldIndexing::default()
        .set_tokenizer("slovak_prefix_full")
        .set_index_option(IndexRecordOption::WithFreqsAndPositions);
    let full_word_options = TextOptions::default()
        .set_indexing_options(full_word_indexing)
        .set_stored();
    schema_builder.add_text_field("prefix_full", full_word_options);

    // NGRAM FIELD: For substring matching.
    let ngram_field_indexing = TextFieldIndexing::default()
        .set_tokenizer("slovak_ngram")
        .set_index_option(IndexRecordOption::WithFreqsAndPositions);
    let ngram_options = TextOptions::default()
        .set_indexing_options(ngram_field_indexing)
        .set_stored();
    schema_builder.add_text_field("text_ngram", ngram_options);

    schema_builder.build()
}

/// Registers all necessary Slovak tokenizers with the index.
///
/// This must be called by ANY process that opens the index
/// to ensure the tokenizers are loaded into memory.
pub fn register_slovak_tokenizers(index: &Index) -> tantivy::Result<()> {
    let tokenizer_manager = index.tokenizers();

    // TOKENIZER for `prefix_edge`: Edge N-gram (1-4 chars)
    let edge_tokenizer = TextAnalyzer::builder(NgramTokenizer::new(1, 4, true)?)
        .filter(RemoveLongFilter::limit(40))
        .filter(LowerCaser)
        .filter(AsciiFoldingFilter)
        .build();
    tokenizer_manager.register("slovak_prefix_edge", edge_tokenizer);

    // TOKENIZER for `prefix_full`: Simple word tokenizer
    let full_tokenizer = TextAnalyzer::builder(SimpleTokenizer::default())
        .filter(RemoveLongFilter::limit(40))
        .filter(LowerCaser)
        .filter(AsciiFoldingFilter)
        .build();
    tokenizer_manager.register("slovak_prefix_full", full_tokenizer);

    // NGRAM TOKENIZER: For substring matching.
    let ngram_tokenizer = TextAnalyzer::builder(NgramTokenizer::new(3, 3, false)?)
        .filter(RemoveLongFilter::limit(40))
        .filter(LowerCaser)
        .filter(AsciiFoldingFilter)
        .build();
    tokenizer_manager.register("slovak_ngram", ngram_tokenizer);

    Ok(())
}
