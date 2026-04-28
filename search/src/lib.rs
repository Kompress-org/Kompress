use std::collections::HashMap;
use std::path::{Path, PathBuf};

use tantivy::collector::TopDocs;
use tantivy::query::{
    BooleanQuery, BoostQuery, FuzzyTermQuery, Occur, Query, QueryParser, TermQuery,
};
use tantivy::schema::{IndexRecordOption, Value};
use tantivy::{Index, TantivyDocument, Term};
use tonic::{Request, Response, Status};

use common::proto::komp_ac::search::searcher_server::Searcher;
use common::proto::komp_ac::search::{search_response::Hit, SearchRequest, SearchResponse};
pub use common::proto::komp_ac::search::searcher_server::SearcherServer;
use common::search::{
    normalize_exact_value, normalize_search_text, register_slovak_tokenizers, search_index_path,
};
use sqlx::{PgPool, Row};
use tracing::info;

const INDEX_ROOT: &str = "./tantivy_indexes";
const DEFAULT_RESULT_LIMIT: usize = 5;
const SEARCH_RESULT_LIMIT: usize = 100;

#[derive(Clone, Copy)]
enum SearchMode {
    Fuzzy,
    Exact,
}

pub struct SearcherService {
    pub pool: PgPool,
}

struct SearchScope {
    profile_name: String,
    requested_table: Option<String>,
    requested_column: Option<String>,
    index_path: PathBuf,
}

struct SearchCandidate {
    score: f32,
    pg_id: i64,
    table_name: String,
}

fn validate_identifier(value: &str, field_name: &str) -> Result<(), Status> {
    let mut chars = value.chars();
    let Some(first) = chars.next() else {
        return Err(Status::invalid_argument(format!(
            "{field_name} must not be empty"
        )));
    };

    if !(first.is_ascii_alphabetic() || first == '_')
        || !chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        return Err(Status::invalid_argument(format!(
            "{field_name} contains invalid characters"
        )));
    }

    Ok(())
}

fn qualify_profile_table(profile_name: &str, table_name: &str) -> String {
    format!("\"{}\".\"{}\"", profile_name, table_name)
}

async fn profile_exists(pool: &PgPool, profile_name: &str) -> Result<bool, Status> {
    let exists =
        sqlx::query_scalar::<_, bool>("SELECT EXISTS(SELECT 1 FROM schemas WHERE name = $1)")
            .bind(profile_name)
            .fetch_one(pool)
            .await
            .map_err(|e| Status::internal(format!("Profile lookup failed: {}", e)))?;
    Ok(exists)
}

// Scope resolution
async fn resolve_search_scope(
    pool: &PgPool,
    profile_name: &str,
    requested_table: Option<&str>,
    requested_column: Option<&str>,
) -> Result<SearchScope, Status> {
    validate_identifier(profile_name, "profile_name")?;

    if !profile_exists(pool, profile_name).await? {
        return Err(Status::not_found(format!(
            "Profile '{}' was not found",
            profile_name
        )));
    }

    let requested_table = if let Some(table_name) =
        requested_table.filter(|value| !value.trim().is_empty())
    {
        validate_identifier(table_name, "table_name")?;

        let row = sqlx::query_scalar::<_, String>(
            r#"
            SELECT td.table_name
            FROM table_definitions td
            JOIN schemas s ON td.schema_id = s.id
            WHERE s.name = $1 AND td.table_name = $2
            "#,
        )
        .bind(profile_name)
        .bind(table_name)
        .fetch_optional(pool)
        .await
        .map_err(|e| Status::internal(format!("Table lookup failed: {}", e)))?;

        Some(row.ok_or_else(|| {
            Status::not_found(format!(
                "Table '{}' was not found in profile '{}'",
                table_name, profile_name
            ))
        })?)
    } else {
        None
    };

    let requested_column = if let Some(column_name) =
        requested_column.filter(|value| !value.trim().is_empty())
    {
        validate_identifier(column_name, "column_name")?;
        Some(column_name.to_string())
    } else {
        None
    };

    Ok(SearchScope {
        profile_name: profile_name.to_string(),
        requested_table,
        requested_column,
        index_path: search_index_path(Path::new(INDEX_ROOT), profile_name),
    })
}

