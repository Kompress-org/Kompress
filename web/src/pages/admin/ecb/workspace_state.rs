//! State and form wire formats for the provider-neutral exchange-rate workspace.

use crate::definitions::exchange_rates::{
    ConversionEvidence, ExchangeRateDateRule, ExchangeRateSelection, ExchangeRateSource,
    PreviewDirectConversionRequest, PreviewDirectConversionResponse,
};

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

#[derive(Clone, Debug, serde::Deserialize)]
pub(crate) struct PreviewForm {
    #[serde(default)]
    pub profile: String,
    #[serde(default)]
    pub original_amount: String,
    #[serde(default)]
    pub original_currency: String,
    #[serde(default)]
    pub conversion_basis_date: String,
    #[serde(default = "automatic_official")]
    pub method: String,
    #[serde(default = "ordinary_context")]
    pub context: String,
    #[serde(default)]
    pub specific_rate_date: String,
    #[serde(default)]
    pub manual_foreign_units: String,
    #[serde(default)]
    pub rate_source_id: String,
    #[serde(default)]
    pub reason: String,
}

fn automatic_official() -> String {
    "automatic-official".to_string()
}

fn ordinary_context() -> String {
    "ordinary".to_string()
}

impl Default for PreviewForm {
    fn default() -> Self {
        Self {
            profile: String::new(),
            original_amount: String::new(),
            original_currency: String::new(),
            conversion_basis_date: String::new(),
            method: automatic_official(),
            context: ordinary_context(),
            specific_rate_date: String::new(),
            manual_foreign_units: String::new(),
            rate_source_id: String::new(),
            reason: String::new(),
        }
    }
}

impl PreviewForm {
    pub(crate) fn request(&self) -> Result<PreviewDirectConversionRequest, &'static str> {
        let date_rule = match self.method.as_str() {
            "official-specific" | "manual" => ExchangeRateDateRule::SpecificPublicationDate,
            _ if self.context == "statement" => ExchangeRateDateRule::OnOrBeforeDate,
            _ => ExchangeRateDateRule::PreviousPublication,
        };
        let source = match self.method.as_str() {
            "automatic-official" | "official-specific" => ExchangeRateSource::Official,
            "saved-custom" => ExchangeRateSource::SavedCustom,
            "manual" => ExchangeRateSource::Manual,
            _ => return Err("rates-err-preview-method"),
        };
        let use_default_selection = self.method == "automatic-official"
            && self.context != "statement"
            && self.rate_source_id.trim().is_empty();
        let selection = (!use_default_selection).then(|| ExchangeRateSelection {
            date_rule: date_rule as i32,
            source: source as i32,
            specific_rate_date: (!self.specific_rate_date.trim().is_empty())
                .then(|| self.specific_rate_date.trim().to_string()),
            manual_foreign_units: (!self.manual_foreign_units.trim().is_empty())
                .then(|| self.manual_foreign_units.trim().to_string()),
            reason: self.reason.trim().to_string(),
            rate_source_id: (!self.rate_source_id.trim().is_empty())
                .then(|| self.rate_source_id.trim().to_string()),
        });
        Ok(PreviewDirectConversionRequest {
            original_amount: self.original_amount.trim().to_string(),
            original_currency: self.original_currency.trim().to_ascii_uppercase(),
            conversion_basis_date: self.conversion_basis_date.trim().to_string(),
            profile_name: self.profile.clone(),
            exchange_rate_selection: selection,
        })
    }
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
pub(crate) struct PreviewView {
    pub response: PreviewDirectConversionResponse,
    pub applied_method: String,
    pub applied_date_rule: String,
}

impl PreviewView {
    pub(crate) fn quote(&self) -> String {
        match (
            self.response.accounting_units.as_deref(),
            self.response.foreign_units.as_deref(),
            self.response.foreign_currency.as_deref(),
        ) {
            (Some(accounting_units), Some(foreign_units), Some(foreign_currency)) => format!(
                "{} {} = {} {}",
                accounting_units,
                self.response.accounting_currency,
                foreign_units,
                foreign_currency,
            ),
            _ => "—".to_string(),
        }
    }

    pub(crate) fn observation_id(&self) -> String {
        self.response
            .official_observation_id
            .map_or_else(|| "—".to_string(), |id| id.to_string())
    }

    pub(crate) fn import_batch_id(&self) -> String {
        self.response
            .import_batch_id
            .map_or_else(|| "—".to_string(), |id| id.to_string())
    }
}

#[derive(Clone, Debug)]
pub(crate) struct EvidenceView {
    pub evidence: ConversionEvidence,
}

pub(crate) struct WorkspaceInputs {
    pub selected_profile: String,
    pub configuration: ConfigurationForm,
    pub preview_form: PreviewForm,
    pub preview: Option<PreviewView>,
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
            preview_form: PreviewForm::default(),
            preview: None,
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
    pub preview_form: PreviewForm,
    pub preview: Option<PreviewView>,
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
