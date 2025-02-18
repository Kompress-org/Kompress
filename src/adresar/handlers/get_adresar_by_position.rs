// src/adresar/handlers/get_by_position.rs
use tonic::{Status};
use sqlx::PgPool;
use crate::proto::multieko2::{PositionRequest, AdresarResponse, GetAdresarRequest};
use super::get_adresar;

pub async fn get_adresar_by_position(
    db_pool: &PgPool,
    request: PositionRequest,
) -> Result<AdresarResponse, Status> {
    if request.position < 1 {
        return Err(Status::invalid_argument("Position must be at least 1"));
    }
    let offset = request.position - 1;

    let id: i64 = sqlx::query_scalar!(
        "SELECT id FROM adresar ORDER BY id ASC OFFSET $1 LIMIT 1",
        offset
    )
    .fetch_optional(db_pool)
    .await
    .map_err(|e| Status::internal(e.to_string()))?
    .ok_or_else(|| Status::not_found("Position out of bounds"))?;

    get_adresar(db_pool, GetAdresarRequest { id }).await
}
