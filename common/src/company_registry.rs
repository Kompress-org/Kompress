use crate::proto::kompress::companies::{
    CompanyDetails, CompanyDirectory, CompanyKey, CompanySource, CompanyStatus,
    CompanySuggestion, SearchCompaniesResponse,
};
use serde_json::Value;
use std::time::Duration;

pub const DIRECTORY_TABLE: &str = "company_directory";
pub const DIRECTORY_MODULE: &str = "company_directory";

pub fn registry_table(source: CompanySource) -> Option<&'static str> {
    match source {
        CompanySource::SlovakRpo => Some("sk_registry"),
        CompanySource::CzechAres => Some("cz_registry"),
        CompanySource::Gleif => Some("registry"),
        CompanySource::Manual | CompanySource::Unspecified => None,
    }
}
mod international;
pub use international::parse_ares;

impl CompanyDirectory {
    pub const VALUES: &'static [&'static str] = &["sk", "cz", "international", "manual"];

    pub fn from_value(value: &str) -> Result<Self, String> {
        match value {
            "sk" => Ok(Self::Sk),
            "cz" => Ok(Self::Cz),
            "international" => Ok(Self::International),
            "manual" => Ok(Self::Manual),
            _ => Err("Choose a valid company source".into()),
        }
    }

    pub fn value(self) -> Option<&'static str> {
        match self {
            Self::Sk => Some("sk"),
            Self::Cz => Some("cz"),
            Self::International => Some("international"),
            Self::Manual => Some("manual"),
            Self::Unspecified => None,
        }
    }

    pub fn provider_module(self) -> Option<&'static str> {
        match self {
            Self::Sk => Some("companies_sk"),
            Self::Cz => Some("companies_cz"),
            Self::International => Some("companies"),
            Self::Manual => Some(DIRECTORY_MODULE),
            Self::Unspecified => None,
        }
    }

    pub fn from_source(source: CompanySource) -> Option<Self> {
        match source {
            CompanySource::SlovakRpo => Some(Self::Sk),
            CompanySource::CzechAres => Some(Self::Cz),
            CompanySource::Gleif => Some(Self::International),
            CompanySource::Manual => Some(Self::Manual),
            CompanySource::Unspecified => None,
        }
    }

    pub fn parse(value: i32) -> Result<Self, String> {
        Self::try_from(value)
            .ok()
            .filter(|directory| *directory != Self::Unspecified)
            .ok_or_else(|| "Choose a company directory".into())
    }

    pub fn allows(self, source: CompanySource) -> bool {
        matches!(
            (self, source),
            (Self::Sk, CompanySource::SlovakRpo)
                | (Self::Cz, CompanySource::CzechAres)
                | (Self::International, CompanySource::Gleif)
                | (Self::Manual, CompanySource::Manual)
        )
    }
}

pub fn attribution(source: CompanySource) -> &'static str {
    match source {
        CompanySource::SlovakRpo => "Slovak RPO · rpo.minv.sk · CC BY 4.0",
        CompanySource::CzechAres => "Czech ARES · ares.gov.cz",
        CompanySource::Gleif => "GLEIF · gleif.org · CC0",
        CompanySource::Manual => "Manual",
        CompanySource::Unspecified => "",
    }
}
const MAX_BYTES: usize = 2 * 1024 * 1024;

#[derive(Clone)]
pub struct RegistryClient(reqwest::Client);

#[derive(Debug, Clone)]
pub struct RegistryRecord {
    pub key: CompanyKey,
    pub details: CompanyDetails,
    pub payload: Value,
}

impl RegistryRecord {
    pub fn suggestion(&self) -> CompanySuggestion {
        CompanySuggestion {
            key: Some(self.key.clone()),
            details: Some(self.details.clone()),
        }
    }
}

impl RegistryClient {
    pub fn new(timeout: Duration) -> Result<Self, String> {
        crate::http_client::builder()
            .timeout(timeout)
            .redirect(reqwest::redirect::Policy::none())
            .user_agent("kompress company lookup")
            .build()
            .map(Self)
            .map_err(|error| error.to_string())
    }

