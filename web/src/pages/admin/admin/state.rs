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
    pub can_export: bool,
}

impl AdminPageState {
    /// The columns the user defined, in the order the backend reported them.
    /// The columns pane renders these first.
    pub(crate) fn user_columns(&self) -> Vec<&ColumnView> {
        self.columns.iter().filter(|column| !column.system).collect()
    }

    /// The columns the server puts on every managed table. They are hidden
    /// everywhere else, so they trail the user's own here.
    pub(crate) fn system_columns(&self) -> Vec<&ColumnView> {
        self.columns.iter().filter(|column| column.system).collect()
    }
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
    /// The server named this column, not the user. Ordinary screens never show
    /// it, so the admin panel is the only place it is visible.
    pub system: bool,
}

impl ColumnView {
    /// The badge list rendered under each column name.
    pub(crate) fn flags(&self) -> Vec<&'static str> {
        let mut flags = Vec::new();
        if self.system {
            flags.push("system");
        }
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
