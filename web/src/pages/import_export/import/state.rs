#[derive(Clone, Debug, Default, serde::Deserialize)]
pub(crate) struct ImportForm {
    #[serde(default)]
    pub profile_name: String,
    #[serde(default)]
    pub table_names: String,
    #[serde(default)]
    pub csv_data: String,
}

pub(crate) struct ImportPageState {
    pub nav: crate::ui::Nav,
    pub catalog: super::super::common::loader::Catalog,
    pub form: ImportForm,
    pub error: Option<String>,
}

impl ImportForm {
    pub(crate) fn targets(&self) -> Result<(String, Vec<String>), String> {
        let profile = self.profile_name.trim();
        if profile.is_empty() {
            return Err("Select a profile.".to_string());
        }
        let tables = self
            .table_names
            .split(',')
            .map(str::trim)
            .filter(|table| !table.is_empty())
            .map(str::to_string)
            .collect::<Vec<_>>();
        if tables.is_empty() {
            return Err("Enter at least one target table.".to_string());
        }
        if self.csv_data.trim().is_empty() {
            return Err("Choose a CSV file or paste CSV data.".to_string());
        }
        Ok((profile.to_string(), tables))
    }
}
