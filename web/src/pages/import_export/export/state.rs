#[derive(Clone, Debug, Default, serde::Deserialize)]
pub(crate) struct ExportForm {
    #[serde(default)]
    pub profile_name: String,
    #[serde(default)]
    pub table_names: String,
}

pub(crate) struct ExportPageState {
    pub nav: crate::ui::Nav,
    pub catalog: super::super::common::loader::Catalog,
}

impl ExportForm {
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
            return Err("Enter at least one table.".to_string());
        }
        Ok((profile.to_string(), tables))
    }
}