// Query building
fn build_query(
    index: &Index,
    normalized_query: &str,
    mode: SearchMode,
    table_filter: Option<&str>,
    column_filter: Option<&str>,
) -> Result<Option<BooleanQuery>, Status> {
    let schema = index.schema();
    let table_name_field = schema
        .get_field("table_name")
        .map_err(|_| Status::internal("Schema is missing the 'table_name' field."))?;
    let column_exact_field = schema
        .get_field("column_exact")
        .map_err(|_| Status::internal("Schema is missing the 'column_exact' field."))?;
    let prefix_edge_field = schema
        .get_field("prefix_edge")
        .map_err(|_| Status::internal("Schema is missing the 'prefix_edge' field."))?;
    let prefix_full_field = schema
        .get_field("prefix_full")
        .map_err(|_| Status::internal("Schema is missing the 'prefix_full' field."))?;
    let text_ngram_field = schema
        .get_field("text_ngram")
        .map_err(|_| Status::internal("Schema is missing the 'text_ngram' field."))?;

    let words: Vec<&str> = normalized_query.split_whitespace().collect();
    if words.is_empty() {
        return Ok(None);
    }

    let content_query: Box<dyn Query> = if matches!(mode, SearchMode::Exact) {
        if let Some(column_name) = column_filter {
            let exact_term = Term::from_field_text(
                column_exact_field,
                &format!(
                    "{}:{}",
                    column_name.to_ascii_lowercase(),
                    normalize_exact_value(normalized_query)
                ),
            );
            Box::new(TermQuery::new(exact_term, IndexRecordOption::Basic))
        } else {
            let exact_parser = QueryParser::for_index(index, vec![prefix_full_field]);
            let exact_query_str = if words.len() == 1 {
                normalized_query.to_string()
            } else {
                format!("\"{}\"", normalized_query)
            };

            let exact_query = exact_parser
                .parse_query(&exact_query_str)
                .map_err(|e| Status::internal(format!("Failed to build exact query: {}", e)))?;
            Box::new(exact_query)
        }
    } else {
        let mut query_layers: Vec<(Occur, Box<dyn Query>)> = Vec::new();

        // Layer 1: prefix
        {
            let mut must_clauses: Vec<(Occur, Box<dyn Query>)> = Vec::new();
            for word in &words {
                let edge_term = Term::from_field_text(prefix_edge_field, word);
                let full_term = Term::from_field_text(prefix_full_field, word);

                let per_word_query = BooleanQuery::new(vec![
                    (
                        Occur::Should,
                        Box::new(TermQuery::new(edge_term, IndexRecordOption::Basic)),
                    ),
                    (
                        Occur::Should,
                        Box::new(TermQuery::new(full_term, IndexRecordOption::Basic)),
                    ),
                ]);
                must_clauses.push((Occur::Must, Box::new(per_word_query)));
            }

            if !must_clauses.is_empty() {
                let prefix_query = BooleanQuery::new(must_clauses);
                let boosted_query = BoostQuery::new(Box::new(prefix_query), 4.0);
                query_layers.push((Occur::Should, Box::new(boosted_query)));
            }
        }

        // Layer 2: fuzzy
        {
            let last_word = words
                .last()
                .ok_or_else(|| Status::internal("Query normalization lost all tokens"))?;
            let fuzzy_term = Term::from_field_text(prefix_full_field, last_word);
            let fuzzy_query = FuzzyTermQuery::new(fuzzy_term, 2, true);
            let boosted_query = BoostQuery::new(Box::new(fuzzy_query), 3.0);
            query_layers.push((Occur::Should, Box::new(boosted_query)));
        }

        // Layer 3: phrase
        if words.len() > 1 {
            let slop_parser = QueryParser::for_index(index, vec![prefix_full_field]);
            let slop_query_str = format!("\"{}\"~3", normalized_query);
            if let Ok(slop_query) = slop_parser.parse_query(&slop_query_str) {
                let boosted_query = BoostQuery::new(slop_query, 2.0);
                query_layers.push((Occur::Should, Box::new(boosted_query)));
            }
        }

        // Layer 4: ngram
        {
            let ngram_parser = QueryParser::for_index(index, vec![text_ngram_field]);
            if let Ok(ngram_query) = ngram_parser.parse_query(normalized_query) {
                let boosted_query = BoostQuery::new(ngram_query, 1.0);
                query_layers.push((Occur::Should, Box::new(boosted_query)));
            }
        }

        Box::new(BooleanQuery::new(query_layers))
    };

    let mut clauses: Vec<(Occur, Box<dyn Query>)> = vec![(Occur::Must, content_query)];
    if let Some(table_name) = table_filter {
        let table_term = Term::from_field_text(table_name_field, table_name);
        clauses.push((
            Occur::Must,
            Box::new(TermQuery::new(table_term, IndexRecordOption::Basic)),
        ));
    }

    Ok(Some(BooleanQuery::new(clauses)))
}

