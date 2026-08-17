use crate::{i18n::Locale, tr};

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
    /// One entry per writable destination column, in the order the mapping step
    /// renders them: the column's stable identity, not its name. See
    /// [`DestinationKey`](super::destination::DestinationKey).
    ///
    /// Posted once per row, which only `axum_extra`'s `Form` decodes into a
    /// `Vec`.
    #[serde(default)]
    pub destination: Vec<String>,
    /// The source position chosen for the destination at the same index, from
    /// 1; empty means "do not import". The two vectors are filled in document
    /// order, so they line up row for row.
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
    /// One row per writable destination column. A destination cannot be filled
    /// twice because it appears exactly once.
    pub rows: Vec<MappingRow>,
    /// The file's columns, as they are offered in every picker.
    pub sources: Vec<SourceOption>,
    pub source_rows: usize,
}

/// One destination column, asking where its value comes from.
pub(crate) struct MappingRow {
    /// The stable identity, for the hidden field.
    pub key: String,
    /// The name the table shows, and the name the prepared header will use.
    pub name: String,
    pub required: bool,
    /// The chosen source position as the form carries it — one-based, empty for
    /// "do not import".
    pub chosen: String,
    /// The first data row's value at the chosen position, so the row shows what
    /// it is actually going to import.
    pub example: String,
}

impl MappingRow {
    /// Whether this row takes `option`'s position, for re-rendering the picker
    /// with the user's own answer selected.
    pub(crate) fn takes(&self, option: &SourceOption) -> bool {
        self.chosen == option.position.to_string()
    }
}

/// One column of the uploaded file, as the pickers offer it.
pub(crate) struct SourceOption {
    /// One-based, which is how the page counts and how the form posts.
    pub position: usize,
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
}
