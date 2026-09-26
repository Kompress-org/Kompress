use super::*;

const ARES: &str = "https://ares.gov.cz/ekonomicke-subjekty-v-be/rest/ekonomicke-subjekty";
const GLEIF: &str = "https://api.gleif.org/api/v1/lei-records";

impl RegistryClient {
    pub(super) async fn search_ares(&self, query: &str) -> Result<Vec<CompanySuggestion>, String> {
        let filter = if query.bytes().all(|c| c.is_ascii_digit()) {
            if query.len() != 8 {
                return Ok(Vec::new());
            }
            serde_json::json!({ "ico": [query], "pocet": 20 })
        } else {
            serde_json::json!({ "obchodniJmeno": query, "pocet": 20 })
        };
        let payload = json(
            self.0
                .post(format!("{ARES}/vyhledat"))
                .header(reqwest::header::CONTENT_TYPE, "application/json")
                .body(filter.to_string()),
        )
        .await?;
        let rows = payload
            .get("ekonomickeSubjekty")
            .and_then(Value::as_array)
            .ok_or("ARES search returned an unexpected response")?;
        // ARES also returns foreign registrations without a Czech IČO; those are not Czech identities.
        rows.iter()
            .filter(|row| row.get("ico").and_then(Value::as_str).is_some())
            .take(10)
            .cloned()
            .map(|row| parse_ares(row).map(|record| record.suggestion()))
            .collect()
    }

    pub(super) async fn detail_ares(&self, id: &str) -> Result<RegistryRecord, String> {
        parse_ares(json(self.0.get(format!("{ARES}/{id}"))).await?)
    }

    pub(super) async fn search_gleif(&self, query: &str) -> Result<Vec<CompanySuggestion>, String> {
        let payload = json(self.0.get(GLEIF).query(&[
            ("filter[fulltext]", query),
            ("filter[entity.status]", "ACTIVE"),
            ("page[size]", "10"),
        ]))
        .await?;
        let rows = payload
            .get("data")
            .and_then(Value::as_array)
            .ok_or("GLEIF search returned an unexpected response")?;
        rows.iter()
            .take(10)
            .cloned()
            .map(|row| parse_gleif(row).map(|record| record.suggestion()))
            .collect()
    }

    pub(super) async fn detail_gleif(&self, id: &str) -> Result<RegistryRecord, String> {
        let payload = json(self.0.get(format!("{GLEIF}/{id}"))).await?;
        let mut record = parse_gleif(
            payload
                .get("data")
                .cloned()
                .ok_or("GLEIF returned no company")?,
        )?;
        record.payload = payload;
        Ok(record)
    }
}

fn required(payload: &Value, path: &str) -> Result<String, String> {
    payload
        .pointer(path)
        .and_then(Value::as_str)
        .filter(|text| !text.trim().is_empty())
        .map(str::to_owned)
        .ok_or_else(|| format!("Company record is missing {path}"))
}

fn parse_ares(payload: Value) -> Result<RegistryRecord, String> {
    let id = required(&payload, "/ico")?;
    let key = CompanyKey {
        source: CompanySource::CzechAres.into(),
        id: id.clone(),
    };
    validate_key(&key)?;
    let details = CompanyDetails {
        name: required(&payload, "/obchodniJmeno")?,
        registration_number: id,
        country_code: "CZ".into(),
        address: payload
            .pointer("/sidlo/textovaAdresa")
            .and_then(Value::as_str)
            .unwrap_or("")
            .into(),
    };
    Ok(RegistryRecord {
        key,
        details,
        payload,
    })
}

fn parse_gleif(payload: Value) -> Result<RegistryRecord, String> {
    let key = CompanyKey {
        source: CompanySource::Gleif.into(),
        id: required(&payload, "/id")?,
    };
    validate_key(&key)?;
    if required(&payload, "/attributes/lei")? != key.id {
        return Err("GLEIF returned inconsistent LEI identifiers".into());
    }
    let entity = payload
        .pointer("/attributes/entity")
        .ok_or("GLEIF record has no entity")?;
    // Registration jurisdiction, not headquarters or postal address, determines national preference.
    let jurisdiction = required(entity, "/jurisdiction")?;
    let country = jurisdiction.split('-').next().unwrap_or("");
    if country.len() != 2 || !country.bytes().all(|c| c.is_ascii_uppercase()) {
        return Err("GLEIF record has an invalid jurisdiction".into());
    }
    let address = entity
        .get("legalAddress")
        .ok_or("GLEIF record has no legal address")?;
    let mut parts: Vec<String> = address
        .get("addressLines")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|v| !v.is_empty())
        .map(str::to_owned)
        .collect();
    for field in ["postalCode", "city", "region", "country"] {
        if let Some(value) = address
            .get(field)
            .and_then(Value::as_str)
            .filter(|v| !v.is_empty())
        {
            parts.push(value.into());
        }
    }
    let registration_number = entity
        .get("registeredAs")
        .and_then(Value::as_str)
        .filter(|value| !matches!(*value, "" | "N/A" | "NOT_APPLICABLE" | "NOT_AVAILABLE"))
        .unwrap_or("")
        .to_string();
    let details = CompanyDetails {
        name: required(entity, "/legalName/name")?,
        registration_number,
        country_code: country.into(),
        address: parts.join(", "),
    };
    Ok(RegistryRecord {
        key,
        details,
        payload,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ares_preserves_ico_zeroes_and_complete_record() {
        let payload = serde_json::json!({"ico": "00123456", "obchodniJmeno": "Česká firma",
            "sidlo": {"textovaAdresa": "Praha"}, "dic": "CZ00123456"});
        let record = parse_ares(payload.clone()).unwrap();
        assert_eq!(record.key.id, "00123456");
        assert_eq!(record.details.country_code, "CZ");
        assert_eq!(record.details.registration_number, "00123456");
        assert_eq!(record.payload, payload);
    }

    #[test]
    fn gleif_preserves_lei_separately_and_uses_registration_jurisdiction() {
        let payload = serde_json::json!({"id": "54930084UKLVMY22DS16", "attributes": {
            "lei": "54930084UKLVMY22DS16", "entity": {"legalName": {"name": "International"},
                "registeredAs": "HRB 99503", "jurisdiction": "DE-HE",
                "legalAddress": {"addressLines": ["Street 1"], "country": "FR", "city": "Paris"}}}});
        let record = parse_gleif(payload.clone()).unwrap();
        assert_eq!(record.details.country_code, "DE");
        assert_eq!(record.details.registration_number, "HRB 99503");
        assert_eq!(record.key.id, "54930084UKLVMY22DS16");
        assert_eq!(record.payload, payload);
    }

    #[test]
    fn gleif_does_not_substitute_lei_for_missing_registration_number() {
        let payload = serde_json::json!({"id": "54930084UKLVMY22DS16", "attributes": {
            "lei": "54930084UKLVMY22DS16", "entity": {"legalName": {"name": "Fund"},
                "jurisdiction": "US-DE", "legalAddress": {"country": "US"}}}});
        assert!(
            parse_gleif(payload)
                .unwrap()
                .details
                .registration_number
                .is_empty()
        );
    }
}
