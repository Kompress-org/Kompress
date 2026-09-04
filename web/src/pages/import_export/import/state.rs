use crate::{i18n::Locale, tr};

/// The exact date format used by the source CSV.
///
/// Keep the accepted spellings, parser pattern and selector options together:
/// adding another supported input format should mean adding one variant here,
/// rather than teaching each import step about it separately.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, serde::Deserialize)]
pub(crate) enum DateFormat {
    #[default]
    #[serde(rename = "yyyy-mm-dd")]
    YearMonthDayFourDigit,
    #[serde(rename = "dd-mm-yyyy")]
    DayMonthYearFourDigit,
    #[serde(rename = "yy-mm-dd")]
    YearMonthDayTwoDigit,
    #[serde(rename = "dd-mm-yy")]
    DayMonthYearTwoDigit,
}

impl DateFormat {
    const ALL: [Self; 4] = [
        Self::YearMonthDayTwoDigit,
        Self::DayMonthYearTwoDigit,
        Self::YearMonthDayFourDigit,
        Self::DayMonthYearFourDigit,
    ];

    pub(crate) const fn value(self) -> &'static str {
        match self {
            Self::YearMonthDayFourDigit => "yyyy-mm-dd",
            Self::DayMonthYearFourDigit => "dd-mm-yyyy",
            Self::YearMonthDayTwoDigit => "yy-mm-dd",
            Self::DayMonthYearTwoDigit => "dd-mm-yy",
        }
    }

    pub(crate) const fn pattern(self) -> &'static str {
        match self {
            Self::YearMonthDayFourDigit => "%Y-%m-%d",
            Self::DayMonthYearFourDigit => "%d-%m-%Y",
            Self::YearMonthDayTwoDigit => "%y-%m-%d",
            Self::DayMonthYearTwoDigit => "%d-%m-%y",
        }
    }

    fn label(self, locale: Locale) -> String {
        match self {
            Self::YearMonthDayFourDigit => tr!(locale, "import-date-format-yyyy-mm-dd"),
            Self::DayMonthYearFourDigit => tr!(locale, "import-date-format-dd-mm-yyyy"),
            Self::YearMonthDayTwoDigit => tr!(locale, "import-date-format-yy-mm-dd"),
            Self::DayMonthYearTwoDigit => tr!(locale, "import-date-format-dd-mm-yy"),
        }
    }

    pub(crate) fn options(locale: Locale, selected: Self) -> Vec<DateFormatOption> {
        Self::ALL
            .into_iter()
            .map(|format| DateFormatOption {
                value: format.value(),
                label: format.label(locale),
                selected: format == selected,
            })
            .collect()
    }
}

impl std::fmt::Display for DateFormat {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.value())
    }
}

pub(crate) struct DateFormatOption {
    pub value: &'static str,
    pub label: String,
    pub selected: bool,
}

/// Every field the import form carries, at every step.
///
/// The whole preparation is one form posted back and forth: the page keeps no
/// server-side draft, so each step re-states the answers the next one needs and
/// the user can go back without losing what they chose.
#[derive(Clone, Debug, Default, serde::Deserialize)]
pub(crate) struct ImportForm {
    #[serde(default)]
    pub profile_name: String,
    /// One table. An import writes into one table, and a file for two tables is
    /// two prepared imports.
    #[serde(default)]
    pub table_name: String,
    /// The uploaded file, header row and all.
    #[serde(default)]
    pub csv_data: String,
    /// The format used to interpret non-empty values mapped into DATE columns.
    #[serde(default)]
    pub date_format: DateFormat,
    /// One entry per table-column row: the destination's stable identity. See
    /// [`DestinationKey`](super::destination::DestinationKey).
    ///
    /// Posted once per row, which only `axum_extra`'s `Form` decodes into a
    /// `Vec`.
    #[serde(default)]
    pub destination: Vec<String>,
    /// The selected CSV position for the destination at the same index, from
    /// 1; empty means intentionally not mapped.
    #[serde(default)]
    pub source_position: Vec<String>,
}

impl ImportForm {
    /// The scope and table this import writes into, checked for being answered
    /// at all. Whether they are the user's to write into is the catalog's
    /// answer, and then the backend's.
    pub(crate) fn target(&self, locale: Locale) -> Result<(String, String), String> {
        let profile = self.profile_name.trim();
        if profile.is_empty() {
            return Err(tr!(locale, "import-err-select-profile"));
        }
        let table = self.table_name.trim();
        if table.is_empty() {
            return Err(tr!(locale, "import-err-tables-required"));
        }
        if self.csv_data.trim().is_empty() {
            return Err(tr!(locale, "import-err-csv-required"));
        }
        Ok((profile.to_string(), table.to_string()))
    }

    /// Whether `name` is the table the form has selected.
    pub(crate) fn is_table(&self, name: &str) -> bool {
        self.table_name == name
    }

    /// The mapping as posted: the destination key of each row, and the source
    /// position it was given.
    ///
    /// A row whose position is blank, unparseable or zero is "do not import".
    /// Positions are one-based on the page and zero-based here, since what they
    /// index is a row of the file.
    pub(crate) fn rows(&self) -> Vec<(&str, Option<usize>)> {
        self.destination
            .iter()
            .enumerate()
            .filter(|(_, key)| !key.trim().is_empty())
            .map(|(index, key)| {
                let position = self
                    .source_position
                    .get(index)
                    .and_then(|raw| raw.trim().parse::<usize>().ok())
                    .and_then(|position| position.checked_sub(1));
                (key.as_str(), position)
            })
            .collect()
    }
}