    pub async fn search(
        &self,
        directory: CompanyDirectory,
        query: &str,
    ) -> Result<SearchCompaniesResponse, String> {
        let query = validate_query(query)?;
        if query.chars().count() < 2 {
            return Ok(SearchCompaniesResponse::default());
        }
        let results = match directory {
            // National registers are searched only in the server's local mirrors.
            CompanyDirectory::Sk | CompanyDirectory::Cz => return Ok(SearchCompaniesResponse::default()),
            CompanyDirectory::International => vec![self.search_gleif(query).await],
            CompanyDirectory::Manual => return Ok(SearchCompaniesResponse::default()),
            CompanyDirectory::Unspecified => return Err("Choose a company directory".into()),
        };
        Ok(combine_provider_results(results))
    }

    pub async fn detail(&self, key: &CompanyKey) -> Result<RegistryRecord, String> {
        let source = validate_key(key)?;
        let record = match source {
            CompanySource::CzechAres => self.detail_ares(&key.id).await?,
            CompanySource::Gleif => self.detail_gleif(&key.id).await?,
            CompanySource::SlovakRpo | CompanySource::Manual | CompanySource::Unspecified => {
                return Err("Not a remote registry company".into());
            }
        };
        if record.key != *key {
            return Err("Registry returned a different company ID".into());
        }
        Ok(record)
    }
}

fn combine_provider_results(
    results: impl IntoIterator<Item = Result<Vec<CompanySuggestion>, String>>,
) -> SearchCompaniesResponse {
    let mut response = SearchCompaniesResponse::default();
    for result in results {
        match result {
            Ok(rows) => response.suggestions.extend(rows),
            Err(_) => response.registry_unavailable = true,
        }
    }
    response.suggestions = merge_suggestions(Vec::new(), response.suggestions);
    response
}

pub fn validate_key(key: &CompanyKey) -> Result<CompanySource, String> {
    let source = CompanySource::try_from(key.source).map_err(|_| "Unknown company source")?;
    let valid = match source {
        CompanySource::SlovakRpo | CompanySource::Manual => key
            .id
            .parse::<i64>()
            .is_ok_and(|id| id > 0 && id.to_string() == key.id),
        CompanySource::CzechAres => key.id.len() == 8 && key.id.bytes().all(|c| c.is_ascii_digit()),
        CompanySource::Gleif => {
            key.id.len() == 20
                && key
                    .id
                    .bytes()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        }
        CompanySource::Unspecified => false,
    };
    if !valid {
        return Err("Invalid company source identifier".into());
    }
    Ok(source)
}

pub fn merge_suggestions(
    mut saved: Vec<CompanySuggestion>,
    incoming: Vec<CompanySuggestion>,
) -> Vec<CompanySuggestion> {
    for suggestion in incoming {
        if let Some(existing) = saved.iter_mut().find(|row| row.key == suggestion.key) {
            *existing = suggestion;
        } else {
            saved.push(suggestion);
        }
    }
    saved.sort_by_key(|row| {
        row.details
            .as_ref()
            .map(|details| (details.name.to_lowercase(), details.country_code.clone()))
    });
    saved
}

pub fn validate_query(query: &str) -> Result<&str, String> {
    let query = query.trim();
    if query.chars().count() > 120 || query.chars().any(char::is_control) {
        return Err("Company search must contain at most 120 printable characters".into());
    }
    Ok(query)
}

async fn json(request: reqwest::RequestBuilder) -> Result<Value, String> {
    let response = request
        .send()
        .await
        .map_err(|error| error.to_string())?
        .error_for_status()
        .map_err(|error| error.to_string())?;
    let bytes = crate::http_body::read_capped(response, MAX_BYTES)
        .await
        .map_err(|error| match error {
            crate::http_body::BodyError::TooLarge => "Registry response is too large".to_string(),
            crate::http_body::BodyError::Transport(error) => error.to_string(),
        })?;
    serde_json::from_slice(&bytes).map_err(|error| error.to_string())
}

fn current<'a>(payload: &'a Value, key: &str) -> Option<&'a Value> {
    payload
        .get(key)?
        .as_array()?
        .iter()
        .filter(|value| {
            value
                .get("validTo")
                .is_none_or(|end| end.is_null() || end.as_str() == Some(""))
        })
        .max_by_key(|value| value.get("validFrom").and_then(Value::as_str).unwrap_or(""))
}