// Empty query
async fn fetch_default_hits(
    pool: &PgPool,
    profile_name: &str,
    table_name: &str,
) -> Result<Vec<Hit>, Status> {
    let sql = format!(
        "SELECT id, to_jsonb(t) AS data FROM {} t WHERE deleted = FALSE ORDER BY id DESC LIMIT {}",
        qualify_profile_table(profile_name, table_name),
        DEFAULT_RESULT_LIMIT
    );

    let rows = sqlx::query(&sql)
        .fetch_all(pool)
        .await
        .map_err(|e| Status::internal(format!("DB query for default results failed: {}", e)))?;

    Ok(rows
        .into_iter()
        .map(|row| {
            let id: i64 = row.try_get("id").unwrap_or_default();
            let json_data: serde_json::Value = row.try_get("data").unwrap_or_default();
            Hit {
                id,
                score: 0.0,
                content_json: json_data.to_string(),
                table_name: table_name.to_string(),
            }
        })
        .collect())
}

// Search + hydrate
async fn search_profile(
    pool: &PgPool,
    scope: &SearchScope,
    query_str: &str,
    mode: SearchMode,
) -> Result<Vec<Hit>, Status> {
    if !scope.index_path.exists() {
        return Ok(vec![]);
    }

    let index = Index::open_in_dir(&scope.index_path)
        .map_err(|e| Status::internal(format!("Failed to open index: {}", e)))?;
    register_slovak_tokenizers(&index)
        .map_err(|e| Status::internal(format!("Failed to register Slovak tokenizers: {}", e)))?;

    let Some(master_query) = build_query(
        &index,
        &normalize_search_text(query_str),
        mode,
        scope.requested_table.as_deref(),
        scope.requested_column.as_deref(),
    )? else {
        return Ok(vec![]);
    };

    let reader = index
        .reader()
        .map_err(|e| Status::internal(format!("Failed to create index reader: {}", e)))?;
    let searcher = reader.searcher();
    let schema = index.schema();
    let pg_id_field = schema
        .get_field("pg_id")
        .map_err(|_| Status::internal("Schema is missing the 'pg_id' field."))?;
    let table_name_field = schema
        .get_field("table_name")
        .map_err(|_| Status::internal("Schema is missing the 'table_name' field."))?;

    let top_docs = searcher
        .search(&master_query, &TopDocs::with_limit(SEARCH_RESULT_LIMIT))
        .map_err(|e| Status::internal(format!("Search failed: {}", e)))?;

    if top_docs.is_empty() {
        return Ok(vec![]);
    }

    let mut candidates: Vec<SearchCandidate> = Vec::new();
    for (score, doc_address) in top_docs {
        let doc: TantivyDocument = searcher
            .doc(doc_address)
            .map_err(|e| Status::internal(format!("Failed to retrieve document: {}", e)))?;
        let Some(pg_id_value) = doc.get_first(pg_id_field) else {
            continue;
        };
        let Some(table_name_value) = doc.get_first(table_name_field) else {
            continue;
        };
        let Some(pg_id) = pg_id_value.as_u64() else {
            continue;
        };
        let Some(table_name) = table_name_value.as_str() else {
            continue;
        };
        candidates.push(SearchCandidate {
            score,
            pg_id: pg_id as i64,
            table_name: table_name.to_string(),
        });
    }

    if candidates.is_empty() {
        return Ok(vec![]);
    }

    let mut ids_by_table: HashMap<String, Vec<i64>> = HashMap::new();
    for candidate in &candidates {
        ids_by_table
            .entry(candidate.table_name.clone())
            .or_default()
            .push(candidate.pg_id);
    }

    let mut content_map: HashMap<(String, i64), String> = HashMap::new();
    for (table_name, pg_ids) in ids_by_table {
        validate_identifier(&table_name, "table_name")?;
        let sql = format!(
            "SELECT id, to_jsonb(t) AS data FROM {} t WHERE deleted = FALSE AND id = ANY($1)",
            qualify_profile_table(&scope.profile_name, &table_name)
        );

        let rows = sqlx::query(&sql)
            .bind(&pg_ids)
            .fetch_all(pool)
            .await
            .map_err(|e| Status::internal(format!("Database query failed: {}", e)))?;

        for row in rows {
            let id: i64 = row.try_get("id").unwrap_or_default();
            let json_data: serde_json::Value = row.try_get("data").unwrap_or_default();
            content_map.insert((table_name.clone(), id), json_data.to_string());
        }
    }

    Ok(candidates
        .into_iter()
        .filter_map(|candidate| {
            content_map
                .get(&(candidate.table_name.clone(), candidate.pg_id))
                .map(|content_json| Hit {
                    id: candidate.pg_id,
                    score: candidate.score,
                    content_json: content_json.clone(),
                    table_name: candidate.table_name,
                })
        })
        .collect())
}

