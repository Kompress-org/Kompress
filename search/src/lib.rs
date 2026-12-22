mod query_builder;

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, Mutex};

use common::alias::canonical_alias;
use common::proto::kompress::search::{SearchOrderDirection, SearchRequest, SearchVersionScope};
use common::search::{
    F_IS_SAVED_VERSION, F_PG_ID, F_ROW_REVISION, F_TABLE_DEFINITION_ID, F_TABLE_NAME, F_VERSION_NUMBER,
    SchemaFields, canonical_exact_search_value, canonical_fuzzy_search_value,
    parse_saved_version_search_row_key, register_tokenizers, search_index_path, search_row_key,
};
use common::system_column::{is_internal_column, is_system_column};
use query_builder::{ConstraintMode, SearchConstraint, SearchConstraintTarget, build_master_query};
use sqlx::{AssertSqlSafe, PgPool, Row};
use tantivy::collector::TopDocs;
use tantivy::query::Query;
use tantivy::{Index, IndexReader, ReloadPolicy};
use tonic::Status;
use tracing::info;

const DEFAULT_RESULT_LIMIT: usize = 60;
const HARD_RESULT_LIMIT: usize = 200;
const DEFAULT_LIST_LIMIT: usize = 5;
const SEARCH_SCORE_RELATIVE_FLOOR: f32 = 0.25;
const SEARCH_SCORE_GROUP_WIDTH: f32 = 0.25;

/// One row a search found, in result order. The search only decides which
/// rows match and how they rank; the server reads what each row contains.
#[derive(Debug, Clone, PartialEq)]
pub struct FoundRow {
    pub table_name: String,
    pub id: i64,
    /// The row version that matched: the current one, or a saved one.
    pub version: i64,
    pub score: f32,
    pub position: Option<u64>,
    pub is_saved_version: bool,
}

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

    /// The rows matching `request`, in result order.
    pub async fn find(&self, request: SearchRequest) -> Result<Vec<FoundRow>, Status> {
        let mut normalized = normalize_request(request)?;

        if !profile_exists(&self.pool, &normalized.profile_name).await? {
            return Err(Status::not_found(format!(
                "Profile '{}' was not found",
                normalized.profile_name
            )));
        }

        if let Some(table_name) = normalized.table_name.clone() {
            normalized.table_name = Some(
                visible_table_name(&self.pool, &normalized.profile_name, &table_name)
                    .await?
                    .ok_or_else(|| {
                        Status::not_found(format!(
                            "Table '{}' was not found in profile '{}'",
                            table_name, normalized.profile_name
                        ))
                    })?,
            );
        }

        if !normalized.has_input() {
            if normalized.version_scope != SearchVersionScope::Current {
                return Err(Status::invalid_argument(
                    "searches for saved versions require text or a column constraint",
                ));
            }
            let Some(table_name) = normalized.table_name.as_deref() else {
                return Err(Status::invalid_argument(
                    "table_name is required when query is empty",
                ));
            };

            return fetch_ordered_rows(
                &self.pool,
                &normalized.profile_name,
                table_name,
                normalized.order.as_ref(),
                normalized.limit.unwrap_or(DEFAULT_LIST_LIMIT),
                normalized.offset,
            )
            .await;
        }

        let index_path = search_index_path(
            &common::search::search_index_root(),
            &normalized.profile_name,
        );
        if !index_path.exists() {
            return Err(Status::not_found(format!(
                "No search index found for profile '{}'",
                normalized.profile_name
            )));
        }

        let resolved_must = resolve_constraints(
            &self.pool,
            &normalized.profile_name,
            normalized.table_name.as_deref(),
            &normalized.must,
        )
        .await?;

        let profile = profile_index(&self.profiles, &normalized.profile_name, &index_path)?;
        let allowed_ids = related_allowed_ids(&self.pool, &profile, &normalized).await?;
        if allowed_ids.as_ref().is_some_and(HashSet::is_empty) {
            return Ok(Vec::new());
        }
        let mut hits = run_search(
            &self.pool,
            &profile,
            &normalized.profile_name,
            normalized.table_name.as_deref(),
            &normalized.free_query,
            &resolved_must,
            normalized.limit.unwrap_or(DEFAULT_RESULT_LIMIT),
            normalized.offset,
            normalized.order.as_ref(),
            normalized.version_scope,
            allowed_ids.as_ref(),
        )
        .await?;

        if normalized.order.is_none() {
            hits.sort_by(|left, right| right.score.total_cmp(&left.score));
            if let Some(limit) = normalized.limit {
                if hits.len() > limit {
                    hits.truncate(limit);
                }
            }
        }

        info!(
            "search: profile={} table={:?} free='{}' constraints={} hits={}",
            normalized.profile_name,
            normalized.table_name,
            normalized.free_query,
            resolved_must.len(),
            hits.len()
        );

        Ok(hits)
    }

    /// The tables child conditions search, so callers can check access to them.
    pub async fn related_tables(&self, request: &SearchRequest) -> Result<Vec<String>, Status> {
        if request.children.is_empty() {
            return Ok(Vec::new());
        }
        let Some(table_name) = request.table_name.as_deref() else {
            return Ok(Vec::new());
        };
        if visible_table_name(&self.pool, &request.profile_name, table_name.trim()).await?.is_none() {
            return Ok(Vec::new());
        }
        let mut tables = request.children.iter()
            .map(|constraint| constraint.child_table.trim().to_string()).collect::<Vec<_>>();
        tables.sort();
        tables.dedup();
        Ok(tables)
    }

    /// How many rows match `request` in its one table.
    pub async fn count(&self, request: SearchRequest) -> Result<u64, Status> {
        let mut normalized = normalize_request(request)?;
        let requested_table_name = normalized.table_name.clone().ok_or_else(|| {
            Status::invalid_argument("table_name is required when counting search results")
        })?;
        if !normalized.has_input() {
            return Err(Status::invalid_argument(
                "counting search results requires text or a column constraint",
            ));
        }
        if !profile_exists(&self.pool, &normalized.profile_name).await? {
            return Err(Status::not_found("Search table was not found"));
        }
        normalized.table_name =
            visible_table_name(&self.pool, &normalized.profile_name, &requested_table_name).await?;
        let table_name = normalized
            .table_name
            .as_deref()
            .ok_or_else(|| Status::not_found("Search table was not found"))?;
        let index_path = search_index_path(
            &common::search::search_index_root(),
            &normalized.profile_name,
        );
        if !index_path.exists() {
            return Err(Status::not_found(format!(
                "No search index found for profile '{}'",
                normalized.profile_name
            )));
        }
        let constraints = resolve_constraints(
            &self.pool,
            &normalized.profile_name,
            Some(table_name),
            &normalized.must,
        )
        .await?;
        let profile = profile_index(&self.profiles, &normalized.profile_name, &index_path)?;
        let allowed_ids = related_allowed_ids(&self.pool, &profile, &normalized).await?;
        if allowed_ids.as_ref().is_some_and(HashSet::is_empty) {
            return Ok(0);
        }
        let query = build_master_query(
            &profile.index,
            &profile.fields,
            &normalized.free_query,
            &constraints,
            Some(table_name),
            normalized.version_scope,
            allowed_ids.as_ref(),
        )?;
        count_authoritative_matches(
            &self.pool,
            &profile,
            &normalized.profile_name,
            table_name,
            &*query,
            &constraints,
        )
        .await
    }
}

fn intersect_allowed_ids(allowed: &mut Option<HashSet<i64>>, next: HashSet<i64>) {
    match allowed {
        Some(ids) => ids.retain(|id| next.contains(id)),
        None => *allowed = Some(next),
    }
}

