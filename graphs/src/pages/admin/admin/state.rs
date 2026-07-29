#[derive(Debug, Default, serde::Deserialize)]
pub(crate) struct AdminSelection {
    #[serde(default)]
    pub profile: String,
    #[serde(default)]
    pub table: String,
}

#[derive(Debug)]
pub(crate) struct AdminPageState {
    pub role: String,
    pub profiles: Vec<ProfileView>,
    pub selected_profile: Option<String>,
    pub tables: Vec<TableView>,
    pub selected_table: Option<String>,
    pub columns: Vec<ColumnView>,
}

#[derive(Debug)]
pub(crate) struct ProfileView {
    pub name: String,
    pub table_count: usize,
}

#[derive(Debug)]
pub(crate) struct TableView {
    pub name: String,
    pub depends_on: Vec<String>,
    pub row_display_columns: Vec<String>,
}

#[derive(Debug)]
pub(crate) struct ColumnView {
    pub name: String,
    pub data_type: String,
    pub nullable: bool,
    pub primary_key: bool,
    pub recompute_on_dependency_change: bool,
}

#[derive(Debug)]
pub(crate) enum LoadError {
    Unauthenticated,
    Forbidden,
    InvalidSelection(String),
    Backend(String),
}
