#[derive(Debug, Default, serde::Deserialize)]
pub(crate) struct AdminSelection {
    #[serde(default)]
    pub profile: String,
    #[serde(default)]
    pub table: String,
}

#[derive(Debug)]
pub(crate) struct AdminPageState {
    pub nav: crate::ui::Nav,
    pub profiles: Vec<ProfileView>,
    pub selected_profile: Option<String>,
    pub tables: Vec<TableView>,
    pub selected_table: Option<String>,
    pub columns: Vec<ColumnView>,
    pub can_manage_tables: bool,
    pub can_manage_scripts: bool,
    pub can_manage_validations: bool,
    pub can_manage_permissions: bool,
    pub can_export: bool,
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
    pub quantity_ledger: bool,
}

impl ColumnView {
    /// The badge list rendered under each column name.
    pub(crate) fn flags(&self) -> Vec<&'static str> {
        let mut flags = Vec::new();
        if self.primary_key {
            flags.push("primary key");
        }
        flags.push(if self.nullable { "nullable" } else { "required" });
        if self.quantity_ledger {
            flags.push("quantity ledger");
        }
        flags
    }
}

#[derive(Debug)]
pub(crate) enum LoadError {
    Unauthenticated,
    Forbidden,
    InvalidSelection(String),
    Backend(String),
}