async fn resolve_link(
    pool: &PgPool,
    profile_name: &str,
    table_name: &str,
    column: &str,
) -> Result<(String, String), Status> {
    let rows = sqlx::query_as::<_, (String, String, String)>(
        r#"SELECT column_def.display_name, column_def.physical_name, target.table_name
           FROM table_definition_columns column_def
           JOIN table_definition_links link ON link.column_id = column_def.id
           JOIN table_definitions target ON target.id = link.linked_table_id
           JOIN schemas target_owner ON target_owner.id = target.schema_id
           WHERE column_def.table_definition_id = (
               SELECT definition.id FROM table_definitions definition
               JOIN schemas owner ON owner.id = definition.schema_id
               WHERE definition.table_name = $2 AND definition.deleted = FALSE
                 AND (owner.name = $1 OR definition.is_global = TRUE)
               ORDER BY definition.is_global ASC LIMIT 1
           )
             AND target.deleted = FALSE
             AND (target_owner.name = $1 OR target.is_global = TRUE)
             AND target.id = (
                 SELECT visible.id FROM table_definitions visible
                 JOIN schemas owner ON owner.id = visible.schema_id
                 WHERE visible.canonical_table_name = target.canonical_table_name
                   AND visible.deleted = FALSE
                   AND (owner.name = $1 OR visible.is_global = TRUE)
                 ORDER BY visible.is_global ASC LIMIT 1
             )"#,
    )
    .bind(profile_name)
    .bind(table_name)
    .fetch_all(pool)
    .await
    .map_err(|error| Status::internal(format!("Search link lookup failed: {error}")))?;
    rows.into_iter()
        .find(|(display, _, _)| canonical_alias(display) == canonical_alias(column))
        .map(|(_, physical, target)| (physical, target))
        .ok_or_else(|| Status::invalid_argument(format!("Link column '{column}' was not found in '{table_name}'")))
}

async fn matching_current_ids(
    pool: &PgPool,
    profile: &ProfileIndex,
    profile_name: &str,
    table_name: &str,
    text: &str,
) -> Result<Vec<i64>, Status> {
    let query = build_master_query(
        &profile.index, &profile.fields, text, &[], Some(table_name),
        SearchVersionScope::Current, None,
    )?;
    let (current, _) = collect_matching_candidates(profile, &*query, &[])?;
    Ok(validated_current_ids(pool, profile_name, table_name, &current)
        .await?.into_iter().collect())
}

async fn related_allowed_ids(
    pool: &PgPool,
    profile: &ProfileIndex,
    request: &NormalizedSearchRequest,
) -> Result<Option<HashSet<i64>>, Status> {
    let mut allowed = None;
    let Some(table) = request.table_name.as_deref() else {
        return Ok(None);
    };
    for constraint in &request.children {
        let child = visible_table_name(pool, &request.profile_name, &constraint.child_table).await?
            .ok_or_else(|| Status::invalid_argument("Child table was not found"))?;
        let (column, target) = resolve_link(pool, &request.profile_name, &child, &constraint.link_column).await?;
        if target != table {
            return Err(Status::invalid_argument("Child link must point at the searched table"));
        }
        let ids = matching_current_ids(pool, profile, &request.profile_name, &child, &constraint.query).await?;
        let qualified = qualified_visible_table(pool, &request.profile_name, &child).await?;
        let column = quote_identifier(&column);
        let ids = sqlx::query_scalar::<_, i64>(AssertSqlSafe(format!(
            "SELECT DISTINCT {column} FROM {qualified} \
             WHERE deleted = FALSE AND id = ANY($1) AND {column} IS NOT NULL"
        )))
        .bind(&ids)
        .fetch_all(pool)
        .await
        .map_err(|error| Status::internal(format!("Child search failed: {error}")))?;
        intersect_allowed_ids(&mut allowed, ids.into_iter().collect());
    }
    Ok(allowed)
}

async fn count_authoritative_matches(
    pool: &PgPool,
    profile: &ProfileIndex,
    profile_name: &str,
    table_name: &str,
    query: &dyn Query,
    must: &[SearchConstraint],
) -> Result<u64, Status> {
    let (current_rows, saved_versions) = collect_matching_candidates(profile, query, must)?;
    count_validated_candidates(pool, profile_name, table_name, &current_rows, &saved_versions).await
}

/// A waiting row matches without a relevance of its own, so no score may
/// drop it again.
fn relative_floor(must: &[SearchConstraint]) -> f32 {
    let waiting = must.iter().flat_map(|constraint| &constraint.targets).any(|target| !target.waiting.is_empty());
    if waiting { 0.0 } else { SEARCH_SCORE_RELATIVE_FLOOR }
}

fn collect_matching_candidates(
    profile: &ProfileIndex,
    query: &dyn Query,
    must: &[SearchConstraint],
) -> Result<(Vec<(i64, i64)>, Vec<(i64, i64, i64)>), Status> {
    let searcher = profile.reader.searcher();
    let documents = top_documents_for_count(&searcher, query)?;
    let best_score = documents
        .first()
        .map(|(score, _)| *score)
        .unwrap_or_default();
    let score_floor = if best_score > 0.0 {
        best_score * relative_floor(must)
    } else {
        0.0
    };
    let mut documents_by_segment: HashMap<u32, Vec<u32>> = HashMap::new();
    for (score, address) in documents {
        if score >= score_floor {
            documents_by_segment
                .entry(address.segment_ord)
                .or_default()
                .push(address.doc_id);
        }
    }
    let mut current_rows = Vec::new();
    let mut saved_versions = Vec::new();
    for (segment_ord, segment_documents) in documents_by_segment {
        let segment = searcher.segment_reader(segment_ord);
        let fast_fields = segment.fast_fields();
        let pg_ids = fast_fields.u64(F_PG_ID).map_err(|error| {
            Status::internal(format!(
                "Search count fast field '{F_PG_ID}' failed: {error}"
            ))
        })?;
        let saved_version_flags = fast_fields.u64(F_IS_SAVED_VERSION).map_err(|error| {
            Status::internal(format!(
                "Search count fast field '{F_IS_SAVED_VERSION}' failed: {error}"
            ))
        })?;
        let revisions = fast_fields.u64(F_ROW_REVISION).map_err(|error| {
            Status::internal(format!(
                "Search count fast field '{F_ROW_REVISION}' failed: {error}"
            ))
        })?;
        let definition_ids = fast_fields.u64(F_TABLE_DEFINITION_ID).map_err(|error| {
            Status::internal(format!(
                "Search count fast field '{F_TABLE_DEFINITION_ID}' failed: {error}"
            ))
        })?;
        let versions = fast_fields.u64(F_VERSION_NUMBER).map_err(|error| {
            Status::internal(format!(
                "Search count fast field '{F_VERSION_NUMBER}' failed: {error}"
            ))
        })?;
        let read = |column: &tantivy::columnar::Column<u64>,
                    doc_id,
                    field_name: &str|
         -> Result<i64, Status> {
            column
                .first(doc_id)
                .and_then(|value| i64::try_from(value).ok())
                .ok_or_else(|| {
                    Status::internal(format!("Search count document has no valid '{field_name}'"))
                })
        };
        for doc_id in segment_documents {
            let row_id = read(&pg_ids, doc_id, F_PG_ID)?;
            if read(&saved_version_flags, doc_id, F_IS_SAVED_VERSION)? != 0 {
                saved_versions.push((
                    read(&definition_ids, doc_id, F_TABLE_DEFINITION_ID)?,
                    row_id,
                    read(&versions, doc_id, F_VERSION_NUMBER)?,
                ));
            } else {
                current_rows.push((row_id, read(&revisions, doc_id, F_ROW_REVISION)?));
            }
        }
    }
    current_rows.sort_unstable();
    current_rows.dedup();
    saved_versions.sort_unstable();
    saved_versions.dedup();

    Ok((current_rows, saved_versions))
}

