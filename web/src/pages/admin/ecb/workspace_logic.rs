//! HTTP handlers for the provider-neutral exchange-rate administration workspace.

use axum::{
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    response::{Html, IntoResponse, Redirect, Response},
};
use axum_extra::extract::Form;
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
    let data = async {
        let request = crate::definitions::table_structure::GetTableStructureRequest {
            profile_name: form.profile.clone(),
            table_names: vec![CURRENCY_SOURCES_TABLE.to_string()],
        };
        let request = authenticated_request(&headers, request).map_err(|_| "Authentication required".to_string())?;
        let mut structures = state.structures.clone();
        let schema = structures.get_table_structure(request).await.map_err(|error| error.to_string())?
            .into_inner().table_structures.remove(CURRENCY_SOURCES_TABLE)
            .ok_or_else(|| "Missing currency source table structure".to_string())?;
        let locale = crate::i18n::Locale::from_headers(&headers);
        [("foreign_currency", currency.as_str()), ("source_id", added_source.as_str()),
            ("is_default", if form.make_default { "true" } else { "false" })]
            .into_iter().map(|(name, raw)| {
                let column = schema.columns.iter().find(|column| column.name == name)
                    .ok_or_else(|| format!("Missing column '{name}'"))?;
                crate::pages::import_export::common::schema::csv_value(locale, raw, column.cell_kind, &column.field_type, &column.currency)
                    .map(|value| (name.to_string(), value))
            }).collect::<Result<HashMap<_, _>, String>>()
    }.await;
    let data = match data {
        Ok(data) => data,
        Err(error) => {
            inputs.error = Some(error);
            return render_loaded(&headers, load_workspace(state, &headers, inputs).await, StatusCode::UNPROCESSABLE_ENTITY);
        }
    };
    let request = PostTableDataRequest {
        profile_name: form.profile,
        table_name: CURRENCY_SOURCES_TABLE.to_string(),
        data,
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
