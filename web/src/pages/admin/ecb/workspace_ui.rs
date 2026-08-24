//! Rendering for the exchange-rate administration workspace.

use askama::Template;

use crate::{
    i18n::Locale,
    schema::CURRENCY_CODES,
    ui::{ErrorPage, Nav, render},
};

use super::workspace_state::ExchangeRateWorkspaceState;

#[derive(Template)]
#[template(path = "pages/admin/ecb/workspace.html")]
struct WorkspacePage<'a> {
    nav: Nav,
    page: &'a ExchangeRateWorkspaceState,
    currency_codes: &'static [&'static str],
    provider_status: String,
    provider_attempts: String,
}

pub(crate) fn render_page(page: &ExchangeRateWorkspaceState) -> String {
    render(&WorkspacePage {
        nav: page.nav.clone(),
        page,
        currency_codes: CURRENCY_CODES,
        provider_status: super::ui::render_status(&page.provider_health),
        provider_attempts: super::ui::render_attempts(&page.provider_health),
    })
}

pub(crate) fn render_error(locale: Locale, message: &str) -> String {
    render(&ErrorPage {
        nav: Nav::default(),
        heading: &crate::tr!(locale, "rates-unavailable-title"),
        message,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::admin::ecb::{
        state::{EcbPageState, ImportBatchView},
        workspace_state::{
            ConfigurationForm, CurrencySettingsView, CurrencySourceView, EvidenceForm,
            ExchangeRateWorkspaceState, PreviewForm, ProfileSettingsView,
        },
    };

    fn health() -> EcbPageState {
        EcbPageState {
            nav: Nav::default(),
            verified_through_date: Some("2026-08-23".to_string()),
            latest_verifiable_date: "2026-08-23".to_string(),
            healthy: true,
            days_behind: 0,
            import_running: false,
            next_import_at: "2026-08-24T15:00:00Z".to_string(),
            batches: vec![ImportBatchView {
                batch_id: 4,
                status: "succeeded".to_string(),
                requested_from: "2026-08-23".to_string(),
                requested_through: "2026-08-23".to_string(),
                endpoint: "https://example.test".to_string(),
                started_at: "2026-08-23T15:00:00Z".to_string(),
                completed_at: Some("2026-08-23T15:00:01Z".to_string()),
                verified_through_date: Some("2026-08-23".to_string()),
                observation_count: Some(2),
                inserted_observation_count: Some(2),
                error_message: None,
            }],
            covered_currencies: vec!["CZK".to_string()],
            transactions_postable_through: Some("2026-08-24".to_string()),
            statements_postable_through: Some("2026-08-23".to_string()),
        }
    }

    fn page() -> ExchangeRateWorkspaceState {
        ExchangeRateWorkspaceState {
            nav: Nav::default(),
            profiles: vec!["books".to_string()],
            selected_profile: "books".to_string(),
            providers: vec!["ecb".to_string()],
            settings: Some(ProfileSettingsView {
                accounting_currency: "EUR".to_string(),
                foreign_currencies: vec![CurrencySettingsView {
                    currency: "CZK".to_string(),
                    default_source_id: "ecb".to_string(),
                    sources: vec![CurrencySourceView {
                        source_id: "ecb".to_string(),
                        coverage_complete: true,
                        verified_from_date: Some("2020-01-01".to_string()),
                        verified_through_date: Some("2026-08-23".to_string()),
                    }],
                }],
            }),
            can_configure: true,
            configuration: ConfigurationForm::default(),
            preview_form: PreviewForm::default(),
            preview: None,
            evidence_form: EvidenceForm::default(),
            evidence: Vec::new(),
            evidence_has_exchange: None,
            evidence_has_more: false,
            provider_health: health(),
            status: None,
            error: None,
        }
    }

    #[test]
    fn workspace_contains_every_admin_operation() {
        let html = render_page(&page());

        assert!(!html.contains("Template error"), "{html}");
        assert!(html.contains("Profile configuration"), "{html}");
        assert!(html.contains("Conversion preview"), "{html}");
        assert!(html.contains("Evidence lookup"), "{html}");
        assert!(html.contains("Provider health"), "{html}");
        assert!(html.contains("CZK"), "{html}");
        assert!(html.contains("ecb"), "{html}");
        assert!(html.contains("Ready"), "{html}");
    }

    #[test]
    fn read_only_admin_sees_configuration_without_write_controls() {
        let mut page = page();
        page.can_configure = false;
        let html = render_page(&page);

        assert!(html.contains("CZK"), "{html}");
        assert!(
            !html.contains(r#"action="/admin/exchange-rates/configuration""#),
            "{html}"
        );
    }
}