fn top_documents_for_count(
    searcher: &tantivy::Searcher,
    query: &dyn Query,
) -> Result<Vec<(f32, tantivy::DocAddress)>, Status> {
    if searcher.num_docs() == 0 {
        return Ok(Vec::new());
    }
    // DocAddress is local to this exact Searcher snapshot. The caller must use
    // the same searcher to load every address returned here.
    searcher
        .search(
            query,
            &TopDocs::with_limit(searcher.num_docs() as usize).order_by_score(),
        )
        .map_err(|error| Status::internal(format!("Search count failed: {error}")))
}

async fn count_validated_candidates(
    pool: &PgPool,
    profile_name: &str,
    table_name: &str,
    current_rows: &[(i64, i64)],
    saved_versions: &[(i64, i64, i64)],
) -> Result<u64, Status> {
    let current_count = validated_current_ids(pool, profile_name, table_name, current_rows).await?.len() as i64;
    let saved_version_count = if saved_versions.is_empty() {
        0
    } else {
        let definition_ids = saved_versions.iter().map(|item| item.0).collect::<Vec<_>>();
        let row_ids = saved_versions.iter().map(|item| item.1).collect::<Vec<_>>();
        let versions = saved_versions.iter().map(|item| item.2).collect::<Vec<_>>();
        sqlx::query_scalar::<_, i64>(
            r#"SELECT COUNT(*)
               FROM UNNEST($1::BIGINT[], $2::BIGINT[], $3::BIGINT[])
                    AS requested(table_definition_id, source_row_id, version_number)
               JOIN table_row_versions version
                 ON version.table_definition_id = requested.table_definition_id
                AND version.source_row_id = requested.source_row_id
                AND version.version_number = requested.version_number
               JOIN table_definitions definition ON definition.id = version.table_definition_id
               JOIN schemas owner ON owner.id = definition.schema_id
               WHERE definition.table_name = $4
                 AND definition.deleted = FALSE
                 AND (owner.name = $5 OR definition.is_global = TRUE)"#,
        )
        .bind(&definition_ids)
        .bind(&row_ids)
        .bind(&versions)
        .bind(table_name)
        .bind(profile_name)
        .fetch_one(pool)
        .await
        .map_err(|error| {
            Status::internal(format!("Saved-version search count validation failed: {error}"))
        })?
    };
    u64::try_from(current_count.saturating_add(saved_version_count))
        .map_err(|_| Status::internal("Search count was negative"))
}

async fn validated_current_ids(
    pool: &PgPool,
    profile_name: &str,
    table_name: &str,
    current_rows: &[(i64, i64)],
) -> Result<HashSet<i64>, Status> {
    if current_rows.is_empty() {
        return Ok(HashSet::new());
    }
    let qualified_table = qualified_visible_table(pool, profile_name, table_name).await?;
    let ids = current_rows.iter().map(|item| item.0).collect::<Vec<_>>();
    let revisions = current_rows.iter().map(|item| item.1).collect::<Vec<_>>();
    let ids = sqlx::query_scalar::<_, i64>(AssertSqlSafe(format!(
        "SELECT current_row.id FROM {qualified_table} current_row \
         JOIN UNNEST($1::BIGINT[], $2::BIGINT[]) AS candidate(id, row_revision) \
           ON candidate.id = current_row.id AND candidate.row_revision = current_row.row_revision \
         WHERE current_row.deleted = FALSE"
    )))
    .bind(&ids)
    .bind(&revisions)
    .fetch_all(pool)
    .await
    .map_err(|error| Status::internal(format!("Current search validation failed: {error}")))?;
    Ok(ids.into_iter().collect())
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
    must: Vec<NormalizedColumnConstraint>,
    children: Vec<NormalizedChildConstraint>,
    limit: Option<usize>,
    offset: usize,
    order: Option<NormalizedSearchOrder>,
    version_scope: SearchVersionScope,
}

#[derive(Debug)]
struct NormalizedSearchOrder {
    column: String,
    direction: SearchOrderDirection,
}

#[derive(Debug)]
struct NormalizedColumnConstraint {
    column: String,
    query: String,
    mode: ConstraintMode,
}

#[derive(Debug)]
struct NormalizedChildConstraint {
    child_table: String,
    link_column: String,
    query: String,
}

fn normalize_constraint_value(query: &str, field_type: &common::field_type::FieldType) -> Result<String, Status> {
    canonical_exact_search_value(query, field_type).map_err(Status::invalid_argument)
}

fn public_search_system_type(column: &str) -> Option<common::field_type::FieldType> {
    match column {
        "id" | "row_revision" => Some(common::field_type::FieldType::BigInt),
        "created_at" => Some(common::field_type::FieldType::Instant(Default::default())),
        _ => None,
    }
}

#[derive(Clone, Debug)]
struct SearchCandidate {
    score: f32,
    row_id: i64,
    row_revision: i64,
    table_name: String,
    row_key: String,
}

impl SearchCandidate {
    fn validation_key(&self) -> (String, Option<i64>) {
        if parse_saved_version_search_row_key(&self.row_key).is_some() {
            (self.row_key.clone(), None)
        } else {
            (self.row_key.clone(), Some(self.row_revision))
        }
    }
}

struct CandidateSegmentFields {
    pg_ids: tantivy::columnar::Column<u64>,
    revisions: tantivy::columnar::Column<u64>,
    saved_version_flags: tantivy::columnar::Column<u64>,
    definition_ids: tantivy::columnar::Column<u64>,
    versions: tantivy::columnar::Column<u64>,
    table_names: tantivy::columnar::StrColumn,
}