/// Which of the preparation's steps the page is showing.
///
/// One page, three stops: say where the data is going and hand over the file,
/// say where each destination column's value comes from, then look at the
/// result before anything is written.
pub(crate) enum Step {
    Source,
    Mapping(MappingStep),
    Preview(PreviewStep),
}

pub(crate) struct MappingStep {
    pub table_name: String,
    /// Columns parsed from the CSV's first row, available to connect to a
    /// destination by dragging or selecting.
    pub sources: Vec<SourceOption>,
    /// One fixed row per destination table column.
    ///
    /// Kept as its own list rather than zipped with `sources`: the two sides
    /// have no row-for-row relationship, and showing them as if they did makes
    /// mere adjacency look like a mapping.
    pub rows: Vec<MappingRow>,
    pub source_rows: usize,
    pub mapped: usize,
    pub attention: usize,
}

/// One destination table column and the source position connected to it.
pub(crate) struct MappingRow {
    pub key: String,
    pub name: String,
    pub required: bool,
    /// This destination asserts a linked FROM value instead of writing it.
    pub verification: bool,
    /// One-based source position, empty when intentionally not mapped.
    pub chosen: String,
    pub example: String,
}

impl MappingRow {
    pub(crate) fn takes(&self, option: &SourceOption) -> bool {
        self.chosen == option.position.to_string()
    }
}

/// One column of the uploaded file, as the pickers offer it.
pub(crate) struct SourceOption {
    pub position: usize,
    pub name: String,
    /// `hl — position 3`, or just the position when the file left the name
    /// blank. Built in Rust so it is translated once.
    pub label: String,
    pub example: String,
}

pub(crate) struct PreviewStep {
    pub table_name: String,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    /// Rows the preview does not show, so a large file says how large.
    pub hidden_rows: usize,
    pub source_rows: usize,
    /// The file's columns no destination takes, labelled the way the pickers
    /// labelled them.
    pub ignored: Vec<String>,
    /// Destination form fields with no source mapping. They are sent as NULL,
    /// just like fields left empty in the normal client form.
    pub empty: Vec<String>,
    /// Of those, the ones the table declares `NOT NULL`. A warning, not a
    /// refusal: the column may have a default, and only the server knows.
    pub missing_required: Vec<String>,
    /// The canonical CSV, which is both what gets imported and what the
    /// download hands over.
    pub csv: String,
}

pub(crate) struct ImportPageState {
    pub nav: crate::ui::Nav,
    pub catalog: super::super::common::loader::Catalog,
    pub form: ImportForm,
    pub date_formats: Vec<DateFormatOption>,
    pub step: Step,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_target_needs_a_scope_a_table_and_a_file() {
        let complete = ImportForm {
            profile_name: "acme".to_string(),
            table_name: "customers".to_string(),
            csv_data: "\"a\"\n\"1\"\n".to_string(),
            ..ImportForm::default()
        };
        assert_eq!(
            complete.target(Locale::default()).unwrap(),
            ("acme".to_string(), "customers".to_string())
        );

        for missing in [
            ImportForm {
                profile_name: String::new(),
                ..complete.clone()
            },
            ImportForm {
                table_name: String::new(),
                ..complete.clone()
            },
            ImportForm {
                csv_data: "  ".to_string(),
                ..complete.clone()
            },
        ] {
            assert!(missing.target(Locale::default()).is_err());
        }
    }

    /// The two posted vectors line up row for row, and the page's one-based
    /// positions become the zero-based indexes a row is read with.
    #[test]
    fn the_posted_rows_pair_up_and_lose_their_offset() {
        let form = ImportForm {
            destination: vec![
                "id:42".to_string(),
                "id:57".to_string(),
                "system:deleted".to_string(),
            ],
            source_position: vec!["3".to_string(), String::new(), "1".to_string()],
            ..ImportForm::default()
        };

        assert_eq!(
            form.rows(),
            vec![
                ("id:42", Some(2)),
                ("id:57", None),
                ("system:deleted", Some(0)),
            ]
        );
    }

    /// Anything that is not a position is "do not import" rather than a guess.
    /// Zero is not a position either: the page counts from 1.
    #[test]
    fn an_unusable_position_means_do_not_import() {
        let form = ImportForm {
            destination: vec!["id:1".to_string(), "id:2".to_string(), "id:3".to_string()],
            source_position: vec!["0".to_string(), "x".to_string(), "-1".to_string()],
            ..ImportForm::default()
        };

        assert!(form.rows().iter().all(|(_, position)| position.is_none()));
    }

    /// A row with no position posted at all is still a row, so the pairing
    /// cannot slide by one.
    #[test]
    fn a_missing_position_does_not_shift_the_rows() {
        let form = ImportForm {
            destination: vec!["id:1".to_string(), "id:2".to_string()],
            source_position: vec!["2".to_string()],
            ..ImportForm::default()
        };

        assert_eq!(form.rows(), vec![("id:1", Some(1)), ("id:2", None)]);
    }

    #[test]
    fn an_ignored_source_row_has_no_destination_assignment() {
        let form = ImportForm {
            destination: vec![String::new(), "id:2".to_string()],
            source_position: vec!["1".to_string(), "2".to_string()],
            ..ImportForm::default()
        };

        assert_eq!(form.rows(), vec![("id:2", Some(1))]);
    }
}
