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
    let text = |path: &str| {
        payload
            .pointer(path)
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string()
    };
    let number = |path: &str| {
        payload
            .pointer(path)
            .and_then(Value::as_i64)
            .map(|number| number.to_string())
            .unwrap_or_default()
    };
    // Villages without street names are addressed by their locality.
    let place = [text("/sidlo/nazevUlice"), text("/sidlo/nazevCastiObce")]
        .into_iter()
        .find(|name| !name.is_empty())
        .unwrap_or_default();
    let numbers = [number("/sidlo/cisloDomovni"), number("/sidlo/cisloOrientacni")]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("/");
    let terminated_on = registry_date(payload.get("datumZaniku").and_then(Value::as_str))?;
    let status = match payload
        .pointer("/seznamRegistraci/stavZdrojeRos")
        .and_then(Value::as_str)
    {
        _ if !terminated_on.is_empty() => CompanyStatus::Terminated,
        Some("AKTIVNI") => CompanyStatus::Active,
        Some("ZANIKLY") => CompanyStatus::Terminated,
        Some("NEAKTIVNI" | "POZASTAVENY") => CompanyStatus::Inactive,
        _ => CompanyStatus::Unspecified,
    };
    let details = CompanyDetails {
        name: required(&payload, "/obchodniJmeno")?,
        registration_number: id,
        country_code: "CZ".into(),
        address: text("/sidlo/textovaAdresa"),
        street: format!("{place} {numbers}").trim().to_string(),
        postal_code: number("/sidlo/psc"),
        city: text("/sidlo/nazevObce"),
        vat_id: text("/dic"),
        legal_form: text("/pravniForma"),
        status: status.into(),
        established_on: registry_date(payload.get("datumVzniku").and_then(Value::as_str))?,
        terminated_on,
        ..Default::default()
    };
    Ok(RegistryRecord {
        key,
        details,
        payload,
    })
}

fn address_text(address: &Value) -> String {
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
    parts.join(", ")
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
    let parts = address_text(address);
    let registration_number = entity
        .get("registeredAs")
        .and_then(Value::as_str)
        .filter(|value| !matches!(*value, "" | "N/A" | "NOT_APPLICABLE" | "NOT_AVAILABLE"))
        .unwrap_or("")
        .to_string();
    let text = |value: Option<&Value>| value.and_then(Value::as_str).unwrap_or("").to_string();
    let status = match entity.get("status").and_then(Value::as_str) {
        Some("ACTIVE") => CompanyStatus::Active,
        Some("INACTIVE") => CompanyStatus::Inactive,
        _ => CompanyStatus::Unspecified,
    };
    // Street lines only; the joined `address` keeps postal code, city, region and country.
    let street = address
        .get("addressLines")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
    let headquarters = entity
        .get("headquartersAddress")
        .map(address_text)
        .unwrap_or_default();
    let details = CompanyDetails {
        name: required(entity, "/legalName/name")?,
        registration_number,
        country_code: country.into(),
        street,
        postal_code: text(address.get("postalCode")),
        city: text(address.get("city")),
        legal_form: text(entity.pointer("/legalForm/id")),
        status: status.into(),
        established_on: registry_date(entity.get("creationDate").and_then(Value::as_str))?,
        // Only worth storing when it differs from the legal address.
        headquarters_address: if headquarters == parts { String::new() } else { headquarters },
        registration_authority: text(entity.pointer("/registeredAt/id")),
        address: parts,
        ..Default::default()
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
    fn ares_splits_address_and_reads_register_fields() {
        let payload = serde_json::json!({"ico": "27082440", "obchodniJmeno": "Alza.cz a.s.",
            "sidlo": {"nazevUlice": "Jankovcova", "cisloDomovni": 1522, "cisloOrientacni": 53,
                "psc": 17000, "nazevObce": "Praha", "textovaAdresa": "Jankovcova 1522/53, 17000 Praha 7"},
            "dic": "CZ27082440", "pravniForma": "121", "datumVzniku": "2003-08-26",
            "seznamRegistraci": {"stavZdrojeRos": "AKTIVNI"}});
        let details = parse_ares(payload).unwrap().details;
        assert_eq!(details.street, "Jankovcova 1522/53");
        assert_eq!(details.postal_code, "17000");
        assert_eq!(details.city, "Praha");
        assert_eq!(details.vat_id, "CZ27082440");
        assert_eq!(details.legal_form, "121");
        assert_eq!(details.status, CompanyStatus::Active as i32);
        assert_eq!(details.established_on, "2003-08-26");
        assert!(details.terminated_on.is_empty());
    }

    #[test]
    fn gleif_reads_register_fields_and_distinct_headquarters() {
        let payload = serde_json::json!({"id": "5493001KJTIIGC8Y1R12", "attributes": {
            "lei": "5493001KJTIIGC8Y1R12", "entity": {"legalName": {"name": "Bloomberg Finance L.P."},
                "registeredAs": "4348344", "jurisdiction": "US-DE", "status": "ACTIVE",
                "creationDate": "2007-06-05T00:00:00Z", "legalForm": {"id": "T91T"},
                "registeredAt": {"id": "RA000602"},
                "legalAddress": {"addressLines": ["251 Little Falls Drive"], "city": "Wilmington",
                    "postalCode": "19808", "country": "US"},
                "headquartersAddress": {"addressLines": ["731 Lexington Avenue"], "city": "New York",
                    "postalCode": "10022", "country": "US"}}}});
        let details = parse_gleif(payload).unwrap().details;
        assert_eq!(details.street, "251 Little Falls Drive");
        assert_eq!(details.postal_code, "19808");
        assert_eq!(details.city, "Wilmington");
        assert_eq!(details.legal_form, "T91T");
        assert_eq!(details.status, CompanyStatus::Active as i32);
        assert_eq!(details.established_on, "2007-06-05");
        assert_eq!(details.registration_authority, "RA000602");
        assert_eq!(details.headquarters_address, "731 Lexington Avenue, 10022, New York, US");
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