fn candidate_segment_fields(
    searcher: &tantivy::Searcher,
    segment_ord: u32,
) -> Result<CandidateSegmentFields, Status> {
    let segment = searcher.segment_reader(segment_ord);
    let fast_fields = segment.fast_fields();
    let u64_column = |field_name: &str| {
        fast_fields.u64(field_name).map_err(|error| {
            Status::internal(format!(
                "Search candidate fast field '{field_name}' failed: {error}"
            ))
        })
    };
    let table_names = fast_fields
        .str(F_TABLE_NAME)
        .map_err(|error| {
            Status::internal(format!(
                "Search candidate fast field '{F_TABLE_NAME}' failed: {error}"
            ))
        })?
        .ok_or_else(|| {
            Status::internal(format!(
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
    })
}

fn search_candidates_from_documents(
    searcher: &tantivy::Searcher,
    documents: Vec<(f32, tantivy::DocAddress)>,
) -> Result<Vec<SearchCandidate>, Status> {
    let mut fields_by_segment = HashMap::new();
    for (_, address) in &documents {
        if !fields_by_segment.contains_key(&address.segment_ord) {
            fields_by_segment.insert(
                address.segment_ord,
                candidate_segment_fields(searcher, address.segment_ord)?,
            );
        }
    }

    let mut candidates = Vec::with_capacity(documents.len());
    for (score, address) in documents {
        let fields = fields_by_segment
            .get(&address.segment_ord)
            .ok_or_else(|| Status::internal("Search candidate segment fields were not loaded"))?;
        let read_u64 = |column: &tantivy::columnar::Column<u64>, field_name: &str| {
            column.first(address.doc_id).ok_or_else(|| {
                Status::internal(format!("Search candidate document has no '{field_name}'"))
            })
        };
        let row_id = i64::try_from(read_u64(&fields.pg_ids, F_PG_ID)?)
            .map_err(|_| Status::internal("Search candidate row id is out of range"))?;
        let row_revision = i64::try_from(read_u64(&fields.revisions, F_ROW_REVISION)?)
            .map_err(|_| Status::internal("Search candidate revision is out of range"))?;
        let is_saved_version = read_u64(&fields.saved_version_flags, F_IS_SAVED_VERSION)? != 0;
        let table_name_ord = fields
            .table_names
            .ords()
            .first(address.doc_id)
            .ok_or_else(|| Status::internal("Search candidate document has no table name"))?;
        let mut table_name = String::new();
        if !fields
            .table_names
            .ord_to_str(table_name_ord, &mut table_name)
            .map_err(|error| {
                Status::internal(format!("Search candidate table name read failed: {error}"))
            })?
        {
            return Err(Status::internal(
                "Search candidate table name dictionary entry is missing",
            ));
        }
        let row_key = if is_saved_version {
            let definition_id =
                i64::try_from(read_u64(&fields.definition_ids, F_TABLE_DEFINITION_ID)?)
                    .map_err(|_| Status::internal("Search candidate table id is out of range"))?;
            let version = i64::try_from(read_u64(&fields.versions, F_VERSION_NUMBER)?)
                .map_err(|_| Status::internal("Search candidate version is out of range"))?;
            common::search::saved_version_search_row_key(definition_id, row_id, version)
        } else {
            search_row_key(&table_name, row_id)
        };
        candidates.push(SearchCandidate {
            score,
            row_id,
            row_revision,
            table_name,
            row_key,
        });
    }
    Ok(candidates)
}

impl NormalizedSearchRequest {
    fn has_input(&self) -> bool {
        !self.free_query.is_empty() || !self.must.is_empty()
            || !self.children.is_empty()
    }
}

fn profile_index(
    cache: &Mutex<HashMap<String, Arc<ProfileIndex>>>,
    profile_name: &str,
    path: &Path,
) -> Result<Arc<ProfileIndex>, Status> {
    let mut cache_guard = cache
        .lock()
        .map_err(|_| Status::internal("Profile index cache lock poisoned"))?;
    if let Some(index) = cache_guard.get(profile_name) {
        return Ok(index.clone());
    }
    let opened = Arc::new(ProfileIndex::open(path)?);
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

fn validate_table_name(value: &str) -> Result<(), Status> {
    if value.is_empty()
        || !value
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '_' | '-'))
        || !value
            .chars()
            .next()
            .is_some_and(|character| character.is_ascii_alphanumeric())
        || !value
            .chars()
            .last()
            .is_some_and(|character| character.is_ascii_alphanumeric())
    {
        return Err(Status::invalid_argument(
            "table_name contains invalid characters",
        ));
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

fn quote_identifier(value: &str) -> String {
    format!("\"{}\"", value.replace('"', "\"\""))
}

fn qualify_profile_table(profile_name: &str, table_name: &str) -> String {
    format!("{}.{}", quote_identifier(profile_name), quote_identifier(table_name))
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

async fn visible_table_name(
    pool: &PgPool,
    profile_name: &str,
    table_name: &str,
) -> Result<Option<String>, Status> {
    sqlx::query_scalar::<_, String>(
        r#"SELECT td.table_name
           FROM table_definitions td
           JOIN schemas s ON td.schema_id = s.id
           WHERE td.canonical_table_name = $2
             AND td.deleted = FALSE
             AND (s.name = $1 OR td.is_global = TRUE)
           ORDER BY td.is_global ASC
           LIMIT 1"#,
    )
    .bind(profile_name)
    .bind(common::alias::canonical_table_name(table_name))
    .fetch_optional(pool)
    .await
    .map_err(|e| Status::internal(format!("Table lookup failed: {}", e)))
}

async fn qualified_visible_table(
    pool: &PgPool,
    profile_name: &str,
    table_name: &str,
) -> Result<String, Status> {
    let resolved = sqlx::query_as::<_, (i64, String, String, Option<serde_json::Value>)>(
        r#"SELECT definition.schema_id, owner.name, definition.table_name, binding.storage
           FROM table_definitions definition
           JOIN schemas owner ON owner.id = definition.schema_id
           LEFT JOIN table_storage_bindings binding ON binding.table_definition_id = definition.id
           WHERE definition.canonical_table_name = $2
             AND definition.deleted = FALSE
             AND (owner.name = $1 OR definition.is_global = TRUE)
           ORDER BY definition.is_global ASC
           LIMIT 1"#,
    )
    .bind(profile_name)
    .bind(common::alias::canonical_table_name(table_name))
    .fetch_optional(pool)
    .await
    .map_err(|error| Status::internal(format!("Table storage lookup failed: {error}")))?
    .ok_or_else(|| Status::not_found(format!("Table '{table_name}' was not found")))?;
    let (schema_id, storage_schema, stored_table_name, storage) = resolved;
    match storage {
        Some(storage) => {
            let storage = serde_json::from_value::<common::catalog_storage::StorageSpec>(storage)
                .map_err(|error| {
                Status::internal(format!("Invalid table storage binding: {error}"))
            })?;
            Ok(storage.read_sql(schema_id))
        }
        None => Ok(qualify_profile_table(&storage_schema, &stored_table_name)),
    }
}

fn normalize_request(req: SearchRequest) -> Result<NormalizedSearchRequest, Status> {
    let profile_name = req.profile_name.trim();
    if profile_name.is_empty() {
        return Err(Status::invalid_argument("profile_name is required"));
    }
    validate_identifier(profile_name, "profile_name")?;

    let table_name = match req.table_name.as_deref().map(str::trim) {
        Some(table_name) if !table_name.is_empty() => {
            validate_table_name(table_name)?;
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

        must.push(NormalizedColumnConstraint {
            column: column.to_string(),
            query: query.to_string(),
            mode: constraint_mode_from_proto(constraint.mode),
        });
    }

    let has_linked = !req.linked.is_empty();
    for constraint in req.linked {
        let link_column = constraint.link_column.trim();
        validate_search_column(link_column)?;
        let query = constraint.query.trim();
        if query.is_empty() {
            return Err(Status::invalid_argument("linked.query must not be empty"));
        }
        must.push(NormalizedColumnConstraint {
            mode: ConstraintMode::Fuzzy,
            column: link_column.to_string(),
            query: query.to_string(),
        });
    }
    let mut children = Vec::new();
    for constraint in req.children {
        let child_table = constraint.child_table.trim();
        validate_table_name(child_table)?;
        let link_column = constraint.link_column.trim();
        validate_search_column(link_column)?;
        let query = constraint.query.trim();
        if query.is_empty() {
            return Err(Status::invalid_argument("children.query must not be empty"));
        }
        children.push(NormalizedChildConstraint {
            child_table: child_table.to_string(),
            link_column: link_column.to_string(),
            query: query.to_string(),
        });
    }
    if (has_linked || !children.is_empty()) && table_name.is_none() {
        return Err(Status::invalid_argument("table_name is required for related constraints"));
    }

    let limit = req
        .limit
        .map(|value| (value as usize).min(HARD_RESULT_LIMIT));
    let offset = req.offset.unwrap_or_default() as usize;
    let order = req
        .order
        .map(|order| {
            let column = order.column.trim();
            if column.is_empty() {
                return Err(Status::invalid_argument("order.column must not be empty"));
            }
            validate_search_column(column)?;
            let direction = SearchOrderDirection::try_from(order.direction)
                .map_err(|_| Status::invalid_argument("order.direction must be ASC or DESC"))?;
            if direction == SearchOrderDirection::Unspecified {
                return Err(Status::invalid_argument(
                    "order.direction must be ASC or DESC",
                ));
            }
            Ok(NormalizedSearchOrder {
                column: column.to_string(),
                direction,
            })
        })
        .transpose()?;

    let version_scope = SearchVersionScope::try_from(req.version_scope)
        .map_err(|_| Status::invalid_argument("version_scope is invalid"))?;

    if order.is_some() && table_name.is_none() {
        return Err(Status::invalid_argument(
            "table_name is required when order is specified",
        ));
    }
    if order.is_some() && version_scope != SearchVersionScope::Current {
        return Err(Status::invalid_argument(
            "ordering saved-version search results is not supported",
        ));
    }

    Ok(NormalizedSearchRequest {
        profile_name: profile_name.to_string(),
        table_name,
        free_query,
        must,
        children,
        limit,
        offset,
        order,
        version_scope,
    })
}

fn constraint_mode_from_proto(raw_mode: i32) -> ConstraintMode {
    match raw_mode {
        2 => ConstraintMode::Exact,
        _ => ConstraintMode::Fuzzy,
    }
}

async fn resolve_constraints(
    pool: &PgPool,
    profile_name: &str,
    table_filter: Option<&str>,
    must: &[NormalizedColumnConstraint],
) -> Result<Vec<SearchConstraint>, Status> {
    let mut resolved = Vec::with_capacity(must.len());
    for constraint in must {
        let targets = resolve_constraint_targets(
            pool,
            profile_name,
            table_filter,
            &constraint.column,
            &constraint.query,
            constraint.mode,
        )
        .await?;

        resolved.push(SearchConstraint {
            targets,
            mode: constraint.mode,
        });
    }
    Ok(resolved)
}

async fn resolve_constraint_targets(
    pool: &PgPool,
    profile_name: &str,
    table_filter: Option<&str>,
    column: &str,
    query: &str,
    mode: ConstraintMode,
) -> Result<Vec<SearchConstraintTarget>, Status> {
    let rows = if let Some(table_name) = table_filter {
        sqlx::query(
            r#"
            SELECT td.table_name, tdc.display_name, tdc.physical_name, tdc.field_type,
                   ARRAY(SELECT row_id FROM table_row_waiting
                         WHERE table_definition_id = td.id AND target_column = tdc.physical_name) AS waiting
            FROM schemas s
            JOIN table_definitions td ON td.schema_id = s.id
            JOIN table_definition_columns tdc ON tdc.table_definition_id = td.id
            WHERE td.id = (
                SELECT visible.id
                FROM table_definitions visible
                JOIN schemas owner ON owner.id = visible.schema_id
                WHERE visible.table_name = $2
                  AND visible.deleted = FALSE
                  AND (owner.name = $1 OR visible.is_global = TRUE)
                ORDER BY visible.is_global ASC
                LIMIT 1
            )
              AND tdc.child_link_column_id IS NULL
            "#,
        )
        .bind(profile_name)
        .bind(table_name)
        .fetch_all(pool)
        .await
    } else {
        sqlx::query(
            r#"
            SELECT td.table_name, tdc.display_name, tdc.physical_name, tdc.field_type,
                   ARRAY(SELECT row_id FROM table_row_waiting
                         WHERE table_definition_id = td.id AND target_column = tdc.physical_name) AS waiting
            FROM schemas s
            JOIN table_definitions td ON td.schema_id = s.id
            JOIN table_definition_columns tdc ON tdc.table_definition_id = td.id
            WHERE (s.name = $1 OR td.is_global = TRUE)
              AND td.deleted = FALSE
              AND tdc.child_link_column_id IS NULL
            "#,
        )
        .bind(profile_name)
        .fetch_all(pool)
        .await
    }
    .map_err(|e| Status::internal(format!("Column mapping lookup failed: {}", e)))?;

    let requested_key = canonical_alias(column);
    let mut matching_rows = Vec::new();
    for row in rows {
        let display_name: String = row
            .try_get("display_name")
            .map_err(|e| Status::internal(format!("Column mapping alias read failed: {e}")))?;
        if canonical_alias(&display_name) == requested_key {
            matching_rows.push(row);
        }
    }

    let rows = if matching_rows.is_empty() {
        let Some(field_type) = public_search_system_type(&requested_key) else {
            return Err(Status::invalid_argument(format!(
                "Column alias '{}' was not found{}",
                column,
                table_filter
                    .map(|table_name| format!(" in table '{}'", table_name))
                    .unwrap_or_default()
            )));
        };
        let table_names = if let Some(table_name) = table_filter {
            vec![table_name.to_string()]
        } else {
            sqlx::query_scalar::<_, String>(
                r#"SELECT DISTINCT definition.table_name
                   FROM table_definitions definition
                   JOIN schemas owner ON owner.id = definition.schema_id
                   WHERE definition.deleted = FALSE
                     AND (owner.name = $1 OR definition.is_global = TRUE)"#,
            )
            .bind(profile_name)
            .fetch_all(pool)
            .await
            .map_err(|error| {
                Status::internal(format!("System-column search table lookup failed: {error}"))
            })?
        };
        let query = if mode == ConstraintMode::Exact {
            normalize_constraint_value(query, &field_type)?
        } else {
            canonical_fuzzy_search_value(query, &field_type)
        };
        return Ok(table_names
            .into_iter()
            .map(|table_name| SearchConstraintTarget {
                table_name: table_filter.is_none().then_some(table_name),
                column: requested_key.clone(),
                query: query.clone(),
                waiting: Vec::new(),
            })
            .collect());
    } else {
        matching_rows
    };

    let mut seen = HashSet::new();
    let mut targets = Vec::new();
    for row in rows {
        let table_name: String = row
            .try_get("table_name")
            .map_err(|e| Status::internal(format!("Column mapping table read failed: {}", e)))?;
        let physical_name: String = row
            .try_get("physical_name")
            .map_err(|e| Status::internal(format!("Column mapping physical read failed: {}", e)))?;
        let field_type: String = row
            .try_get("field_type")
            .map_err(|e| Status::internal(format!("Column mapping type read failed: {e}")))?;
        let field_type: common::field_type::FieldType = field_type.parse().map_err(|error| Status::internal(format!("Invalid stored field type: {error}")))?;
        let field_type = if matches!(field_type, common::field_type::FieldType::Link(_)) {
            common::field_type::FieldType::Text
        } else { field_type };
        let key = (table_name.clone(), physical_name.clone());
        if seen.insert(key) {
            targets.push(SearchConstraintTarget {
                table_name: if table_filter.is_some() {
                    None
                } else {
                    Some(table_name)
                },
                column: physical_name,
                query: if mode == ConstraintMode::Exact {
                    normalize_constraint_value(query, &field_type)?
                } else {
                    canonical_fuzzy_search_value(query, &field_type)
                },
                waiting: row.try_get("waiting")
                    .map_err(|e| Status::internal(format!("Waiting row read failed: {e}")))?,
            });
        }
    }

    Ok(targets)
}

async fn table_physical_to_display_map(
    pool: &PgPool,
    profile_name: &str,
    table_name: &str,
) -> Result<HashMap<String, String>, Status> {
    let rows = sqlx::query(
        r#"
        SELECT tdc.physical_name, tdc.display_name
        FROM schemas s
        JOIN table_definitions td ON td.schema_id = s.id
        JOIN table_definition_columns tdc ON tdc.table_definition_id = td.id
        WHERE td.id = (
            SELECT visible.id
            FROM table_definitions visible
            JOIN schemas owner ON owner.id = visible.schema_id
            WHERE visible.table_name = $2
              AND visible.deleted = FALSE
              AND (owner.name = $1 OR visible.is_global = TRUE)
            ORDER BY visible.is_global ASC
            LIMIT 1
        )
          AND tdc.child_link_column_id IS NULL
        "#,
    )
    .bind(profile_name)
    .bind(table_name)
    .fetch_all(pool)
    .await
    .map_err(|e| Status::internal(format!("Column mapping lookup failed: {}", e)))?;

    let mut mapping = HashMap::with_capacity(rows.len());
    for row in rows {
        let physical_name: String = row
            .try_get("physical_name")
            .map_err(|e| Status::internal(format!("Column mapping physical read failed: {}", e)))?;
        let display_name: String = row
            .try_get("display_name")
            .map_err(|e| Status::internal(format!("Column mapping display read failed: {}", e)))?;
        mapping.insert(physical_name, display_name);
    }
    Ok(mapping)
}

async fn table_row_display_columns(
    pool: &PgPool,
    profile_name: &str,
    table_name: &str,
) -> Result<Vec<String>, Status> {
    sqlx::query_scalar(
        r#"
        SELECT td.row_display_columns
        FROM schemas s
        JOIN table_definitions td ON td.schema_id = s.id
        WHERE td.id = (
            SELECT visible.id
            FROM table_definitions visible
            JOIN schemas owner ON owner.id = visible.schema_id
            WHERE visible.table_name = $2
              AND visible.deleted = FALSE
              AND (owner.name = $1 OR visible.is_global = TRUE)
            ORDER BY visible.is_global ASC
            LIMIT 1
        )
        "#,
    )
    .bind(profile_name)
    .bind(table_name)
    .fetch_one(pool)
    .await
    .map_err(|e| Status::internal(format!("Row display columns lookup failed: {}", e)))
}

enum ResolvedOrderColumn {
    Position,
    Column(String),
}

fn order_direction_sql(direction: SearchOrderDirection) -> &'static str {
    match direction {
        SearchOrderDirection::Asc => "ASC",
        SearchOrderDirection::Desc => "DESC",
        SearchOrderDirection::Unspecified => unreachable!("order direction is normalized"),
    }
}

async fn resolve_order_column(
    pool: &PgPool,
    profile_name: &str,
    table_name: &str,
    requested_column: &str,
) -> Result<ResolvedOrderColumn, Status> {
    let requested_key = canonical_alias(requested_column);
    if requested_key == "position" {
        return Ok(ResolvedOrderColumn::Position);
    }

    // Sorting by "the display column" means the first one: it is the part
    // callers read left to right. A table with none sorts by id instead.
    let requested_column = if requested_key == "row_display_columns" {
        table_row_display_columns(pool, profile_name, table_name)
            .await?
            .into_iter()
            .next()
            .unwrap_or_else(|| "id".to_string())
    } else {
        requested_column.to_string()
    };
    let requested_key = canonical_alias(&requested_column);
    let physical_to_display = table_physical_to_display_map(pool, profile_name, table_name).await?;
    let physical_column = physical_to_display
        .iter()
        .find(|(_, display)| canonical_alias(display) == requested_key)
        .map(|(physical, _)| physical.clone())
        .or_else(|| {
            (is_system_column(&requested_key)
                && !is_internal_column(&requested_key)
                && requested_key != common::system_column::ACCOUNT_REFERENCE_COLUMN
                && !physical_to_display.contains_key(&requested_key))
            .then(|| requested_key.clone())
        })
        .ok_or_else(|| {
            Status::invalid_argument(format!(
                "Column alias '{}' was not found in table '{}.{}'",
                requested_column, profile_name, table_name
            ))
        })?;

    Ok(ResolvedOrderColumn::Column(physical_column))
}

fn order_clause(column: &ResolvedOrderColumn, direction: SearchOrderDirection) -> String {
    let direction = order_direction_sql(direction);
    match column {
        ResolvedOrderColumn::Position => {
            format!("picker_position {}", direction)
        }
        ResolvedOrderColumn::Column(column) => {
            let quoted_column = format!("\"{}\"", column.replace('"', "\"\""));
            format!("{} {} NULLS LAST, id ASC", quoted_column, direction)
        }
    }
}

fn ranked_order_clause(column: &ResolvedOrderColumn, direction: SearchOrderDirection) -> String {
    let direction = order_direction_sql(direction);
    match column {
        ResolvedOrderColumn::Position => {
            format!(
                "candidate.candidate_group DESC, positioned.picker_position {}",
                direction
            )
        }
        ResolvedOrderColumn::Column(column) => {
            let quoted_column = format!("\"{}\"", column.replace('"', "\"\""));
            format!(
                "candidate.candidate_group DESC, positioned.{} {} NULLS LAST, positioned.id ASC",
                quoted_column, direction
            )
        }
    }
}

fn relevance_group(score: f32, best_score: f32) -> i32 {
    if best_score <= 0.0 || !best_score.is_finite() || !score.is_finite() {
        return 0;
    }

    ((score.max(0.0) / best_score / SEARCH_SCORE_GROUP_WIDTH).floor() as i32).clamp(0, 3)
}

async fn fetch_ordered_rows(
    pool: &PgPool,
    profile_name: &str,
    table_name: &str,
    order: Option<&NormalizedSearchOrder>,
    limit: usize,
    offset: usize,
) -> Result<Vec<FoundRow>, Status> {
    let (resolved_order, direction) = match order {
        Some(order) => (
            resolve_order_column(pool, profile_name, table_name, &order.column).await?,
            order.direction,
        ),
        None => (ResolvedOrderColumn::Position, SearchOrderDirection::Desc),
    };
    let qualified_table = qualified_visible_table(pool, profile_name, table_name).await?;
    let sql = format!(
        "WITH positioned AS (\
            SELECT t.*, ROW_NUMBER() OVER (ORDER BY id ASC) AS picker_position \
            FROM {} t WHERE deleted = FALSE\
        ) \
        SELECT id, version, picker_position \
        FROM positioned ORDER BY {} LIMIT $1 OFFSET $2",
        qualified_table,
        order_clause(&resolved_order, direction),
    );

    let rows = sqlx::query(AssertSqlSafe(sql))
        .bind(limit as i64)
        .bind(offset as i64)
        .fetch_all(pool)
        .await
        .map_err(|e| Status::internal(format!("DB query for default results failed: {}", e)))?;

    rows.into_iter()
        .map(|row| -> Result<FoundRow, Status> {
            let id: i64 = row
                .try_get("id")
                .map_err(|error| Status::internal(format!("Search id read failed: {}", error)))?;
            let version: i64 = row.try_get("version").map_err(|error| {
                Status::internal(format!("Search version read failed: {}", error))
            })?;
            let position: i64 = row.try_get("picker_position").map_err(|error| {
                Status::internal(format!("Search position read failed: {}", error))
            })?;
            Ok(FoundRow {
                table_name: table_name.to_string(),
                id,
                version,
                score: 0.0,
                position: u64::try_from(position).ok(),
                is_saved_version: false,
            })
        })
        .collect()
}

async fn validate_search_candidates(
    pool: &PgPool,
    profile_name: &str,
    candidates: &[SearchCandidate],
) -> Result<HashSet<(String, Option<i64>)>, Status> {
    let mut valid_keys = HashSet::new();
    let mut current_by_table: HashMap<&str, Vec<(i64, i64)>> = HashMap::new();
    let mut saved_versions_by_table: HashMap<&str, Vec<(i64, i64, i64)>> = HashMap::new();

    for candidate in candidates {
        if let Some(saved_version) = parse_saved_version_search_row_key(&candidate.row_key) {
            saved_versions_by_table
                .entry(&candidate.table_name)
                .or_default()
                .push(saved_version);
        } else {
            current_by_table
                .entry(&candidate.table_name)
                .or_default()
                .push((candidate.row_id, candidate.row_revision));
        }
    }

    for (table_name, rows) in current_by_table {
        let qualified_table = qualified_visible_table(pool, profile_name, table_name).await?;
        let ids = rows.iter().map(|item| item.0).collect::<Vec<_>>();
        let revisions = rows.iter().map(|item| item.1).collect::<Vec<_>>();
        let sql = format!(
            "SELECT candidate.id, candidate.row_revision \
             FROM UNNEST($1::BIGINT[], $2::BIGINT[]) \
                 AS candidate(id, row_revision) \
             JOIN {qualified_table} current_row \
               ON current_row.id = candidate.id \
              AND current_row.row_revision = candidate.row_revision \
             WHERE current_row.deleted = FALSE"
        );
        let valid_rows = sqlx::query(AssertSqlSafe(sql))
            .bind(&ids)
            .bind(&revisions)
            .fetch_all(pool)
            .await
            .map_err(|error| {
                Status::internal(format!(
                    "Current search candidate validation failed: {error}"
                ))
            })?;
        for row in valid_rows {
            let row_id: i64 = row.try_get("id").map_err(|error| {
                Status::internal(format!("Current search id read failed: {error}"))
            })?;
            let revision: i64 = row.try_get("row_revision").map_err(|error| {
                Status::internal(format!("Current search revision read failed: {error}"))
            })?;
            valid_keys.insert((search_row_key(table_name, row_id), Some(revision)));
        }
    }

    for (table_name, saved_versions) in saved_versions_by_table {
        let definition_ids = saved_versions.iter().map(|item| item.0).collect::<Vec<_>>();
        let row_ids = saved_versions.iter().map(|item| item.1).collect::<Vec<_>>();
        let versions = saved_versions.iter().map(|item| item.2).collect::<Vec<_>>();
        let rows = sqlx::query(
            r#"SELECT version.table_definition_id, version.source_row_id,
                      version.version_number
               FROM UNNEST($1::BIGINT[], $2::BIGINT[], $3::BIGINT[])
                    AS requested(table_definition_id, source_row_id, version_number)
               JOIN table_row_versions version
                 ON version.table_definition_id = requested.table_definition_id
                AND version.source_row_id = requested.source_row_id
                AND version.version_number = requested.version_number
               JOIN table_definitions definition ON definition.id = version.table_definition_id
               JOIN schemas owner ON owner.id = definition.schema_id
               WHERE definition.table_name = $4
                 AND definition.deleted = FALSE
                 AND (owner.name = $5 OR definition.is_global = TRUE)"#,
        )
        .bind(&definition_ids)
        .bind(&row_ids)
        .bind(&versions)
        .bind(table_name)
        .bind(profile_name)
        .fetch_all(pool)
        .await
        .map_err(|error| {
            Status::internal(format!(
                "Saved-version search candidate validation failed: {error}"
            ))
        })?;
        for row in rows {
            let definition_id: i64 = row.try_get("table_definition_id").map_err(|error| {
                Status::internal(format!("Saved-version table id read failed: {error}"))
            })?;
            let row_id: i64 = row.try_get("source_row_id").map_err(|error| {
                Status::internal(format!("Saved-version row id read failed: {error}"))
            })?;
            let version: i64 = row.try_get("version_number").map_err(|error| {
                Status::internal(format!("Saved version number read failed: {error}"))
            })?;
            valid_keys.insert((
                common::search::saved_version_search_row_key(definition_id, row_id, version),
                None,
            ));
        }
    }

    Ok(valid_keys)
}

async fn run_search(
    pool: &PgPool,
    profile: &ProfileIndex,
    profile_name: &str,
    table_filter: Option<&str>,
    free_query: &str,
    must: &[SearchConstraint],
    limit: usize,
    offset: usize,
    order: Option<&NormalizedSearchOrder>,
    version_scope: SearchVersionScope,
    allowed_ids: Option<&HashSet<i64>>,
) -> Result<Vec<FoundRow>, Status> {
    let master_query = build_master_query(
        &profile.index,
        &profile.fields,
        free_query,
        must,
        table_filter,
        version_scope,
        allowed_ids,
    )?;

    let searcher = profile.reader.searcher();
    let num_docs = searcher.num_docs() as usize;
    if num_docs == 0 {
        return Ok(Vec::new());
    }

    let requested_candidates = offset.saturating_add(limit).max(1);
    let mut window_limit = if order.is_some() {
        num_docs
    } else {
        requested_candidates.min(num_docs)
    };
    let candidates = loop {
        let top_docs = searcher
            .search(
                &*master_query,
                &TopDocs::with_limit(window_limit).order_by_score(),
            )
            .map_err(|e| Status::internal(format!("Search failed: {}", e)))?;
        if top_docs.is_empty() {
            return Ok(Vec::new());
        }

        let collected_docs = top_docs.len();
        let best_score = top_docs
            .first()
            .map(|(score, _)| *score)
            .unwrap_or_default();
        let score_floor = if best_score > 0.0 {
            best_score * relative_floor(must)
        } else {
            0.0
        };
        let reached_score_floor = top_docs
            .last()
            .is_some_and(|(score, _)| *score < score_floor);
        let eligible_docs = top_docs
            .into_iter()
            .filter(|(score, _)| *score >= score_floor)
            .collect::<Vec<_>>();
        let candidates = search_candidates_from_documents(&searcher, eligible_docs)?;

        if order.is_some() {
            break candidates;
        }
        let valid_keys = validate_search_candidates(pool, profile_name, &candidates).await?;
        let valid_count = candidates
            .iter()
            .filter(|candidate| valid_keys.contains(&candidate.validation_key()))
            .count();
        if valid_count >= requested_candidates
            || window_limit == num_docs
            || reached_score_floor
            || collected_docs < window_limit
        {
            break candidates
                .into_iter()
                .filter(|candidate| valid_keys.contains(&candidate.validation_key()))
                .skip(offset)
                .take(limit)
                .collect();
        }
        window_limit = window_limit.saturating_mul(2).min(num_docs);
    };

    if candidates.is_empty() {
        return Ok(Vec::new());
    }

    if let Some(order) = order {
        let table_name = table_filter.expect("ordered searches require a normalized table filter");
        return fetch_ordered_candidate_rows(
            pool,
            profile_name,
            table_name,
            &candidates,
            order,
            limit,
            offset,
        )
        .await;
    }

    // A current row is found at the version it has now; it must still be the
    // revision the index matched, or it changed since and is left out.
    let mut rows_by_table: HashMap<String, Vec<(i64, i64)>> = HashMap::new();
    for candidate in &candidates {
        if parse_saved_version_search_row_key(&candidate.row_key).is_some() {
            continue;
        }
        rows_by_table
            .entry(candidate.table_name.clone())
            .or_default()
            .push((candidate.row_id, candidate.row_revision));
    }

    let mut current_versions: HashMap<String, i64> = HashMap::new();
    for (table_name, candidate_rows) in rows_by_table {
        validate_identifier(&table_name, "table_name")?;
        let qualified_table = qualified_visible_table(pool, profile_name, &table_name).await?;
        let ids = candidate_rows.iter().map(|item| item.0).collect::<Vec<_>>();
        let revisions = candidate_rows.iter().map(|item| item.1).collect::<Vec<_>>();
        let sql = format!(
            "SELECT current_row.id, current_row.version \
             FROM UNNEST($1::BIGINT[], $2::BIGINT[]) AS candidate(id, row_revision) \
             JOIN {qualified_table} current_row \
               ON current_row.id = candidate.id \
              AND current_row.row_revision = candidate.row_revision \
             WHERE current_row.deleted = FALSE"
        );
        let rows = sqlx::query(AssertSqlSafe(sql))
            .bind(&ids)
            .bind(&revisions)
            .fetch_all(pool)
            .await
            .map_err(|e| Status::internal(format!("Database query failed: {}", e)))?;
        for row in rows {
            let id: i64 = row
                .try_get("id")
                .map_err(|error| Status::internal(format!("Search id read failed: {error}")))?;
            let version: i64 = row.try_get("version").map_err(|error| {
                Status::internal(format!("Search version read failed: {error}"))
            })?;
            current_versions.insert(search_row_key(&table_name, id), version);
        }
    }

    let found = candidates
        .into_iter()
        .filter_map(|candidate| {
            let (version, is_saved_version) =
                match parse_saved_version_search_row_key(&candidate.row_key) {
                    Some((_, _, version)) => (version, true),
                    None => (*current_versions.get(&candidate.row_key)?, false),
                };
            Some(FoundRow {
                table_name: candidate.table_name,
                id: candidate.row_id,
                version,
                score: candidate.score,
                position: None,
                is_saved_version,
            })
        })
        .collect::<Vec<_>>();
    Ok(found)
}

async fn fetch_ordered_candidate_rows(
    pool: &PgPool,
    profile_name: &str,
    table_name: &str,
    candidates: &[SearchCandidate],
    order: &NormalizedSearchOrder,
    limit: usize,
    offset: usize,
) -> Result<Vec<FoundRow>, Status> {
    let resolved_order =
        resolve_order_column(pool, profile_name, table_name, &order.column).await?;
    let qualified_table = qualified_visible_table(pool, profile_name, table_name).await?;
    let sql = format!(
        "WITH positioned AS (\
            SELECT t.*, ROW_NUMBER() OVER (ORDER BY id ASC) AS picker_position \
            FROM {} t WHERE deleted = FALSE\
        ) \
        SELECT positioned.id, positioned.version, \
            picker_position, candidate_score \
        FROM positioned \
        JOIN UNNEST($1::BIGINT[], $2::BIGINT[], $3::REAL[], $4::INTEGER[]) \
            AS candidate(candidate_id, candidate_revision, candidate_score, candidate_group) \
            ON candidate_id = positioned.id \
           AND candidate_revision = positioned.row_revision \
        ORDER BY {} LIMIT $5 OFFSET $6",
        qualified_table,
        ranked_order_clause(&resolved_order, order.direction),
    );
    let ids = candidates
        .iter()
        .map(|candidate| candidate.row_id)
        .collect::<Vec<_>>();
    let scores = candidates
        .iter()
        .map(|candidate| candidate.score)
        .collect::<Vec<_>>();
    let revisions = candidates
        .iter()
        .map(|candidate| candidate.row_revision)
        .collect::<Vec<_>>();
    let best_score = scores
        .iter()
        .copied()
        .max_by(f32::total_cmp)
        .unwrap_or_default();
    let groups = scores
        .iter()
        .map(|score| relevance_group(*score, best_score))
        .collect::<Vec<_>>();
    let rows = sqlx::query(AssertSqlSafe(sql))
        .bind(&ids)
        .bind(&revisions)
        .bind(&scores)
        .bind(&groups)
        .bind(limit as i64)
        .bind(offset as i64)
        .fetch_all(pool)
        .await
        .map_err(|e| Status::internal(format!("Ordered search query failed: {}", e)))?;

    rows.into_iter()
        .map(|row| -> Result<FoundRow, Status> {
            let id: i64 = row
                .try_get("id")
                .map_err(|error| Status::internal(format!("Search id read failed: {}", error)))?;
            let version: i64 = row.try_get("version").map_err(|error| {
                Status::internal(format!("Search version read failed: {}", error))
            })?;
            let position: i64 = row.try_get("picker_position").map_err(|error| {
                Status::internal(format!("Search position read failed: {}", error))
            })?;
            let score: f32 = row.try_get("candidate_score").map_err(|error| {
                Status::internal(format!("Search score read failed: {}", error))
            })?;
            Ok(FoundRow {
                table_name: table_name.to_string(),
                id,
                version,
                score,
                position: u64::try_from(position).ok(),
                is_saved_version: false,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use common::proto::kompress::search::{SearchOrder, SearchOrderDirection};
    use common::search::create_search_schema;
    use tantivy::query::AllQuery;

    fn request(order: Option<SearchOrder>, table: Option<&str>) -> SearchRequest {
        SearchRequest {
            profile_name: "test_profile".to_string(),
            table_name: table.map(str::to_string),
            order,
            ..Default::default()
        }
    }

    #[test]
    fn related_constraints_normalize_and_require_nonempty_fields_and_table() {
        use common::proto::kompress::search::{ChildConstraint, LinkedConstraint};

        let mut req = request(None, Some("invoices"));
        req.linked.push(LinkedConstraint {
            link_column: " customer ".to_string(),
            query: " Alice ".to_string(),
        });
        req.children.push(ChildConstraint {
            child_table: " lines ".to_string(),
            link_column: " invoice ".to_string(),
            query: " widget ".to_string(),
        });
        let normalized = normalize_request(req.clone()).unwrap();
        assert!(normalized.has_input());
        assert_eq!(normalized.must[0].column, "customer");
        assert_eq!(normalized.must[0].query, "Alice");
        assert_eq!(normalized.children[0].child_table, "lines");
        assert_eq!(normalized.children[0].link_column, "invoice");
        assert_eq!(normalized.children[0].query, "widget");

        for field in 0..7 {
            let mut invalid = req.clone();
            match field {
                0 => invalid.linked[0].link_column = " ".to_string(),
                1 => invalid.linked[0].query = " ".to_string(),
                2 => invalid.children[0].child_table = " ".to_string(),
                3 => invalid.children[0].link_column = " ".to_string(),
                4 => invalid.children[0].query = " ".to_string(),
                5 => { invalid.table_name = None; invalid.children.clear(); }
                _ => { invalid.table_name = None; invalid.linked.clear(); }
            }
            assert_eq!(normalize_request(invalid).unwrap_err().code(), tonic::Code::InvalidArgument);
        }
    }

    #[test]
    fn related_constraints_intersect_independent_row_sets() {
        let mut allowed = None;
        intersect_allowed_ids(&mut allowed, HashSet::from([1, 2, 3]));
        intersect_allowed_ids(&mut allowed, HashSet::from([2, 3, 4]));
        assert_eq!(allowed, Some(HashSet::from([2, 3])));
        intersect_allowed_ids(&mut allowed, HashSet::from([5]));
        assert_eq!(allowed, Some(HashSet::new()));
        intersect_allowed_ids(&mut allowed, HashSet::from([2]));
        assert_eq!(allowed, Some(HashSet::new()));
    }

    #[test]
    fn count_collector_returns_zero_documents_for_an_empty_index() {
        let schema = create_search_schema();
        let index = Index::create_in_ram(schema.clone());
        let profile = ProfileIndex {
            reader: index.reader().expect("empty reader should open"),
            fields: SchemaFields::from(&schema).expect("search schema should match"),
            index,
        };

        assert_eq!(
            top_documents_for_count(&profile.reader.searcher(), &AllQuery)
                .expect("empty count should not construct a zero-limit collector")
                .len(),
            0,
        );
    }

    #[test]
    fn normalizes_typed_column_order() {
        let normalized = normalize_request(request(
            Some(SearchOrder {
                column: "created_at".to_string(),
                direction: SearchOrderDirection::Desc as i32,
            }),
            Some("invoice"),
        ))
        .unwrap();
        let order = normalized.order.unwrap();

        assert_eq!(order.column, "created_at");
        assert_eq!(order.direction, SearchOrderDirection::Desc);
    }

    #[test]
    fn ordered_request_requires_a_table() {
        let result = normalize_request(request(
            Some(SearchOrder {
                column: "position".to_string(),
                direction: SearchOrderDirection::Desc as i32,
            }),
            None,
        ));

        assert!(result.is_err());
    }

    #[test]
    fn column_order_has_stable_id_tie_breaker() {
        assert_eq!(
            order_clause(
                &ResolvedOrderColumn::Column("1".to_string()),
                SearchOrderDirection::Asc,
            ),
            "\"1\" ASC NULLS LAST, id ASC"
        );
    }

    #[test]
    fn ranked_order_preserves_relevance_before_column_order() {
        assert_eq!(
            ranked_order_clause(
                &ResolvedOrderColumn::Column("created_at".to_string()),
                SearchOrderDirection::Desc,
            ),
            "candidate.candidate_group DESC, positioned.\"created_at\" DESC NULLS LAST, positioned.id ASC"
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
