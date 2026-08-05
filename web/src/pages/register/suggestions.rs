//! The three suggestion lists the register form offers, from the same sources
//! as the TUI client's (client/src/pages/register/suggestions.rs): the four
//! roles the database accepts, the IANA timezone database, and the ISO 3166-1
//! alpha-2 country codes.
//!
//! The client filters these itself as the field is typed into; here the lists
//! ship whole in `<datalist>` elements and the browser does the filtering.

pub(crate) const ROLES: &[&str] = &["admin", "moderator", "accountant", "viewer"];

pub(crate) fn timezones() -> Vec<String> {
    jiff::tz::db()
        .available()
        .map(|timezone| timezone.to_string())
        .collect()
}

pub(crate) fn phone_countries() -> Vec<String> {
    isocountry::CountryCode::iter_alpha2()
        .map(|code| code.alpha2().to_string())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_timezone_list_is_the_iana_database() {
        assert!(timezones().contains(&"Europe/Bratislava".to_string()));
    }

    #[test]
    fn the_country_list_is_every_iso_alpha2_code() {
        let countries = phone_countries();
        assert_eq!(countries.len(), 249);
        assert!(countries.contains(&"SK".to_string()));
    }
}
