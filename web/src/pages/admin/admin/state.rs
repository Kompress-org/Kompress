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
    /// The profile the shared tables are stored in, as the profile tree
    /// reports it. The page never spells the name itself.
    pub shared_profile: String,
    pub selected_profile: Option<String>,
    pub tables: Vec<TableView>,
    pub selected_table: Option<String>,
    pub columns: Vec<ColumnView>,
    pub can_manage_tables: bool,
    pub can_manage_scripts: bool,
    pub can_manage_validations: bool,
    /// The two transfer pages are separate actions with separate permissions:
    /// loading rows needs `insert`, taking them out needs `read`, and a role
    /// with one of them is not offered the other.
    pub can_import: bool,
    pub can_export: bool,
    /// Whether the exchange-rate pipeline is visible to this caller. Not a
    /// structural area: it is granted through the exchange-rate object, like the
    /// conversions it reports on.
    pub can_exchange_rates: bool,
}

impl AdminPageState {
    /// Whether the pane is pointed at the global scope rather than a profile.
    pub(crate) fn is_global(&self) -> bool {
        self.selected_profile.as_deref() == Some(self.shared_profile.as_str())
    }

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

    /// The "{n} user · {n} system" count line above the column list.
    pub(crate) fn column_counts_label(&self, locale: &crate::i18n::Locale) -> String {
        crate::tr!(
            *locale,
            "admin-column-counts",
            "user" => self.user_columns().len() as i64,
            "system" => self.system_columns().len() as i64,
        )
    }
}

/// One entry in the Profiles pane: a real profile, or the global scope the
/// shared tables live in.
#[derive(Debug)]
pub(crate) struct ProfileView {
    /// What the pane shows.
    pub label: String,
    /// What the pane posts as `?profile=`.
    pub scope: String,
    pub table_count: usize,
    pub global: bool,
}

impl ProfileView {
    /// "3 tables" in the request's language, with the correct plural form.
    pub(crate) fn table_count_label(&self, locale: &crate::i18n::Locale) -> String {
        crate::tr!(*locale, "admin-table-count", "count" => self.table_count as i64)
    }
}

#[derive(Debug)]
pub(crate) struct TableView {
    pub name: String,
    pub depends_on: Vec<String>,
    pub row_display_columns: Vec<String>,
    pub table_kind: crate::definitions::table_definition::ManagedTableKind,
}

impl TableView {
    /// System tables are backend-managed: the server refuses every structural
    /// write on them, so the pane offers none of the action links for one.
    pub(crate) fn is_system(&self) -> bool {
        self.table_kind == crate::definitions::table_definition::ManagedTableKind::System
    }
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
    pub(crate) fn flags(&self, locale: &crate::i18n::Locale) -> Vec<String> {
        let mut flags = Vec::new();
        if self.system {
            flags.push(crate::tr!(*locale, "column-flag-system"));
        }
        if self.primary_key {
            flags.push(crate::tr!(*locale, "column-flag-primary-key"));
        }
        flags.push(if self.nullable {
            crate::tr!(*locale, "column-flag-nullable")
        } else {
            crate::tr!(*locale, "column-flag-required")
        });
        if self.quantity_ledger {
            flags.push(crate::tr!(
                *locale,
                "column-flag-quantity-ledger"
            ));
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
