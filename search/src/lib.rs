mod query_builder;

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use common::proto::komp_ac::search::searcher_server::Searcher;
pub use common::proto::komp_ac::search::searcher_server::SearcherServer;
use common::proto::komp_ac::search::{SearchRequest, SearchResponse, search_response::Hit};
use common::search::{SchemaFields, register_tokenizers, search_index_path};
use query_builder::{ConstraintMode, SearchConstraint, build_master_query};
use sqlx::{AssertSqlSafe, PgPool, Row};
use tantivy::collector::TopDocs;
use tantivy::schema::Value;
use tantivy::{Index, IndexReader, ReloadPolicy, TantivyDocument};
use tonic::{Request, Response, Status};
use tracing::info;

const INDEX_ROOT: &str = "./tantivy_indexes";
const DEFAULT_RESULT_LIMIT: usize = 25;
const HARD_RESULT_LIMIT: usize = 200;
const DEFAULT_LIST_LIMIT: usize = 5;

pub struct SearcherService {
    pub pool: PgPool,
    profiles: Mutex<HashMap<String, Arc<ProfileIndex>>>,
}

impl SearcherService {
    pub fn new(pool: PgPool) -> Self {
        Self {
            pool,
            profiles: Mutex::new(HashMap::new()),
        }
    }

    async fn run_rpc(
        &self,
        request: Request<SearchRequest>,
    ) -> Result<Response<SearchResponse>, Status> {
        let req = request.into_inner();
        let normalized = normalize_request(req)?;

        if !profile_exists(&self.pool, &normalized.profile_name).await? {
            return Err(Status::not_found(format!(
                "Profile '{}' was not found",
                normalized.profile_name
            )));
        }

        if let Some(table_name) = normalized.table_name.as_deref() {
            if !table_exists(&self.pool, &normalized.profile_name, table_name).await? {
                return Err(Status::not_found(format!(
                    "Table '{}' was not found in profile '{}'",
                    table_name, normalized.profile_name
                )));
            }
        }

        if !normalized.has_input() {
            let Some(table_name) = normalized.table_name.as_deref() else {
                return Err(Status::invalid_argument(
                    "table_name is required when query is empty",
                ));
            };

            let hits = fetch_latest_rows(
                &self.pool,
                &normalized.profile_name,
                table_name,
                normalized.limit.unwrap_or(DEFAULT_LIST_LIMIT),
            )
            .await?;
            return Ok(Response::new(SearchResponse { hits }));
        }

        let index_path = search_index_path(Path::new(INDEX_ROOT), &normalized.profile_name);
        if !index_path.exists() {
            return Err(Status::not_found(format!(
                "No search index found for profile '{}'",
                normalized.profile_name
            )));
        }

        let profile = profile_index(&self.profiles, &normalized.profile_name, &index_path)?;
        let mut hits = run_search(
            &self.pool,
            &profile,
            &normalized.profile_name,
            normalized.table_name.as_deref(),
            &normalized.free_query,
            &normalized.must,
            normalized.limit.unwrap_or(DEFAULT_RESULT_LIMIT),
        )
        .await?;

        hits.sort_by(|left, right| right.score.total_cmp(&left.score));
        if let Some(limit) = normalized.limit {
            if hits.len() > limit {
                hits.truncate(limit);
            }
        }

        info!(
            "search: profile={} table={:?} free='{}' constraints={} hits={}",
            normalized.profile_name,
            normalized.table_name,
            normalized.free_query,
            normalized.must.len(),
            hits.len()
        );

        Ok(Response::new(SearchResponse { hits }))
    }
}

struct ProfileIndex {
    index: Index,
    reader: IndexReader,
    fields: SchemaFields,
}

impl ProfileIndex {
    fn open(path: &Path) -> Result<Self, Status> {
        let index = Index::open_in_dir(path)
            .map_err(|e| Status::internal(format!("Failed to open index: {}", e)))?;
        register_tokenizers(&index)
            .map_err(|e| Status::internal(format!("Failed to register tokenizers: {}", e)))?;
        let reader = index
            .reader_builder()
            .reload_policy(ReloadPolicy::OnCommitWithDelay)
            .try_into()
            .map_err(|e| Status::internal(format!("Failed to build index reader: {}", e)))?;
        let fields = SchemaFields::from(&index.schema()).map_err(|e| {
            Status::internal(format!(
                "Search index schema mismatch. Delete the stale index and create it again: {}",
                e
            ))
        })?;

        Ok(Self {
            index,
            reader,
            fields,
        })
    }
}

#[derive(Debug)]
struct NormalizedSearchRequest {
    profile_name: String,
    table_name: Option<String>,
    free_query: String,
    must: Vec<SearchConstraint>,
    limit: Option<usize>,
}

impl NormalizedSearchRequest {
    fn has_input(&self) -> bool {
        !self.free_query.is_empty() || !self.must.is_empty()
    }
}

