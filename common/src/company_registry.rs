use crate::proto::komp_ac::companies::{
    CompanyDetails, CompanyDirectory, CompanyKey, CompanySource, CompanySuggestion,
    SearchCompaniesResponse,
};
use serde_json::Value;
use std::time::Duration;

pub const SELECTIONS_TABLE: &str = "company_selections";
pub const MANUAL_TABLE: &str = "manual_companies";
pub const REGISTRY_TABLE: &str = "registry_companies";
pub const MODULE: &str = "companies";
mod international;

impl CompanyDirectory {
    pub fn parse(value: i32) -> Result<Self, String> {
        Self::try_from(value)
            .ok()
            .filter(|directory| *directory != Self::Unspecified)
            .ok_or_else(|| "Choose a company directory".into())
    }

    pub fn from_selections_table(table: &str) -> Option<Self> {
        match table {
            "company_selections" => Some(Self::International),
            "sk_cz_company_selections" => Some(Self::SkCz),
            _ => None,
        }
    }

    pub fn module(self) -> &'static str {
        match self {
            Self::SkCz => "companies_sk_cz",
            Self::International => MODULE,
            Self::Unspecified => unreachable!("directory must be validated at the boundary"),
        }
    }

    pub fn selections_table(self) -> &'static str {
        match self {
            Self::SkCz => "sk_cz_company_selections",
            Self::International => SELECTIONS_TABLE,
            Self::Unspecified => unreachable!("directory must be validated at the boundary"),
        }
    }

    pub fn manual_table(self) -> &'static str {
        match self {
            Self::SkCz => "sk_cz_manual_companies",
            Self::International => MANUAL_TABLE,
            Self::Unspecified => unreachable!("directory must be validated at the boundary"),
        }
    }

    pub fn registry_table(self) -> &'static str {
        match self {
            Self::SkCz => "sk_cz_registry_companies",
            Self::International => REGISTRY_TABLE,
            Self::Unspecified => unreachable!("directory must be validated at the boundary"),
        }
    }

    pub fn allows(self, source: CompanySource) -> bool {
        matches!(
            (self, source),
            (
                Self::SkCz,
                CompanySource::SlovakRpo | CompanySource::CzechAres | CompanySource::Manual
            ) | (
                Self::International,
                CompanySource::Gleif | CompanySource::Manual
            )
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
const BASE: &str = "https://api.statistics.sk/rpo/v1";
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
        reqwest::Client::builder()
            .timeout(timeout)
            .redirect(reqwest::redirect::Policy::none())
            .user_agent("komp-ac company lookup")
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
            CompanyDirectory::SkCz => {
                let (rpo, ares) = tokio::join!(self.search_rpo(query), self.search_ares(query));
                vec![rpo, ares]
            }
            CompanyDirectory::International => vec![self.search_gleif(query).await],
            CompanyDirectory::Unspecified => return Err("Choose a company directory".into()),
        };
        Ok(combine_provider_results(results))
    }

    async fn search_rpo(&self, query: &str) -> Result<Vec<CompanySuggestion>, String> {
        let query = validate_query(query)?;
        if query.chars().count() < 2 {
            return Ok(Vec::new());
        }
        let parameter = if query.bytes().all(|c| c.is_ascii_digit()) {
            "identifier"
        } else {
            "fullName"
        };
        let request = self
            .0
            .get(format!("{BASE}/search"))
            .query(&[(parameter, query), ("onlyActive", "true")]);
        let payload = json(request).await?;
        let rows = payload
            .get("results")
            .and_then(Value::as_array)
            .ok_or("Registry search returned an unexpected response")?;
        rows.iter()
            .take(10)
            .cloned()
            .map(|row| parse_record(row).map(|record| record.suggestion()))
            .collect()
    }

    pub async fn detail(&self, key: &CompanyKey) -> Result<RegistryRecord, String> {
        let source = validate_key(key)?;
        let record = match source {
            CompanySource::SlovakRpo => {
                parse_record(json(self.0.get(format!("{BASE}/entity/{}", key.id))).await?)?
            }
            CompanySource::CzechAres => self.detail_ares(&key.id).await?,
            CompanySource::Gleif => self.detail_gleif(&key.id).await?,
            CompanySource::Manual | CompanySource::Unspecified => {
                return Err("Not a registry company".into());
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
    let mut response = request
        .send()
        .await
        .map_err(|error| error.to_string())?
        .error_for_status()
        .map_err(|error| error.to_string())?;
    if response
        .content_length()
        .is_some_and(|length| length > MAX_BYTES as u64)
    {
        return Err("Registry response is too large".into());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|error| error.to_string())? {
        if bytes.len() + chunk.len() > MAX_BYTES {
            return Err("Registry response is too large".into());
        }
        bytes.extend_from_slice(&chunk);
    }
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

pub fn parse_record(payload: Value) -> Result<RegistryRecord, String> {
    let id = payload
        .get("id")
        .and_then(Value::as_i64)
        .filter(|id| *id > 0)
        .ok_or("Registry company has no valid ID")?;
    let name = current(&payload, "fullNames")
        .and_then(|v| v.get("value"))
        .and_then(Value::as_str)
        .filter(|name| !name.trim().is_empty())
        .ok_or("Registry company has no current name")?
        .to_string();
    let registration_number = current(&payload, "identifiers")
        .and_then(|v| v.get("value"))
        .and_then(Value::as_str)
        .ok_or("Registry company has no current IČO")?
        .to_string();
    if registration_number.len() != 8 || !registration_number.bytes().all(|c| c.is_ascii_digit()) {
        return Err("Registry company has an invalid IČO".into());
    }
    let mut parts = Vec::new();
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
            parts.push(street);
        }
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
        let city = format!("{postal} {municipality}").trim().to_string();
        if !city.is_empty() {
            parts.push(city);
        }
        if let Some(country) = address.pointer("/country/value").and_then(Value::as_str) {
            parts.push(country.to_string());
        }
    }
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
    fn directories_have_disjoint_provider_sets_and_storage() {
        assert!(CompanyDirectory::SkCz.allows(CompanySource::SlovakRpo));
        assert!(CompanyDirectory::SkCz.allows(CompanySource::CzechAres));
        assert!(!CompanyDirectory::SkCz.allows(CompanySource::Gleif));
        assert!(CompanyDirectory::International.allows(CompanySource::Gleif));
        assert!(!CompanyDirectory::International.allows(CompanySource::SlovakRpo));
        assert!(!CompanyDirectory::International.allows(CompanySource::CzechAres));
        assert_ne!(
            CompanyDirectory::SkCz.registry_table(),
            CompanyDirectory::International.registry_table()
        );
        assert_ne!(
            CompanyDirectory::SkCz.manual_table(),
            CompanyDirectory::International.manual_table()
        );
        assert!(CompanyDirectory::parse(0).is_err());
        assert!(CompanyDirectory::parse(100).is_err());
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
        assert!(
            parse_record(serde_json::json!({"id": 1, "fullNames": [
            {"value": "Former", "validTo": "2020-01-01"}]}))
            .is_err()
        );
        assert!(validate_query("name\nother").is_err());
        assert!(validate_query(&"x".repeat(121)).is_err());
    }
}
