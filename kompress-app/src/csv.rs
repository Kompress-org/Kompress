use anyhow::{Result, bail};
use std::io::{Chain, Read, Write};

/// The file followed by two separate newlines. The first one ends a last record
/// that has no newline of its own, so a record that reads the second one too has
/// an open quote.
type EndedFile<R> = Chain<Chain<R, &'static [u8]>, &'static [u8]>;

pub struct CsvRecordReader<R> {
    reader: ::csv::Reader<EndedFile<R>>,
    record: ::csv::StringRecord,
}

impl<R: Read> CsvRecordReader<R> {
    pub fn new(reader: R) -> Self {
        Self {
            // The caller reads the profile, table and column headers itself,
            // and they differ in length from the rows.
            reader: ::csv::ReaderBuilder::new()
                .has_headers(false)
                .flexible(true)
                .from_reader(reader.chain(&b"\n"[..]).chain(&b"\n"[..])),
            record: ::csv::StringRecord::new(),
        }
    }

    pub fn next_record(&mut self) -> Result<Option<Vec<String>>> {
        if !self.reader.read_record(&mut self.record)? {
            return Ok(None);
        }
        // The csv crate accepts an open quote and puts the rest of the file
        // into its field.
        let (_, second_newline) = self.reader.get_ref().get_ref();
        if second_newline.is_empty() {
            let open_field = self.record.iter().next_back().unwrap_or_default();
            let line = self.reader.position().line() - open_field.matches('\n').count() as u64;
            bail!("CSV record has an unterminated quote, opened on line {line}");
        }
        Ok(Some(self.record.iter().map(str::to_string).collect()))
    }
}

pub fn write_csv_record(writer: &mut impl Write, fields: &[String]) -> Result<()> {
    for (index, field) in fields.iter().enumerate() {
        if index > 0 {
            writer.write_all(b",")?;
        }
        // A single empty field needs quotes, a blank line is not a record.
        if field.contains([',', '"', '\n', '\r']) || (field.is_empty() && fields.len() == 1) {
            writer.write_all(b"\"")?;
            writer.write_all(field.replace('"', "\"\"").as_bytes())?;
            writer.write_all(b"\"")?;
        } else {
            writer.write_all(field.as_bytes())?;
        }
    }
    writer.write_all(b"\n")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_all(csv: &str) -> Result<Vec<Vec<String>>> {
        let mut reader = CsvRecordReader::new(csv.as_bytes());
        std::iter::from_fn(|| reader.next_record().transpose()).collect()
    }

    #[test]
    fn parses_quoted_fields() {
        let rows = read_all(r#"name,"hello, ""world""",42"#).unwrap();
        assert_eq!(rows, [["name", "hello, \"world\"", "42"]]);
    }

    #[test]
    fn keeps_a_literal_quote_in_an_unquoted_field() {
        let rows = read_all("size,name\n5\" pipe,\"3/4\"\" tap\"\n24\" monitor,\"a, b\"\n").unwrap();
        assert_eq!(
            rows,
            [["size", "name"], ["5\" pipe", "3/4\" tap"], ["24\" monitor", "a, b"]]
        );
    }

    #[test]
    fn rejects_an_unterminated_quote_with_its_line() {
        let csv = "name,note\na,\"b\nc\"\nd,\"e\nf";
        for csv in [csv.to_string(), format!("{csv}\n"), csv.replace('\n', "\r\n")] {
            let error = read_all(&csv).unwrap_err().to_string();
            assert_eq!(error, "CSV record has an unterminated quote, opened on line 4");
        }
    }

    #[test]
    fn reads_a_last_record_without_a_newline() {
        let rows = read_all("a,b\nc,\"d\n\n\"").unwrap();
        assert_eq!(rows, [["a", "b"], ["c", "d\n\n"]]);
        assert_eq!(read_all("a,b\nc,").unwrap(), [["a", "b"], ["c", ""]]);
        assert!(read_all("").unwrap().is_empty());
    }

    #[test]
    fn reads_a_large_multiline_record() {
        let text = "a line with a \"quoted\" word\n".repeat(50_000);
        let csv = format!("id,text\n1,\"{}\"\n2,next\n", text.replace('"', "\"\""));
        let rows = read_all(&csv).unwrap();
        assert_eq!(rows.len(), 3);
        assert!(rows[1] == ["1", text.as_str()]);
        assert_eq!(rows[2], ["2", "next"]);
    }

    #[test]
    fn reads_headers_and_rows_of_different_lengths() {
        let rows = read_all("\u{feff}profile\r\nname,note\r\n\r\na\r\n").unwrap();
        assert_eq!(rows, vec![vec!["profile"], vec!["name", "note"], vec!["a"]]);
    }

    #[test]
    fn a_single_empty_value_survives_export_and_import() {
        let mut csv = Vec::new();
        for value in ["note", "", "a \"b\"\nc"] {
            write_csv_record(&mut csv, &[value.to_string()]).unwrap();
        }
        let rows = read_all(std::str::from_utf8(&csv).unwrap()).unwrap();
        assert_eq!(rows, [["note"], [""], ["a \"b\"\nc"]]);
    }
}
