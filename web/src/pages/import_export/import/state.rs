use crate::{i18n::Locale, tr};

use super::prepare::SourceMode;

/// Every field the import form carries, at every step.
///
/// The whole preparation is one form posted back and forth: the page keeps no
/// server-side session, so each step re-renders the fields the next one needs
/// and the user can go back without losing what they chose.
#[derive(Clone, Debug, Default, serde::Deserialize)]
pub(crate) struct ImportForm {
    #[serde(default)]
    pub profile_name: String,
    /// One table. An import writes into one table, and a file for two tables is
    /// two prepared imports rather than one file with a second header row.
    #[serde(default)]
    pub table_name: String,
    /// `header`, `data` or `template` — see [`SourceMode`]. Kept as text so an
    /// unrecognised value is a message rather than a form rejection.
    #[serde(default)]
    pub source_mode: String,
    #[serde(default)]
    pub csv_data: String,
    /// The destination chosen for each source position, in position order, one
    /// entry per position; empty means "ignore". Posted once per `<select>`,
    /// which only `axum_extra`'s `Form` decodes into a `Vec`.
    #[serde(default)]
    pub mapping: Vec<String>,
    /// Every destination column in the order the template step has them
    /// arranged, chosen or not, so the arrangement survives a re-render.
    #[serde(default)]
    pub template_order: Vec<String>,
    /// The columns ticked in the template step, which the checkboxes post in
    /// the arranged order — so this *is* the generated header.
    #[serde(default)]
    pub template_columns: Vec<String>,
    /// `up` or `down` when a move button posted, with `index` naming the row.
    #[serde(default)]
    pub action: Option<String>,
    #[serde(default)]
    pub index: Option<usize>,
}

impl ImportForm {
    pub(crate) fn mode(&self, locale: Locale) -> Result<SourceMode, String> {
        if self.source_mode.is_empty() {
            return Ok(SourceMode::default());
        }
        SourceMode::parse(locale, &self.source_mode)
    }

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
        if self.mode(locale)?.reads_a_file() && self.csv_data.trim().is_empty() {
            return Err(tr!(locale, "import-err-csv-required"));
        }
        Ok((profile.to_string(), table.to_string()))
    }

    /// Whether `name` is the table the form has selected.
    pub(crate) fn is_table(&self, name: &str) -> bool {
        self.table_name == name
    }

    /// Whether the radio for `mode` is the one selected, for re-rendering the
    /// choice the user made.
    pub(crate) fn is_mode(&self, mode: &str) -> bool {
        if self.source_mode.is_empty() {
            return mode == SourceMode::default().as_str();
        }
        self.source_mode == mode
    }
}

/// Which of the preparation's steps the page is showing.
///
/// One page, three stops: say what the source is, say where each position goes,
/// then look at the result before anything is written.
pub(crate) enum Step {
    /// Choose the destination table and describe the source.
    Source,
    /// Point each source position at a destination column.
    Mapping(MappingStep),
    /// Pick and arrange destination columns, and take away the header.
    Template(TemplateStep),
    /// The prepared import, as it will be sent.
    Preview(PreviewStep),
}

pub(crate) struct MappingStep {
    pub table_name: String,
    /// The destinations to offer, in the order the table declares them.
    pub columns: Vec<String>,
    pub rows: Vec<MappingRow>,
    pub source_rows: usize,
    /// Whether the source stated a header, so the table can show that column at
    /// all — and say that it decides nothing.
    pub has_source_names: bool,
}

/// One source position, and what the user has pointed it at.
pub(crate) struct MappingRow {
    /// Numbered from 1, the way the source is read by a person.
    pub position: usize,
    /// What the source called this position, when it said. Orientation only.
    pub source_name: Option<String>,
    /// The first data row's value here — usually the fastest way to recognise
    /// which column this is.
    pub example: String,
    /// The chosen destination, empty for "ignore".
    pub target: String,
}

impl MappingRow {
    /// Whether this position is pointed at `column`, for re-rendering the
    /// picker with the user's own answer selected.
    pub(crate) fn targets(&self, column: &str) -> bool {
        self.target == column
    }
}

pub(crate) struct TemplateStep {
    pub table_name: String,
    pub rows: Vec<TemplateRow>,
    /// The generated header as it stands, empty when nothing is ticked.
    pub header: String,
    pub chosen: usize,
}

pub(crate) struct TemplateRow {
    /// Position in the arrangement, from 0, for the move buttons.
    pub index: usize,
    pub name: String,
    pub chosen: bool,
    /// Declared `NOT NULL`, so leaving it out of the template is likely to
    /// produce rows the server refuses.
    pub required: bool,
    pub first: bool,
    pub last: bool,
}

pub(crate) struct PreviewStep {
    pub table_name: String,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    /// Rows the preview does not show, so a large file says how large.
    pub hidden_rows: usize,
    pub source_rows: usize,
    /// Source positions written nowhere, labelled with the source's own name
    /// when it gave one.
    pub ignored: Vec<String>,
    /// Destination columns this import does not write.
    pub omitted: Vec<String>,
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

    /// A template needs no file, so the form does not insist on one — and the
    /// other two modes do.
    #[test]
    fn only_a_file_import_needs_a_file() {
        let form = ImportForm {
            profile_name: "acme".to_string(),
            table_name: "customers".to_string(),
            source_mode: "template".to_string(),
            ..ImportForm::default()
        };
        assert_eq!(
            form.target(Locale::default()).unwrap(),
            ("acme".to_string(), "customers".to_string())
        );

        let form = ImportForm {
            source_mode: "data".to_string(),
            ..form
        };
        assert!(form.target(Locale::default()).is_err());
    }

    /// The default is a file with a header, and the radio renders as such
    /// before anything has been posted.
    #[test]
    fn the_source_mode_defaults_to_a_header_file() {
        let form = ImportForm::default();
        assert_eq!(form.mode(Locale::default()).unwrap(), SourceMode::Header);
        assert!(form.is_mode("header"));
        assert!(!form.is_mode("data"));
    }
}
