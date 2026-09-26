use crate::proto::komp_ac::companies::{
    CompanyDetails, CompanyKey, CompanySource, CompanySuggestion,
};
use serde_json::Value;
use std::time::Duration;

pub const SELECTIONS_TABLE: &str = "company_selections";
pub const MANUAL_TABLE: &str = "manual_companies";
pub const REGISTRY_TABLE: &str = "registry_companies";
pub const MODULE: &str = "companies";
pub const ATTRIBUTION: &str = "Slovak RPO · rpo.statistics.sk · CC BY 4.0";
const BASE: &str = "https://api.statistics.sk/rpo/v1";
const MAX_BYTES: usize = 2 * 1024 * 1024;

#[derive(Clone)]
pub struct RegistryClient(reqwest::Client);

#[derive(Debug, Clone)]
pub struct RegistryRecord {
    pub id: i64,
    pub details: CompanyDetails,
    pub payload: Value,
}

impl RegistryRecord {
    pub fn suggestion(&self) -> CompanySuggestion {
        CompanySuggestion {
            key: Some(CompanyKey {
                source: CompanySource::SlovakRpo.into(),
                id: self.id,
            }),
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

    pub async fn search(&self, query: &str) -> Result<Vec<CompanySuggestion>, String> {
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

    pub async fn detail(&self, id: i64) -> Result<RegistryRecord, String> {
        if id <= 0 {
            return Err("Invalid registry company ID".into());
        }
        let payload = json(self.0.get(format!("{BASE}/entity/{id}"))).await?;
        let record = parse_record(payload)?;
        if record.id != id {
            return Err("Registry returned a different company ID".into());
        }
        Ok(record)
    }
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
        id,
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
