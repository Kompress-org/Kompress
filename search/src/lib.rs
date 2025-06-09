// src/lib.rs

use std::path::Path;
use tantivy::collector::TopDocs;
use tantivy::query::{BooleanQuery, Occur, Query, TermQuery};
use tantivy::schema::IndexRecordOption;
use tantivy::tokenizer::Tokenizer;
use tantivy::{Index, TantivyDocument, Term};
use tonic::{Request, Response, Status};

use common::proto::multieko2::search::{
    search_response::Hit, SearchRequest, SearchResponse,
};
use common::proto::multieko2::search::searcher_server::Searcher;
pub use common::proto::multieko2::search::searcher_server::SearcherServer;
use tantivy::schema::Value;

pub struct SearcherService;

// Normalize diacritics in queries
fn normalize_slovak_text(text: &str) -> String {
    text.chars()
        .map(|c| match c {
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
            _ => c,
        })
        .collect()
}

#[tonic::async_trait]
impl Searcher for SearcherService {
    async fn search_table(
        &self,
        request: Request<SearchRequest>,
    ) -> Result<Response<SearchResponse>, Status> {
        let req = request.into_inner();
        let table_name = req.table_name;
        let query_str = req.query;

        if query_str.trim().is_empty() {
            return Err(Status::invalid_argument("Query cannot be empty"));
        }

        let index_path = Path::new("./tantivy_indexes").join(&table_name);
        if !index_path.exists() {
            return Err(Status::not_found(format!(
                "No search index found for table '{}'",
                table_name
            )));
        }

        let index = Index::open_in_dir(&index_path)
            .map_err(|e| Status::internal(format!("Failed to open index: {}", e)))?;

        register_slovak_tokenizer(&index).map_err(|e| {
            Status::internal(format!("Failed to register Slovak tokenizer: {}", e))
        })?;

        let reader = index.reader().map_err(|e| {
            Status::internal(format!("Failed to create index reader: {}", e))
        })?;
        let searcher = reader.searcher();
        let schema = index.schema();

        let text_sk_field = schema.get_field("text_sk").map_err(|_| {
            Status::internal("Schema is missing the 'text_sk' field.")
        })?;
        let pg_id_field = schema.get_field("pg_id").map_err(|_| {
            Status::internal("Schema is missing the 'pg_id' field.")
        })?;

        // --- FINAL, ROBUST QUERY LOGIC ---

        // 1. Get the exact tokenizer used for indexing the target field.
        let mut tokenizer = index
            .tokenizer_for_field(text_sk_field)
            .map_err(|e| Status::internal(format!("Tokenizer not found: {}", e)))?;

        // 2. Manually tokenize the user's normalized query string.
        // CORRECTED: Store the normalized string in a variable to extend its lifetime.
        let normalized_query = normalize_slovak_text(&query_str);
        let mut token_stream = tokenizer.token_stream(&normalized_query);

        let mut terms = Vec::new();
        while let Some(token) = token_stream.next() {
            terms.push(Term::from_field_text(text_sk_field, &token.text));
        }

        if terms.is_empty() {
            return Ok(Response::new(SearchResponse { hits: vec![] }));
        }

        // 3. Create a TermQuery for each token.
        let term_queries: Vec<(Occur, Box<dyn Query>)> = terms
            .into_iter()
            .map(|term| {
                let term_query = TermQuery::new(term, IndexRecordOption::WithFreqs);
                (Occur::Must, Box::new(term_query) as Box<dyn Query>)
            })
            .collect();

        // 4. Combine them into a BooleanQuery.
        let final_query = BooleanQuery::new(term_queries);
        // --- END OF LOGIC ---

        let top_docs = searcher
            .search(&final_query, &TopDocs::with_limit(100))
            .map_err(|e| Status::internal(format!("Search failed: {}", e)))?;

        let mut hits = Vec::new();
        for (score, doc_address) in top_docs {
            let doc: TantivyDocument = searcher.doc(doc_address).map_err(|e| {
                Status::internal(format!("Failed to retrieve document: {}", e))
            })?;

            if let Some(pg_id_value) = doc.get_first(pg_id_field) {
                if let Some(pg_id) = pg_id_value.as_u64() {
                    hits.push(Hit { id: pg_id as i64, score });
                }
            }
        }

        let response = SearchResponse { hits };
        Ok(Response::new(response))
    }
}

/// Registers the Slovak ngram tokenizer
fn register_slovak_tokenizer(index: &Index) -> tantivy::Result<()> {
    use tantivy::tokenizer::*;

    let tokenizer_manager = index.tokenizers();

    if tokenizer_manager.get("slovak").is_none() { // CHANGED BACK TO "slovak"
        let slovak_ngram_tokenizer = TextAnalyzer::builder(
            NgramTokenizer::new(3, 3, false)? // min=3, max=3, prefix_only=false
        )
        .filter(RemoveLongFilter::limit(40))
        .filter(LowerCaser)
        .filter(AsciiFoldingFilter)
        .build();

        tokenizer_manager.register("slovak", slovak_ngram_tokenizer); // CHANGED BACK TO "slovak"
    }

    Ok(())
}