fn profile_index(
    cache: &Mutex<HashMap<String, Arc<ProfileIndex>>>,
    profile_name: &str,
    path: &Path,
) -> Result<Arc<ProfileIndex>, Status> {
    {
        let cache_guard = cache
            .lock()
            .map_err(|_| Status::internal("Profile index cache lock poisoned"))?;
        if let Some(index) = cache_guard.get(profile_name) {
            return Ok(index.clone());
        }
    }

    let opened = Arc::new(ProfileIndex::open(path)?);
    let mut cache_guard = cache
        .lock()
        .map_err(|_| Status::internal("Profile index cache lock poisoned"))?;
    if let Some(index) = cache_guard.get(profile_name) {
        return Ok(index.clone());
    }
    cache_guard.insert(profile_name.to_string(), opened.clone());
    Ok(opened)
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

fn validate_search_column(value: &str) -> Result<(), Status> {
    if value.is_empty() {
        return Err(Status::invalid_argument(
            "constraint.column must not be empty",
        ));
    }

    if value.chars().any(|ch| ch.is_control() || ch == '\0') {
        return Err(Status::invalid_argument(
            "constraint.column contains invalid characters",
        ));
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

async fn table_exists(pool: &PgPool, profile_name: &str, table_name: &str) -> Result<bool, Status> {
    let exists = sqlx::query_scalar::<_, bool>(
        r#"
        SELECT EXISTS(
            SELECT 1
            FROM table_definitions td
            JOIN schemas s ON td.schema_id = s.id
            WHERE s.name = $1 AND td.table_name = $2
        )
        "#,
    )
    .bind(profile_name)
    .bind(table_name)
    .fetch_one(pool)
    .await
    .map_err(|e| Status::internal(format!("Table lookup failed: {}", e)))?;
    Ok(exists)
}

fn normalize_request(req: SearchRequest) -> Result<NormalizedSearchRequest, Status> {
    let profile_name = req.profile_name.trim();
    if profile_name.is_empty() {
        return Err(Status::invalid_argument("profile_name is required"));
    }
    validate_identifier(profile_name, "profile_name")?;

    let table_name = match req.table_name.as_deref().map(str::trim) {
        Some(table_name) if !table_name.is_empty() => {
            validate_identifier(table_name, "table_name")?;
            Some(table_name.to_string())
        }
        _ => None,
    };

    let free_query = req.free_query.trim().to_string();
    let mut must = Vec::new();

    for constraint in req.must {
        let column = constraint.column.trim();
        validate_search_column(column)?;

        let query = constraint.query.trim();
        if query.is_empty() {
            return Err(Status::invalid_argument(
                "constraint.query must not be empty",
            ));
        }

        must.push(SearchConstraint {
            column: column.to_string(),
            query: query.to_string(),
            mode: constraint_mode_from_proto(constraint.mode),
        });
    }

    let limit = req
        .limit
        .map(|value| (value as usize).min(HARD_RESULT_LIMIT));

    Ok(NormalizedSearchRequest {
        profile_name: profile_name.to_string(),
        table_name,
        free_query,
        must,
        limit,
    })
}

fn constraint_mode_from_proto(raw_mode: i32) -> ConstraintMode {
    match raw_mode {
        2 => ConstraintMode::Exact,
        _ => ConstraintMode::Fuzzy,
    }
}

async fn fetch_latest_rows(
    pool: &PgPool,
    profile_name: &str,
    table_name: &str,
    limit: usize,
) -> Result<Vec<Hit>, Status> {
    let sql = format!(
        "SELECT id, to_jsonb(t) AS data FROM {} t WHERE deleted = FALSE ORDER BY id DESC LIMIT $1",
        qualify_profile_table(profile_name, table_name)
    );

    let rows = sqlx::query(AssertSqlSafe(sql))
        .bind(limit as i64)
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

async fn run_search(
    pool: &PgPool,
    profile: &ProfileIndex,
    profile_name: &str,
    table_filter: Option<&str>,
    free_query: &str,
    must: &[SearchConstraint],
    limit: usize,
) -> Result<Vec<Hit>, Status> {
    let master_query = build_master_query(
        &profile.index,
        &profile.fields,
        free_query,
        must,
        table_filter,
    )?;

    let searcher = profile.reader.searcher();
    let top_docs = searcher
        .search(&*master_query, &TopDocs::with_limit(limit).order_by_score())
        .map_err(|e| Status::internal(format!("Search failed: {}", e)))?;

    if top_docs.is_empty() {
        return Ok(vec![]);
    }

    let mut candidates: Vec<(f32, i64, String)> = Vec::with_capacity(top_docs.len());
    for (score, doc_address) in top_docs {
        let doc: TantivyDocument = searcher
            .doc(doc_address)
            .map_err(|e| Status::internal(format!("Failed to retrieve document: {}", e)))?;
        let Some(pg_id) = doc
            .get_first(profile.fields.pg_id)
            .and_then(|value| value.as_u64())
        else {
            continue;
        };
        let Some(table_name) = doc
            .get_first(profile.fields.table_name)
            .and_then(|value| value.as_str())
        else {
            continue;
        };
        candidates.push((score, pg_id as i64, table_name.to_string()));
    }

    if candidates.is_empty() {
        return Ok(vec![]);
    }

    let mut ids_by_table: HashMap<String, Vec<i64>> = HashMap::new();
    for (_, pg_id, table_name) in &candidates {
        ids_by_table
            .entry(table_name.clone())
            .or_default()
            .push(*pg_id);
    }

    let mut content_map: HashMap<(String, i64), String> = HashMap::new();
    for (table_name, pg_ids) in ids_by_table {
        validate_identifier(&table_name, "table_name")?;
        let sql = format!(
            "SELECT id, to_jsonb(t) AS data FROM {} t WHERE deleted = FALSE AND id = ANY($1)",
            qualify_profile_table(profile_name, &table_name)
        );

        let rows = sqlx::query(AssertSqlSafe(sql))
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
        .filter_map(|(score, pg_id, table_name)| {
            content_map
                .get(&(table_name.clone(), pg_id))
                .map(|content_json| Hit {
                    id: pg_id,
                    score,
                    content_json: content_json.clone(),
                    table_name,
                })
        })
        .collect())
}

#[tonic::async_trait]
impl Searcher for SearcherService {
    async fn search(
        &self,
        request: Request<SearchRequest>,
    ) -> Result<Response<SearchResponse>, Status> {
        self.run_rpc(request).await
    }
}
