//! Loads profile configuration and provider health for the exchange-rate workspace.

use axum::http::HeaderMap;

use crate::{
    AppState,
    auth::GetAuthorizationRequest,
    definitions::{common::Empty, exchange_rates::GetProfileExchangeRateSettingsRequest},
    services::authenticated_request,
};

use super::{
    loader::load_ecb_page,
    state::LoadError,
    workspace_state::{
        CurrencySettingsView, CurrencySourceView, ExchangeRateWorkspaceState, ProfileSettingsView,
        WorkspaceInputs,
    },
};

pub(crate) async fn load_workspace(
    state: AppState,
    headers: &HeaderMap,
    mut inputs: WorkspaceInputs,
) -> Result<ExchangeRateWorkspaceState, LoadError> {
    let authorization_request = authenticated_request(headers, GetAuthorizationRequest {})
        .map_err(|_| LoadError::Unauthenticated)?;
    let mut auth = state.auth.clone();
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

    let mut definitions = state.definitions.clone();
    let tree = definitions
        .get_profile_tree(
            authenticated_request(headers, Empty {}).map_err(|_| LoadError::Unauthenticated)?,
        )
        .await
        .map_err(|error| LoadError::Backend(error.message().to_string()))?
        .into_inner();
    let profiles = tree
        .profiles
        .into_iter()
        .map(|profile| profile.name)
        .collect::<Vec<_>>();
    if inputs.selected_profile.is_empty() {
        inputs.selected_profile = profiles.first().cloned().unwrap_or_default();
    }
    if !inputs.selected_profile.is_empty()
        && !profiles
            .iter()
            .any(|profile| profile == &inputs.selected_profile)
    {
        inputs.error.get_or_insert(crate::tr!(
            crate::i18n::Locale::from_headers(headers),
            "rates-err-profile-missing"
        ));
        inputs.selected_profile = profiles.first().cloned().unwrap_or_default();
    }

    let mut exchange_rates = state.exchange_rates.clone();
    let providers = exchange_rates
        .list_rate_sources(
            authenticated_request(headers, Empty {}).map_err(|_| LoadError::Unauthenticated)?,
        )
        .await
        .map_err(|error| LoadError::Backend(error.message().to_string()))?
        .into_inner()
        .sources
        .into_iter()
        .map(|source| source.id)
        .collect();

    let settings = if inputs.selected_profile.is_empty() {
        None
    } else {
        let response = exchange_rates
            .get_profile_exchange_rate_settings(
                authenticated_request(
                    headers,
                    GetProfileExchangeRateSettingsRequest {
                        profile_name: inputs.selected_profile.clone(),
                    },
                )
                .map_err(|_| LoadError::Unauthenticated)?,
            )
            .await
            .map_err(|error| LoadError::Backend(error.message().to_string()))?
            .into_inner();
        Some(ProfileSettingsView {
            accounting_currency: response.accounting_currency,
            foreign_currencies: response
                .foreign_currencies
                .into_iter()
                .map(|currency| CurrencySettingsView {
                    currency: currency.currency,
                    default_source_id: currency.default_source_id,
                    sources: currency
                        .sources
                        .into_iter()
                        .map(|source| CurrencySourceView {
                            source_id: source.source_id,
                            coverage_complete: source.coverage_complete,
                            verified_from_date: source.verified_from_date,
                            verified_through_date: source.verified_through_date,
                        })
                        .collect(),
                })
                .collect(),
        })
    };

    let provider_health = load_ecb_page(state, headers).await?;
    Ok(ExchangeRateWorkspaceState {
        nav: crate::ui::Nav::from_authorization(headers, "ecb", &authorization),
        profiles,
        selected_profile: inputs.selected_profile,
        providers,
        settings,
        can_configure: crate::authz::can_manage(&authorization, crate::authz::STRUCT_TABLE),
        configuration: inputs.configuration,
        preview_form: inputs.preview_form,
        preview: inputs.preview,
        evidence_form: inputs.evidence_form,
        evidence: inputs.evidence,
        evidence_has_exchange: inputs.evidence_has_exchange,
        evidence_has_more: inputs.evidence_has_more,
        provider_health,
        status: inputs.status,
        error: inputs.error,
    })
}