/// Registers differ in date shape (`2003-08-26`, `2007-06-05T00:00:00Z`); the stored form is always a Jiff calendar date.
pub(crate) fn registry_date(value: Option<&str>) -> Result<String, String> {
    let Some(text) = value.filter(|text| !text.is_empty()) else {
        return Ok(String::new());
    };
    text.parse::<jiff::civil::Date>()
        .or_else(|_| {
            text.parse::<jiff::Timestamp>()
                .map(|at| at.to_zoned_datetime(jiff::tz::TimeZone::UTC).date())
        })
        .map(|date| date.to_string())
        .map_err(|error| format!("Registry company has an invalid date {text}: {error}"))
}

/// Why an RPO record yields no company.
#[derive(Debug, PartialEq)]
pub enum RecordError {
    /// The record has no usable RPO ID, so it cannot be identified at all.
    NoId,
    /// RPO lists the company without a current name or IČO: there is nothing to suggest.
    NoCurrentIdentity { id: i64 },
    /// The record breaks the expected format.
    Invalid { id: i64, error: String },
}

impl std::fmt::Display for RecordError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoId => f.write_str("Registry company has no valid ID"),
            Self::NoCurrentIdentity { id } => write!(f, "Registry company {id} has no current name or IČO"),
            Self::Invalid { error, .. } => f.write_str(error),
        }
    }
}

