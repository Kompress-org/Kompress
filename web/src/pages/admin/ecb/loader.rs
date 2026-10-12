//! Two calls: the caller's authorization, and the pipeline status itself.
//!
//! The status RPC is authorized server-side against the whole ECB object, so
//! the check here is only about whether to draw the page at all — the backend
//! is still the authority, and a caller who slips past this gets a
//! `PermissionDenied` from it rather than data.

use axum::http::HeaderMap;

use crate::{
    AppState, auth::GetAuthorizationRequest, ecb::GetEcbPipelineStatusRequest,
    services::authenticated_request,
};

use super::state::{EcbPageState, ImportBatchView, LoadError};

/// How many attempts the table shows. Enough to cover a fortnight of daily
/// runs plus the retries a bad day produces.
const BATCH_LIMIT: i32 = 25;

pub(crate) async fn load_ecb_page(
    state: AppState,
    headers: &HeaderMap,
) -> Result<EcbPageState, LoadError> {
    let authorization_request = authenticated_request(headers, GetAuthorizationRequest {})
        .map_err(|_| LoadError::Unauthenticated)?;
    let mut auth = state.auth;
    let authorization = auth
        .get_authorization(authorization_request)
        .await
        .map_err(|error| match error.code() {
            tonic::Code::Unauthenticated => LoadError::Unauthenticated,
            tonic::Code::PermissionDenied => LoadError::Forbidden,
            _ => LoadError::Backend(error.message().to_string()),
        })?
        .into_inner();

    if !crate::authz::can_read_exchange_rates(&authorization) {
        return Err(LoadError::Forbidden);
    }

    let mut ecb = state.ecb;
    let status = ecb
        .get_ecb_pipeline_status(
            authenticated_request(
                headers,
                GetEcbPipelineStatusRequest {
                    batch_limit: BATCH_LIMIT,
                },
            )
            .map_err(|_| LoadError::Unauthenticated)?,
        )
        .await
        .map_err(|error| match error.code() {
            tonic::Code::Unauthenticated => LoadError::Unauthenticated,
            tonic::Code::PermissionDenied => LoadError::Forbidden,
            _ => LoadError::Backend(error.message().to_string()),
        })?
        .into_inner();

    Ok(EcbPageState {
        nav: crate::ui::Nav::from_authorization(headers, "ecb", &authorization),
        verified_through_date: status.verified_through_date,
        healthy: status.healthy,
        days_behind: status.days_behind,
        import_running: status.import_running,
        next_import_at: status.next_import_at,
        covered_currencies: status.covered_currencies,
        transactions_postable_through: status.transactions_postable_through,
        statements_postable_through: status.statements_postable_through,
        batches: status
            .batches
            .into_iter()
            .map(|batch| {
                Ok(ImportBatchView {
                    batch_id: batch.batch_id,
                    status: match crate::ecb::ImportBatchStatus::try_from(batch.status) {
                        Ok(
                            status @ (crate::ecb::ImportBatchStatus::Running
                            | crate::ecb::ImportBatchStatus::Succeeded
                            | crate::ecb::ImportBatchStatus::Failed),
                        ) => status,
                        _ => {
                            return Err(LoadError::Backend(format!(
                                "Invalid import batch status: {}",
                                batch.status
                            )));
                        }
                    },
                    requested_from: batch.requested_from,
                    requested_through: batch.requested_through,
                    endpoint: batch.endpoint,
                    started_at: batch.started_at,
                    completed_at: batch.completed_at,
                    verified_through_date: batch.verified_through_date,
                    observation_count: batch.observation_count,
                    inserted_observation_count: batch.inserted_observation_count,
                    error_message: batch.error_message,
                })
            })
            .collect::<Result<Vec<_>, LoadError>>()?,
    })
}
