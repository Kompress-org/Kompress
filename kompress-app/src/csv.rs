use anyhow::{Result, bail};
use ::csv::{QuoteStyle, Reader, ReaderBuilder, StringRecord, Writer, WriterBuilder};
use std::io::{Read, Write};

pub struct CsvRecordReader<R> {
    reader: Reader<R>,
    record: StringRecord,
    columns: Option<usize>,
}

impl<R: Read> CsvRecordReader<R> {
    pub fn new(reader: R) -> Self {
        Self {
            // Kompress reads the profile, table and column headers itself.
            // Their widths can differ from the data rows.
            reader: ReaderBuilder::new()
                .has_headers(false)
                .flexible(true)
                .from_reader(reader),
            record: StringRecord::new(),
            columns: None,
        }
    }

    /// Rejects every further record with a value behind the last column.
    pub fn expect_columns(&mut self, columns: usize) {
        self.columns = Some(columns);
    }

    pub fn next_record(&mut self) -> Result<Option<Vec<String>>> {
        if !self.reader.read_record(&mut self.record)? {
            return Ok(None);
        }
        if let Some(columns) = self.columns
            && self.record.iter().skip(columns).any(|value| !value.trim().is_empty())
        {
            bail!(
                "CSV record {}: the row has {} values, but the header has {columns}. Put a value that contains a comma in quotes.",
                self.reader.position().record(),
                self.record.len()
            );
        }
        Ok(Some(self.record.iter().map(str::to_string).collect()))
    }
}

pub fn csv_writer<W: Write>(writer: W) -> Writer<W> {
    WriterBuilder::new()
        .flexible(true)
        .quote_style(QuoteStyle::Always)
        .from_writer(writer)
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
        let rows = read_all(r#"John,"Smith's and, something",42"#).unwrap();
        assert_eq!(rows, [["John", "Smith's and, something", "42"]]);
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
    fn skips_blank_lines_but_keeps_quoted_empty_fields() {
        let rows = read_all("note\r\n\r\n\"\"\r\n\"a\r\n\r\nb\"\r\n").unwrap();
        assert_eq!(rows, [["note"], [""], ["a\r\n\r\nb"]]);
    }

    #[test]
    fn rejects_a_row_with_a_value_behind_the_last_column() {
        let mut reader = CsvRecordReader::new("id,name\n1,a,, \n\n2,b,c\n".as_bytes());
        let header = reader.next_record().unwrap().unwrap();
        reader.expect_columns(header.len());
        assert_eq!(reader.next_record().unwrap().unwrap(), ["1", "a", "", " "]);
        let error = reader.next_record().unwrap_err().to_string();
        assert!(error.starts_with("CSV record 3: the row has 3 values, but the header has 2."), "{error}");
    }

    #[test]
    fn rejects_text_that_is_not_utf8() {
        let mut reader = CsvRecordReader::new(&b"name\n\xff\n"[..]);
        assert_eq!(reader.next_record().unwrap().unwrap(), ["name"]);
        assert!(reader.next_record().is_err());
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
        let csv = format!("id,text\n1,\"{}\"\n", text.replace('"', "\"\""));
        let rows = read_all(&csv).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1], ["1", text.as_str()]);
    }

    #[test]
    fn reads_headers_and_rows_of_different_lengths() {
        let rows = read_all("\u{feff}\"profile\"\r\nname,note\r\na,b\r\n").unwrap();
        assert_eq!(rows, vec![vec!["profile"], vec!["name", "note"], vec!["a", "b"]]);
    }

    #[test]
    fn quotes_every_exported_field_and_round_trips_the_values() {
        let mut writer = csv_writer(Vec::new());
        writer.write_record(["profile"]).unwrap();
        writer.write_record(["name", "note", "count", "empty"]).unwrap();
        let row = ["  Jane  ", "Smith's and, \"something\"\nmore", "42", ""];
        writer.write_record(row).unwrap();
        let csv = String::from_utf8(writer.into_inner().unwrap()).unwrap();
        assert_eq!(
            csv,
            "\"profile\"\n\"name\",\"note\",\"count\",\"empty\"\n\"  Jane  \",\"Smith's and, \"\"something\"\"\nmore\",\"42\",\"\"\n"
        );
        let rows = read_all(&csv).unwrap();
        assert_eq!(rows[2], row);
    }
}