pub fn parse_record(payload: Value) -> Result<RegistryRecord, RecordError> {
    let id = payload
        .get("id")
        .and_then(Value::as_i64)
        .filter(|id| *id > 0)
        .ok_or(RecordError::NoId)?;
    let name = current(&payload, "fullNames")
        .and_then(|v| v.get("value"))
        .and_then(Value::as_str)
        .filter(|name| !name.trim().is_empty())
        .ok_or(RecordError::NoCurrentIdentity { id })?
        .to_string();
    let registration_number = current(&payload, "identifiers")
        .and_then(|v| v.get("value"))
        .and_then(Value::as_str)
        // RPO writes "Neuvedené" (not stated) for entities without an IČO.
        .filter(|ico| *ico != "Neuvedené")
        .ok_or(RecordError::NoCurrentIdentity { id })?
        .to_string();
    if registration_number.len() != 8 || !registration_number.bytes().all(|c| c.is_ascii_digit()) {
        return Err(RecordError::Invalid {
            id,
            error: format!("Registry company {id} has an invalid IČO"),
        });
    }
    let mut parts = Vec::new();
    let (mut street_text, mut postal_code, mut city) =
        (String::new(), String::new(), String::new());
    if let Some(address) = current(&payload, "addresses") {
        let text = |key: &str| address.get(key).and_then(Value::as_str).unwrap_or("");
        let number = address
            .get("regNumber")
            .and_then(Value::as_i64)
            .filter(|n| *n > 0)
            .map(|number| number.to_string())
            .unwrap_or_default();
        let building = text("buildingNumber");
        let numbers = [number.as_str(), building]
            .into_iter()
            .filter(|v| !v.is_empty())
            .collect::<Vec<_>>()
            .join("/");
        let street = format!("{} {}", text("street"), numbers).trim().to_string();
        if !street.is_empty() {
            parts.push(street.clone());
        }
        street_text = street;
        let postal = address
            .get("postalCodes")
            .and_then(Value::as_array)
            .and_then(|codes| codes.first())
            .and_then(Value::as_str)
            .unwrap_or("");
        let municipality = address
            .pointer("/municipality/value")
            .and_then(Value::as_str)
            .unwrap_or("");
        let place = format!("{postal} {municipality}").trim().to_string();
        if !place.is_empty() {
            parts.push(place);
        }
        postal_code = postal.to_string();
        city = municipality.to_string();
        if let Some(country) = address.pointer("/country/value").and_then(Value::as_str) {
            parts.push(country.to_string());
        }
    }
    let invalid = |error| RecordError::Invalid { id, error };
    let established_on = registry_date(payload.get("establishment").and_then(Value::as_str))
        .map_err(invalid)?;
    let terminated_on = registry_date(payload.get("termination").and_then(Value::as_str))
        .map_err(invalid)?;
    let status = if terminated_on.is_empty() {
        CompanyStatus::Active
    } else {
        CompanyStatus::Terminated
    };
    let legal_form = current(&payload, "legalForms")
        .and_then(|v| v.pointer("/value/code"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let registration_authority = payload
        .get("sourceRegister")
        .and_then(|register| current(register, "registrationOffices"))
        .and_then(|office| office.get("value"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    Ok(RegistryRecord {
        key: CompanyKey {
            source: CompanySource::SlovakRpo.into(),
            id: id.to_string(),
        },
        details: CompanyDetails {
            name,
            registration_number,
            country_code: "SK".into(),
            address: parts.join(", "),
            street: street_text,
            postal_code,
            city,
            legal_form,
            status: status.into(),
            established_on,
            terminated_on,
            registration_authority,
            ..Default::default()
        },
        payload,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_values_keep_leading_zeroes_and_complete_payload() {
        let payload = serde_json::json!({"id": 42, "identifiers": [{"value": "00123456"}],
            "fullNames": [{"value": "Old", "validTo": "2020-01-01"}, {"value": "Current"}],
            "extra": {"anything": true}});
        let record = parse_record(payload.clone()).unwrap();
        assert_eq!(record.details.name, "Current");
        assert_eq!(record.details.registration_number, "00123456");
        assert_eq!(record.payload, payload);
    }

    #[test]
    fn rpo_reads_address_parts_legal_form_and_dates() {
        let payload = serde_json::json!({"id": 7, "identifiers": [{"value": "35763469"}],
            "fullNames": [{"value": "Slovak Telekom, a.s."}], "establishment": "1999-04-01",
            "legalForms": [{"value": {"value": "Akciová spoločnosť", "code": "121"}}],
            "addresses": [{"street": "Bajkalská", "regNumber": 0, "buildingNumber": "28",
                "postalCodes": ["81762"], "municipality": {"value": "Bratislava"}}],
            "sourceRegister": {"registrationOffices": [{"value": "Mestský súd Bratislava III"}]}});
        let details = parse_record(payload).unwrap().details;
        assert_eq!(details.street, "Bajkalská 28");
        assert_eq!(details.postal_code, "81762");
        assert_eq!(details.city, "Bratislava");
        assert_eq!(details.legal_form, "121");
        assert_eq!(details.status, CompanyStatus::Active as i32);
        assert_eq!(details.established_on, "1999-04-01");
        assert_eq!(details.registration_authority, "Mestský súd Bratislava III");
    }

    #[test]
    fn provider_failure_keeps_other_results_and_requests_server_fallback() {
        let row = CompanySuggestion {
            key: Some(CompanyKey {
                source: CompanySource::CzechAres.into(),
                id: "00123456".into(),
            }),
            details: Some(CompanyDetails {
                name: "Available Czech company".into(),
                ..Default::default()
            }),
        };
        let response = combine_provider_results([Err("RPO timeout".into()), Ok(vec![row.clone()])]);
        assert!(response.registry_unavailable);
        assert_eq!(response.suggestions, vec![row]);
        let empty = combine_provider_results([Ok(Vec::new()), Ok(Vec::new())]);
        assert!(!empty.registry_unavailable);
    }

    #[test]
    fn directories_have_disjoint_source_sets_and_registry_storage() {
        assert!(CompanyDirectory::Sk.allows(CompanySource::SlovakRpo));
        assert!(!CompanyDirectory::Sk.allows(CompanySource::CzechAres));
        assert!(CompanyDirectory::Cz.allows(CompanySource::CzechAres));
        assert!(!CompanyDirectory::Cz.allows(CompanySource::SlovakRpo));
        assert!(!CompanyDirectory::Sk.allows(CompanySource::Gleif));
        assert!(CompanyDirectory::International.allows(CompanySource::Gleif));
        assert!(!CompanyDirectory::International.allows(CompanySource::SlovakRpo));
        assert!(!CompanyDirectory::International.allows(CompanySource::CzechAres));
        assert!(CompanyDirectory::Manual.allows(CompanySource::Manual));
        assert!(!CompanyDirectory::Sk.allows(CompanySource::Manual));
        assert!(!CompanyDirectory::Cz.allows(CompanySource::Manual));
        assert!(!CompanyDirectory::International.allows(CompanySource::Manual));
        assert_eq!(registry_table(CompanySource::Manual), None);
        assert_eq!(registry_table(CompanySource::Gleif), Some("registry"));
        assert_eq!(registry_table(CompanySource::CzechAres), Some("cz_registry"));
        assert_eq!(registry_table(CompanySource::SlovakRpo), Some("sk_registry"));
        assert!(CompanyDirectory::parse(0).is_err());
        assert!(CompanyDirectory::parse(100).is_err());
    }

    #[test]
    fn companion_source_values_round_trip_without_display_labels() {
        for (value, directory, module) in [
            ("sk", CompanyDirectory::Sk, "companies_sk"),
            ("cz", CompanyDirectory::Cz, "companies_cz"),
            ("international", CompanyDirectory::International, "companies"),
            ("manual", CompanyDirectory::Manual, DIRECTORY_MODULE),
        ] {
            assert_eq!(CompanyDirectory::from_value(value).unwrap(), directory);
            assert_eq!(directory.value(), Some(value));
            assert_eq!(directory.provider_module(), Some(module));
        }
        for value in ["", "sk_cz", "SK", "International", "Manual", "other"] {
            assert!(CompanyDirectory::from_value(value).is_err());
        }
        assert_eq!(CompanyDirectory::Unspecified.value(), None);
        assert_eq!(CompanyDirectory::from_source(CompanySource::Unspecified), None);
    }

    #[test]
    fn provider_identifiers_are_validated_without_numeric_coercion() {
        for (source, id, valid) in [
            (CompanySource::CzechAres, "00123456", true),
            (CompanySource::CzechAres, "123456", false),
            (CompanySource::SlovakRpo, "42", true),
            (CompanySource::Manual, "-1", false),
            (CompanySource::Gleif, "54930084UKLVMY22DS16", true),
            (CompanySource::Gleif, "../entity", false),
        ] {
            assert_eq!(
                validate_key(&CompanyKey {
                    source: source.into(),
                    id: id.into()
                })
                .is_ok(),
                valid
            );
        }
    }

    #[test]
    fn merging_preserves_distinct_registries_and_replaces_only_same_provider_identity() {
        let row = |source: CompanySource, name: &str| CompanySuggestion {
            key: Some(CompanyKey {
                source: source.into(),
                id: "12345678".into(),
            }),
            details: Some(CompanyDetails {
                name: name.into(),
                ..Default::default()
            }),
        };
        let result = merge_suggestions(
            vec![row(CompanySource::SlovakRpo, "Old")],
            vec![
                row(CompanySource::SlovakRpo, "New"),
                row(CompanySource::CzechAres, "Czech"),
            ],
        );
        assert_eq!(result.len(), 2);
        assert!(
            result
                .iter()
                .any(|row| row.details.as_ref().unwrap().name == "New")
        );
        assert!(
            !result
                .iter()
                .any(|row| row.details.as_ref().unwrap().name == "Old")
        );
    }

    #[test]
    fn missing_current_name_is_not_silently_replaced_with_history() {
        assert_eq!(
            parse_record(serde_json::json!({"id": 1, "fullNames": [
            {"value": "Former", "validTo": "2020-01-01"}]}))
            .unwrap_err(),
            RecordError::NoCurrentIdentity { id: 1 }
        );
        assert_eq!(
            parse_record(serde_json::json!({"fullNames": [{"value": "No id"}]})).unwrap_err(),
            RecordError::NoId
        );
        assert_eq!(
            parse_record(serde_json::json!({"id": 4, "fullNames": [{"value": "Advokátka"}],
                "identifiers": [{"value": "37939068", "validTo": "2025-03-31"}, {"value": "Neuvedené"}]}))
            .unwrap_err(),
            RecordError::NoCurrentIdentity { id: 4 }
        );
        let invalid = |payload, expected| {
            matches!(parse_record(payload), Err(RecordError::Invalid { id, .. }) if id == expected)
        };
        assert!(invalid(serde_json::json!({"id": 2, "fullNames": [{"value": "A"}],
            "identifiers": [{"value": "123"}]}), 2));
        assert!(invalid(serde_json::json!({"id": 3, "fullNames": [{"value": "A"}],
            "identifiers": [{"value": "12345678"}], "establishment": "not a date"}), 3));
        assert!(validate_query("name\nother").is_err());
        assert!(validate_query(&"x".repeat(121)).is_err());
    }
}
