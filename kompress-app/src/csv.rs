use anyhow::{Result, bail};
use std::io::{self, BufRead, Cursor, Read, Write};

pub struct CsvRecordReader<R> {
    reader: ::csv::Reader<CheckedLines<R>>,
    record: ::csv::StringRecord,
    columns: Option<usize>,
}

impl<R: BufRead> CsvRecordReader<R> {
    pub fn new(reader: R) -> Self {
        Self {
            // The caller reads the profile, table and column headers itself,
            // and they differ in length from the rows.
            reader: ::csv::ReaderBuilder::new()
                .has_headers(false)
                .flexible(true)
                .terminator(::csv::Terminator::Any(b'\n'))
                .from_reader(CheckedLines {
                    reader,
                    line: 0,
                    place: Place::FieldStart,
                    checked: Cursor::default(),
                }),
            record: ::csv::StringRecord::new(),
            columns: None,
        }
    }

    /// Rejects every further record with a value behind the last column.
    pub fn expect_columns(&mut self, columns: usize) {
        self.columns = Some(columns);
    }

    pub fn next_record(&mut self) -> Result<Option<Vec<String>>> {
        let line = self.reader.position().line();
        if !self.reader.read_record(&mut self.record)? {
            return Ok(None);
        }
        if let Some(columns) = self.columns
            && self.record.iter().skip(columns).any(|value| !value.trim().is_empty())
        {
            bail!(
                "CSV line {line}: the row has {} values, but the header has {columns}. Put a value that contains a comma in quotes.",
                self.record.len()
            );
        }
        Ok(Some(self.record.iter().map(str::to_string).collect()))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    /// Before the first character of a value that is not whitespace.
    FieldStart,
    /// In a value without quotes around it, where a quote is an ordinary character.
    Plain,
    /// In such a value after a quote that looks like an opening one, as in `Firm "A`.
    PlainQuote,
    Quoted { opened_on: u64 },
    /// Behind the closing quote of a quoted value.
    QuotedEnd,
}

/// Gives the csv crate one line of the file at a time and settles what the
/// crate would otherwise drop or split without an error:
///
/// - A blank line is a record with one empty value, so it is written as `""`.
/// - Whitespace before a quoted value belongs to the value, so it moves behind
///   the opening quote.
/// - Quotes that can be read in two ways, and a quote that is never closed, are
///   rejected with their line.
struct CheckedLines<R> {
    reader: R,
    line: u64,
    place: Place,
    checked: Cursor<String>,
}

impl<R: BufRead> Read for CheckedLines<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let read = self.checked.read(buffer)?;
        if read > 0 || buffer.is_empty() {
            return Ok(read);
        }
        self.checked = Cursor::new(self.next_line()?);
        self.checked.read(buffer)
    }
}

impl<R: BufRead> CheckedLines<R> {
    /// The next line, or an empty text at the end of the file.
    fn next_line(&mut self) -> io::Result<String> {
        let mut bytes = Vec::new();
        self.reader.read_until(b'\n', &mut bytes)?;
        self.line += 1;
        let line = self.line;
        let mut text = std::str::from_utf8(&bytes)
            .map_err(|_| invalid(format!("CSV line {line} is not valid UTF-8")))?;
        if line == 1 {
            text = text.strip_prefix('\u{feff}').unwrap_or(text);
        }
        if text.is_empty() {
            return match self.place {
                Place::Quoted { opened_on } => Err(invalid(format!(
                    "CSV record has an unterminated quote, opened on line {opened_on}"
                ))),
                _ => Ok(String::new()),
            };
        }

        let content = text.trim_end_matches(['\r', '\n']);
        if content.is_empty() && self.place == Place::FieldStart {
            return Ok("\"\"\n".to_string());
        }
        let open_plain_quote = || {
            invalid(format!(
                "CSV line {line}: a quote opens inside a value and does not close before the value ends. Put the whole value in quotes and write each quote inside it twice."
            ))
        };
        let mut checked = String::with_capacity(text.len() + 3);
        let mut field_start = 0;
        let mut characters = content.chars().peekable();
        while let Some(character) = characters.next() {
            self.place = match (self.place, character) {
                (Place::FieldStart, '"') => {
                    checked.insert(field_start, '"');
                    self.place = Place::Quoted { opened_on: line };
                    continue;
                }
                (Place::Quoted { .. }, '"') if characters.next_if_eq(&'"').is_some() => {
                    checked.push('"');
                    self.place
                }
                (Place::Quoted { .. }, '"') => Place::QuotedEnd,
                (Place::Quoted { .. }, _) => self.place,
                (Place::QuotedEnd, '"') => {
                    return Err(invalid(format!(
                        "CSV line {line}: another quote follows the closing quote of a value. Write each quote inside a quoted value twice."
                    )));
                }
                (Place::PlainQuote, ',') => return Err(open_plain_quote()),
                (_, ',') => {
                    field_start = checked.len() + 1;
                    Place::FieldStart
                }
                (Place::FieldStart, _) if character.is_whitespace() => Place::FieldStart,
                (Place::PlainQuote, '"') => Place::Plain,
                (Place::Plain, '"')
                    if checked.ends_with(char::is_whitespace)
                        && characters
                            .peek()
                            .is_some_and(|next| *next != ',' && !next.is_whitespace()) =>
                {
                    Place::PlainQuote
                }
                (Place::FieldStart | Place::Plain, _) => Place::Plain,
                (Place::PlainQuote | Place::QuotedEnd, _) => self.place,
            };
            checked.push(character);
        }
        match self.place {
            Place::Quoted { .. } => checked.push_str(&text[content.len()..]),
            Place::PlainQuote => return Err(open_plain_quote()),
            _ => {
                checked.push('\n');
                self.place = Place::FieldStart;
            }
        }
        Ok(checked)
    }
}

