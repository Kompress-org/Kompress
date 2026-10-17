//! HTTP handlers for the provider-neutral exchange-rate administration workspace.

use axum::{
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    response::{Html, IntoResponse, Redirect, Response},
};
use axum_extra::extract::Form;
use prost_types::{Value, value::Kind};
use std::collections::HashMap;

use crate::{
    AppState,
    definitions::{
        exchange_rates::ListConversionEvidenceRequest, tables_data::PostTableDataRequest,
    },
    services::{authenticated_request, reject_cross_site},
};

/// Profile table holding one row per foreign currency and rate source.
const CURRENCY_SOURCES_TABLE: &str = "currency_rate_sources";

use super::{
    state::LoadError,
    workspace_loader::load_workspace,
    workspace_state::{
        ConfigurationForm, EvidenceForm, EvidenceView, WorkspaceInputs, WorkspaceQuery,
    },
    workspace_ui,
};

pub(crate) async fn page(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<WorkspaceQuery>,
) -> Response {
    render_loaded(
        &headers,
        load_workspace(state, &headers, WorkspaceInputs::for_profile(query.profile)).await,
        StatusCode::OK,
    )
}

pub(crate) async fn add_configuration(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<ConfigurationForm>,
) -> Response {
    if let Some(rejection) = reject_cross_site(&headers) {
        return rejection;
    }
    let mut inputs = WorkspaceInputs::for_profile(form.profile.clone());
    inputs.configuration = form.clone();
    let added_source = form.source_id.trim().to_string();
    let currency = form.currency.trim().to_ascii_uppercase();
    let text = |value: &str| Value {
        kind: Some(Kind::StringValue(value.to_string())),
    };
    let request = PostTableDataRequest {
        profile_name: form.profile,
        table_name: CURRENCY_SOURCES_TABLE.to_string(),
        data: HashMap::from([
            ("foreign_currency".to_string(), text(&currency)),
            ("source_id".to_string(), text(&added_source)),
            (
                "is_default".to_string(),
                Value {
                    kind: Some(Kind::BoolValue(form.make_default)),
                },
            ),
        ]),
    };
    let Ok(mut request) = authenticated_request(&headers, request) else {
        return Redirect::to("/login").into_response();
    };
    // Each submitted form is one new write operation.
    for (name, value) in [
        ("idempotency-key", uuid::Uuid::new_v4().to_string()),
        ("operation-created-at", jiff::Timestamp::now().to_string()),
    ] {
        let Ok(value) = value.parse() else {
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        };
        request.metadata_mut().insert(name, value);
    }
    let mut tables_data = state.tables_data.clone();
    match tables_data.post_table_data(request).await {
        Ok(_) => {
            inputs.configuration = ConfigurationForm::default();
            inputs.status = Some(crate::tr!(
                crate::i18n::Locale::from_headers(&headers),
                "rates-configuration-added",
                "currency" => currency,
                "source" => added_source,
            ));
            render_loaded(
                &headers,
                load_workspace(state, &headers, inputs).await,
                StatusCode::OK,
            )
        }
        Err(error) => {
            inputs.error = Some(error.message().to_string());
            render_loaded(
                &headers,
                load_workspace(state, &headers, inputs).await,
                StatusCode::UNPROCESSABLE_ENTITY,
            )
        }
    }
}

pub(crate) async fn evidence(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<EvidenceForm>,
) -> Response {
    if let Some(rejection) = reject_cross_site(&headers) {
        return rejection;
    }
    let mut inputs = WorkspaceInputs::for_profile(form.profile.clone());
    inputs.evidence_form = form.clone();
    let record_id = match form.record_id.trim().parse::<i64>() {
        Ok(id) if id > 0 => id,
        _ => {
            inputs.error = Some(crate::tr!(
                crate::i18n::Locale::from_headers(&headers),
                "rates-err-record-id"
            ));
            return render_loaded(
                &headers,
                load_workspace(state, &headers, inputs).await,
                StatusCode::UNPROCESSABLE_ENTITY,
            );
        }
    };
    let request = ListConversionEvidenceRequest {
        profile_name: form.profile,
        table_name: form.table_name.trim().to_string(),
        record_id,
        column_name: form.column_name.trim().to_string(),
        limit: 50,
        before_evidence_id: None,
    };
    let Ok(request) = authenticated_request(&headers, request) else {
        return Redirect::to("/login").into_response();
    };
    let mut exchange_rates = state.exchange_rates.clone();
    match exchange_rates.list_conversion_evidence(request).await {
        Ok(response) => {
            let response = response.into_inner();
            inputs.evidence_has_exchange = Some(response.has_exchange);
            inputs.evidence_has_more = response.has_more;
            inputs.evidence = response
                .evidence
                .into_iter()
                .map(|evidence| EvidenceView { evidence })
                .collect();
            render_loaded(
                &headers,
                load_workspace(state, &headers, inputs).await,
                StatusCode::OK,
            )
        }
        Err(error) => {
            inputs.error = Some(error.message().to_string());
            render_loaded(
                &headers,
                load_workspace(state, &headers, inputs).await,
                StatusCode::UNPROCESSABLE_ENTITY,
            )
        }
    }
}

fn render_loaded(
    headers: &HeaderMap,
    result: Result<super::workspace_state::ExchangeRateWorkspaceState, LoadError>,
    success_status: StatusCode,
) -> Response {
    match result {
        Ok(page) => (success_status, Html(workspace_ui::render_page(&page))).into_response(),
        Err(LoadError::Unauthenticated) => Redirect::to("/login").into_response(),
        Err(LoadError::Forbidden) => (
            StatusCode::FORBIDDEN,
            Html(workspace_ui::render_error(
                crate::i18n::Locale::from_headers(headers),
                &crate::tr!(crate::i18n::Locale::from_headers(headers), "ecb-forbidden"),
            )),
        )
            .into_response(),
        Err(LoadError::Backend(message)) => (
            StatusCode::BAD_GATEWAY,
            Html(workspace_ui::render_error(
                crate::i18n::Locale::from_headers(headers),
                &message,
            )),
        )
            .into_response(),
    }
}