#[tonic::async_trait]
impl Searcher for SearcherService {
    async fn search_table(
        &self,
        request: Request<SearchRequest>,
    ) -> Result<Response<SearchResponse>, Status> {
        self.run_search(request, SearchMode::Fuzzy).await
    }

    async fn exact_search_table(
        &self,
        request: Request<SearchRequest>,
    ) -> Result<Response<SearchResponse>, Status> {
        self.run_search(request, SearchMode::Exact).await
    }
}

impl SearcherService {
    async fn run_search(
        &self,
        request: Request<SearchRequest>,
        mode: SearchMode,
    ) -> Result<Response<SearchResponse>, Status> {
        let req = request.into_inner();
        let profile_name = req.profile_name.trim();
        if profile_name.is_empty() {
            return Err(Status::invalid_argument("profile_name is required"));
        }

        // Request scope
        let scope =
            resolve_search_scope(
                &self.pool,
                profile_name,
                req.table_name.as_deref().map(str::trim),
                req.column_name.as_deref().map(str::trim),
            )
            .await?;

        let query = req.query.trim();
        if query.is_empty() {
            // Empty query
            let Some(table_name) = scope.requested_table.as_deref() else {
                return Err(Status::invalid_argument(
                    "table_name is required when query is empty",
                ));
            };

            let hits = fetch_default_hits(&self.pool, &scope.profile_name, table_name).await?;
            info!(
                "Empty query for profile '{}' table '{}'. Returning {} default hits.",
                scope.profile_name,
                table_name,
                hits.len()
            );
            return Ok(Response::new(SearchResponse { hits }));
        }

        if scope.requested_table.is_some() && !scope.index_path.exists() {
            return Err(Status::not_found(format!(
                "No search index found for profile '{}'",
                scope.profile_name
            )));
        }

        let mut hits = search_profile(&self.pool, &scope, query, mode).await?;
        hits.sort_by(|left, right| right.score.total_cmp(&left.score));
        if hits.len() > SEARCH_RESULT_LIMIT {
            hits.truncate(SEARCH_RESULT_LIMIT);
        }

        info!(
            "Processed {} search for profile '{}' (table scope: {}). Returning {} hits.",
            match mode {
                SearchMode::Fuzzy => "fuzzy",
                SearchMode::Exact => "exact",
            },
            scope.profile_name,
            scope.requested_table.as_deref().unwrap_or("*"),
            hits.len()
        );

        Ok(Response::new(SearchResponse { hits }))
    }
}