fn invalid(message: String) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

pub fn write_csv_record(writer: &mut impl Write, fields: &[String]) -> Result<()> {
    for (index, field) in fields.iter().enumerate() {
        if index > 0 {
            writer.write_all(b",")?;
        }
        if field.contains([',', '"', '\n', '\r']) {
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
        let rows = read_all("5\" pipe,3\" tap\nFirm \"A\" Ltd,5 \"\n").unwrap();
        assert_eq!(rows, [["5\" pipe", "3\" tap"], ["Firm \"A\" Ltd", "5 \""]]);
    }

    #[test]
    fn keeps_blank_lines_as_records() {
        let rows = read_all("note\n\na\n\n").unwrap();
        assert_eq!(rows, [["note"], [""], ["a"], [""]]);
        let rows = read_all("name,note\r\n\r\na,\"b\r\n\r\nc\"\r\n").unwrap();
        assert_eq!(rows, vec![vec!["name", "note"], vec![""], vec!["a", "b\r\n\r\nc"]]);
    }

    #[test]
    fn keeps_whitespace_before_a_quoted_value_in_the_value() {
        let rows = read_all("a, \"b, c\",d\n1,\t\"2 \"\"x\"\"\n3, 4\" , 5\n  \"6,7\",8,9\n").unwrap();
        assert_eq!(
            rows,
            [["a", " b, c", "d"], ["1", "\t2 \"x\"\n3, 4 ", " 5"], ["  6,7", "8", "9"]]
        );
    }

    #[test]
    fn rejects_quotes_with_two_readings_with_their_line() {
        for (row, problem) in [
            ("1,\"a\" and \"b, c\"", "another quote follows the closing quote"),
            ("1, \"a\" and \"b, c\"", "another quote follows the closing quote"),
            ("1,Firm \"A, B\" Ltd", "a quote opens inside a value"),
            ("1,Firm \"A\nB\" Ltd", "a quote opens inside a value"),
        ] {
            let error = read_all(&format!("id,\"na\nme\"\n\n{row}\n")).unwrap_err().to_string();
            assert!(error.starts_with(&format!("CSV line 4: {problem}")), "{row}: {error}");
        }
    }

    #[test]
    fn rejects_a_row_with_a_value_behind_the_last_column() {
        let csv = "id,name\n1,a,, \n\n2,(\"b, c\")\n";
        let mut reader = CsvRecordReader::new(csv.as_bytes());
        let header = reader.next_record().unwrap().unwrap();
        reader.expect_columns(header.len());
        assert_eq!(reader.next_record().unwrap().unwrap(), ["1", "a", "", " "]);
        assert_eq!(reader.next_record().unwrap().unwrap(), [""]);
        let error = reader.next_record().unwrap_err().to_string();
        assert!(error.starts_with("CSV line 4: the row has 3 values, but the header has 2."), "{error}");
    }

    #[test]
    fn rejects_text_that_is_not_utf8_with_its_line() {
        let mut reader = CsvRecordReader::new(&b"name\n\xff\n"[..]);
        assert_eq!(reader.next_record().unwrap().unwrap(), ["name"]);
        let error = reader.next_record().unwrap_err().to_string();
        assert_eq!(error, "CSV line 2 is not valid UTF-8");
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
        let rows = read_all("\u{feff}\"profile\"\r\nname,note\r\na\rb\r\n").unwrap();
        assert_eq!(rows, vec![vec!["profile"], vec!["name", "note"], vec!["a\rb"]]);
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
