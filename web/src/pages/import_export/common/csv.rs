use crate::{i18n::Locale, tr};

/// Parses the one CSV shape accepted by data transfer: UTF-8, comma separated,
/// and every field enclosed in double quotes. Keeping one spelling makes the
/// file self-describing and leaves commas inside values unambiguous.
pub(crate) fn parse_csv(locale: Locale, input: &str) -> Result<Vec<Vec<String>>, String> {
    let input = input.strip_prefix('\u{feff}').unwrap_or(input);
    if input.is_empty() {
        return Err(tr!(locale, "import-err-empty"));
    }

    let mut chars = input.chars().peekable();
    let mut rows = Vec::new();
    let mut row = Vec::new();

    loop {
        match chars.next() {
            Some('"') => {}
            Some(_) => return Err(tr!(locale, "import-err-strict-csv")),
            None if row.is_empty() => break,
            None => return Err(tr!(locale, "import-err-strict-csv")),
        }

        let mut field = String::new();
        loop {
            match chars.next() {
                Some('"') if chars.peek() == Some(&'"') => {
                    field.push('"');
                    let _ = chars.next();
                }
                Some('"') => break,
                // A strict import row is one physical line. This also avoids
                // hiding a missing closing quote many lines above the error.
                Some('\n' | '\r') => return Err(tr!(locale, "import-err-strict-csv")),
                Some(ch) => field.push(ch),
                None => return Err(tr!(locale, "import-err-unterminated-quote")),
            }
        }
        row.push(field);

        match chars.next() {
            Some(',') => continue,
            Some('\n') => rows.push(std::mem::take(&mut row)),
            Some('\r') if chars.next() == Some('\n') => {
                rows.push(std::mem::take(&mut row));
            }
            Some(_) => return Err(tr!(locale, "import-err-strict-csv")),
            None => {
                rows.push(row);
                break;
            }
        }
    }

    if rows.is_empty() {
        Err(tr!(locale, "import-err-empty"))
    } else {
        Ok(rows)
    }
}

/// Writes the same fully quoted format the importer accepts.
pub(crate) fn write_record(output: &mut String, fields: &[String]) {
    for (index, field) in fields.iter().enumerate() {
        if index > 0 {
            output.push(',');
        }
        output.push('"');
        output.push_str(&field.replace('"', "\"\""));
        output.push('"');
    }
    output.push('\n');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fully_quoted_csv_round_trips_commas_and_quotes() {
        let fields = vec![
            "Acme, s.r.o.".to_string(),
            "Customer said \"send it today\"".to_string(),
        ];
        let mut csv = String::new();
        write_record(&mut csv, &fields);

        assert_eq!(
            csv,
            "\"Acme, s.r.o.\",\"Customer said \"\"send it today\"\"\"\n"
        );
        assert_eq!(
            parse_csv(crate::i18n::Locale::default(), &csv).unwrap(),
            vec![fields]
        );
    }

    #[test]
    fn every_field_must_be_quoted() {
        for csv in [
            "name,num\nAcme,123\n",
            "\"name\",num\n\"Acme\",\"123\"\n",
            "\"name\",\"num\"\n\"Acme\",123\n",
            "\"name\" ,\"num\"\n",
        ] {
            assert!(
                parse_csv(crate::i18n::Locale::default(), csv).is_err(),
                "{csv}"
            );
        }
    }

    #[test]
    fn accepts_utf8_bom_and_crlf() {
        let csv = "\u{feff}\"name\",\"num\"\r\n\"Acme\",\"123\"\r\n";
        assert_eq!(
            parse_csv(crate::i18n::Locale::default(), csv).unwrap(),
            vec![vec!["name", "num"], vec!["Acme", "123"]]
        );
    }

    #[test]
    fn multiline_fields_are_rejected() {
        let csv = "\"name\",\"note\"\n\"Acme\",\"first\nsecond\"\n";
        assert!(parse_csv(crate::i18n::Locale::default(), csv).is_err());
    }
}
