use crate::{i18n::Locale, tr};

#[derive(Clone, Debug, Default, serde::Deserialize)]
pub(crate) struct ImportForm {
    #[serde(default)]
    pub profile_name: String,
    /// One entry per checked table. The form posts the key once per checked
    /// box, which only `axum_extra`'s `Form` decodes into a `Vec`.
    #[serde(default)]
    pub table_names: Vec<String>,
    #[serde(default)]
    pub csv_data: String,
    /// Whether a system column in the file is written rather than left to the
    /// server. Only `deleted` can be: see
    /// [`IMPORTABLE_SYSTEM_COLUMNS`](super::super::common::schema::IMPORTABLE_SYSTEM_COLUMNS).
    /// An unchecked box is not posted at all, so its absence is the `false`.
    #[serde(default)]
    pub import_system_columns: Option<String>,
}

pub(crate) struct ImportPageState {
    pub nav: crate::ui::Nav,
    pub catalog: super::super::common::loader::Catalog,
    pub form: ImportForm,
    pub error: Option<String>,
}

impl ImportForm {
    pub(crate) fn import_system_columns(&self) -> bool {
        self.import_system_columns.is_some()
    }

    pub(crate) fn targets(&self, locale: Locale) -> Result<(String, Vec<String>), String> {
        let profile = self.profile_name.trim();
        if profile.is_empty() {
            return Err(tr!(locale, "import-err-select-profile"));
        }
        let tables = self
            .table_names
            .iter()
            .map(|table| table.trim())
            .filter(|table| !table.is_empty())
            .map(str::to_string)
            .collect::<Vec<_>>();
        if tables.is_empty() {
            return Err(tr!(locale, "import-err-tables-required"));
        }
        if self.csv_data.trim().is_empty() {
            return Err(tr!(locale, "import-err-csv-required"));
        }
        Ok((profile.to_string(), tables))
    }
}
