//! State and form wire formats for the provider-neutral exchange-rate workspace.

use crate::definitions::exchange_rates::ConversionEvidence;

use super::state::EcbPageState;

#[derive(Clone, Debug, Default, serde::Deserialize)]
pub(crate) struct WorkspaceQuery {
    #[serde(default)]
    pub profile: String,
}

#[derive(Clone, Debug, Default, serde::Deserialize)]
pub(crate) struct ConfigurationForm {
    #[serde(default)]
    pub profile: String,
    #[serde(default)]
    pub currency: String,
    #[serde(default)]
    pub source_id: String,
    #[serde(default)]
    pub make_default: bool,
}

#[derive(Clone, Debug, Default, serde::Deserialize)]
pub(crate) struct EvidenceForm {
    #[serde(default)]
    pub profile: String,
    #[serde(default)]
    pub table_name: String,
    #[serde(default)]
    pub record_id: String,
    #[serde(default)]
    pub column_name: String,
}

#[derive(Clone, Debug)]
pub(crate) struct CurrencySettingsView {
    pub currency: String,
    pub default_source_id: String,
    pub sources: Vec<CurrencySourceView>,
}

#[derive(Clone, Debug)]
pub(crate) struct CurrencySourceView {
    pub source_id: String,
    pub coverage_complete: bool,
    pub verified_from_date: Option<String>,
    pub verified_through_date: Option<String>,
}

impl CurrencySourceView {
    pub(crate) fn coverage_class(&self) -> &'static str {
        if self.coverage_complete {
            "tag-ok"
        } else {
            "tag-bad"
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct ProfileSettingsView {
    pub accounting_currency: String,
    pub foreign_currencies: Vec<CurrencySettingsView>,
}

#[derive(Clone, Debug)]
pub(crate) struct EvidenceView {
    pub evidence: ConversionEvidence,
}

impl EvidenceView {
    pub(crate) fn conversion_display(&self) -> String {
        match (&self.evidence.original, &self.evidence.converted) {
            (Some(original), Some(converted)) => {
                format!(
                    "{} {} → {} {}",
                    original.amount, original.currency, converted.amount, converted.currency
                )
            }
            _ => "—".to_string(),
        }
    }
}

pub(crate) struct WorkspaceInputs {
    pub selected_profile: String,
    pub configuration: ConfigurationForm,
    pub evidence_form: EvidenceForm,
    pub evidence: Vec<EvidenceView>,
    pub evidence_has_exchange: Option<bool>,
    pub evidence_has_more: bool,
    pub status: Option<String>,
    pub error: Option<String>,
}

impl WorkspaceInputs {
    pub(crate) fn for_profile(profile: String) -> Self {
        Self {
            selected_profile: profile,
            configuration: ConfigurationForm::default(),
            evidence_form: EvidenceForm::default(),
            evidence: Vec::new(),
            evidence_has_exchange: None,
            evidence_has_more: false,
            status: None,
            error: None,
        }
    }
}

pub(crate) struct ExchangeRateWorkspaceState {
    pub nav: crate::ui::Nav,
    pub profiles: Vec<String>,
    pub selected_profile: String,
    pub providers: Vec<String>,
    pub settings: Option<ProfileSettingsView>,
    pub can_configure: bool,
    pub configuration: ConfigurationForm,
    pub evidence_form: EvidenceForm,
    pub evidence: Vec<EvidenceView>,
    pub evidence_has_exchange: Option<bool>,
    pub evidence_has_more: bool,
    pub provider_health: EcbPageState,
    pub status: Option<String>,
    pub error: Option<String>,
}

impl ExchangeRateWorkspaceState {
    pub(crate) fn is_selected_profile(&self, profile: &str) -> bool {
        self.selected_profile == profile
    }
}
