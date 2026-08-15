use crate::{i18n::Locale, tr};

#[derive(Clone, Debug, Default, serde::Deserialize)]
pub(crate) struct ExportForm {
    #[serde(default)]
    pub profile_name: String,
    /// One entry per checked table. The form posts the key once per checked
    /// box, which only `axum_extra`'s `Form` decodes into a `Vec`.
    #[serde(default)]
    pub table_names: Vec<String>,
    /// An unchecked checkbox is not posted at all, so its absence is the
    /// `false` and any value it does carry is the `true`.
    #[serde(default)]
    pub include_system_columns: Option<String>,
}

pub(crate) struct ExportPageState {
    pub nav: crate::ui::Nav,
    pub catalog: super::super::common::loader::Catalog,
}

impl ExportForm {
    pub(crate) fn targets(&self, locale: Locale) -> Result<(String, Vec<String>), String> {
        let profile = self.profile_name.trim();
        if profile.is_empty() {
            return Err(tr!(locale, "export-err-select-profile"));
        }
        let tables = self
            .table_names
            .iter()
            .map(|table| table.trim())
            .filter(|table| !table.is_empty())
            .map(str::to_string)
            .collect::<Vec<_>>();
        if tables.is_empty() {
            return Err(tr!(locale, "export-err-tables-required"));
        }
        Ok((profile.to_string(), tables))
    }

    /// Whether the download carries the system columns as well.
    pub(crate) fn include_system_columns(&self) -> bool {
        self.include_system_columns.is_some()
    }
}
