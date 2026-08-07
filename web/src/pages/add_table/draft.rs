//! The Add-table draft and its rules.
//!
//! This is a port of the TUI client's `pages/add_table/data.rs` core mechanics
//! with the terminal-specific parts removed (`ratatui` cursors, the canvas
//! `DataProvider` projection, and the `tr!` i18n macro). Every rule below —
//! canonicalisation, field visibility and validation — matches the client so
//! the two frontends accept and reject exactly the same table definitions.
//!
//! What a *column* may be is not here: that is [`crate::schema`], which the
//! append screen in `admin/table_definition` shares. This module is only what
//! is true of a table being created — its profile, its name, its links, and
//! what identifies one of its rows.

use crate::{
    definitions::table_definition::{
        PostTableDefinitionRequest, TableLink as ProtoTableLink,
    },
    schema::{ColumnCatalog, ColumnDraft, proto_columns, validate_identifier},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum LinkMode {
    #[default]
    None,
    Optional,
    Required,
}

impl LinkMode {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Optional => "optional",
            Self::Required => "required",
        }
    }

    /// Cycles none → optional → required → none, as `Select` does in the TUI.
    pub(crate) fn next(self) -> Self {
        match self {
            Self::None => Self::Optional,
            Self::Optional => Self::Required,
            Self::Required => Self::None,
        }
    }

    pub(crate) fn from_label(value: &str) -> Self {
        match value.trim() {
            "optional" => Self::Optional,
            "required" => Self::Required,
            _ => Self::None,
        }
    }

    pub(crate) fn is_active(self) -> bool {
        !matches!(self, Self::None)
    }

    pub(crate) fn is_required(self) -> bool {
        matches!(self, Self::Required)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LinkDefinition {
    pub linked_table_name: String,
    pub mode: LinkMode,
}

/// One row of the "Table definition preview" — the schema as it will exist.
pub(crate) struct PreviewRow {
    pub mark: String,
    pub column: String,
    pub data_type: String,
    pub option: String,
    pub source: String,
}

/// The whole Add-table page state, minus presentation.
#[derive(Clone, Debug, Default)]
pub(crate) struct TableDraft {
    /// Profile this table belongs to when an existing one was picked.
    pub profile_name: String,
    /// Profile name typed in when creating a new profile.
    pub profile_name_input: String,
    pub creating_new_profile: bool,
    pub accounting_currency: String,

    pub table_name: String,

    /// The column panel: the pending column and the ones already described.
    pub columns: ColumnDraft,

    pub links: Vec<LinkDefinition>,
    /// Columns identifying a row to users, in the order they are shown.
    /// Empty means rows are identified by their id alone.
    pub row_display_columns: Vec<String>,

    /// Tables already defined in the target profile — a new table may not
    /// reuse one of these names.
    pub existing_profile_tables: Vec<String>,
}

impl TableDraft {
    /// A draft for a brand-new page load, matching the client's defaults. The
    /// column panel's vocabulary is filled in by the loader, which is the only
    /// thing that knows it.
    pub(crate) fn new() -> Self {
        Self {
            accounting_currency: "EUR".to_string(),
            columns: ColumnDraft::new(ColumnCatalog::default()),
            ..Self::default()
        }
    }

    // ---- field visibility (the same rules the TUI canvas applies) --------

    pub(crate) fn show_profile_name_input(&self) -> bool {
        self.creating_new_profile
    }

    pub(crate) fn show_accounting_currency(&self) -> bool {
        self.creating_new_profile
    }

    // ---- mutations -------------------------------------------------------

    /// Removes one column, and drops it from the display columns with it.
    pub(crate) fn remove_column(&mut self, index: usize) -> Result<String, String> {
        let removed = self.columns.remove(index)?;
        self.row_display_columns
            .retain(|display| display != &removed.name);
        Ok(format!("Column `{}` removed.", removed.name))
    }

    pub(crate) fn cycle_link_mode(&mut self, index: usize) {
        if let Some(link) = self.links.get_mut(index) {
            link.mode = link.mode.next();
        }
    }

    /// Adds or removes one display-column candidate.
    ///
    /// Index 0 is `id`, which is not a display column of its own: choosing it
    /// clears the list, since an empty list already means "identified by id".
    /// Any other index toggles that column, appending so the order columns were
    /// chosen in is the order they are shown in.
    pub(crate) fn toggle_row_display_candidate(&mut self, index: usize) {
        if index == 0 {
            self.row_display_columns.clear();
            return;
        }
        // A compound column leaves no column of its own name behind, so it can
        // never identify a row; `row_display_candidates` does not offer one.
        if !self.columns.is_indexable(index - 1) {
            return;
        }
        let Some(column) = self
            .columns
            .added
            .get(index - 1)
            .map(|column| column.name.clone())
        else {
            return;
        };
        match self
            .row_display_columns
            .iter()
            .position(|display| *display == column)
        {
            Some(position) => {
                self.row_display_columns.remove(position);
            }
            None => self.row_display_columns.push(column),
        }
    }

    /// Rebuilds the link list from the tables available in the target profile,
    /// keeping whatever mode each surviving link already had.
    pub(crate) fn set_available_relation_tables(&mut self, table_names: Vec<String>) {
        let previous_modes = self
            .links
            .iter()
            .map(|link| (link.linked_table_name.clone(), link.mode))
            .collect::<std::collections::HashMap<_, _>>();

        self.links = table_names
            .into_iter()
            .filter(|table_name| table_name != &self.table_name)
            .map(|linked_table_name| LinkDefinition {
                mode: previous_modes
                    .get(&linked_table_name)
                    .copied()
                    .unwrap_or(LinkMode::None),
                linked_table_name,
            })
            .collect();
    }

    // ---- derived state ---------------------------------------------------

    /// The profile name to validate and persist: the typed input while creating
    /// a new profile, otherwise the profile that was picked.
    pub(crate) fn effective_profile_name(&self) -> String {
        if self.creating_new_profile {
            self.profile_name_input.trim().to_string()
        } else {
            self.profile_name.clone()
        }
    }

    pub(crate) fn table_name_conflicts(&self) -> bool {
        !self.table_name.is_empty()
            && self
                .existing_profile_tables
                .iter()
                .any(|name| name == &self.table_name)
    }

    /// Position of `column` among the display columns, counting from 1.
    pub(crate) fn row_display_position(&self, column: &str) -> Option<usize> {
        self.row_display_columns
            .iter()
            .position(|display| display == column)
            .map(|index| index + 1)
    }

    /// The schema as it will exist: system columns, relation columns, then the
    /// user's own. Mirrors the client's preview pane.
    pub(crate) fn preview_rows(&self) -> Vec<PreviewRow> {
        let mut rows = vec![
            PreviewRow {
                mark: if self.row_display_columns.is_empty() {
                    "[x]".to_string()
                } else {
                    "[ ]".to_string()
                },
                column: "id".to_string(),
                data_type: "BIGSERIAL".to_string(),
                option: "primary key".to_string(),
                source: "system".to_string(),
            },
            PreviewRow {
                mark: String::new(),
                column: "deleted".to_string(),
                data_type: "BOOLEAN".to_string(),
                option: "default false".to_string(),
                source: "system".to_string(),
            },
        ];

        for link in self.links.iter().filter(|link| link.mode.is_active()) {
            rows.push(PreviewRow {
                mark: String::new(),
                column: format!("{}_id", link.linked_table_name),
                data_type: "BIGINT".to_string(),
                option: if link.mode.is_required() {
                    "required".to_string()
                } else {
                    "optional".to_string()
                },
                source: "relation".to_string(),
            });
        }

        for column in &self.columns.added {
            rows.push(PreviewRow {
                mark: self
                    .row_display_position(&column.name)
                    .map(|position| format!("[{position}]"))
                    .unwrap_or_else(|| "[ ]".to_string()),
                column: column.name.clone(),
                data_type: column.data_type.clone(),
                option: column.option_label(),
                source: "user".to_string(),
            });
        }

        rows.push(PreviewRow {
            mark: String::new(),
            column: "created_at".to_string(),
            data_type: "TIMESTAMPTZ".to_string(),
            option: "current time".to_string(),
            source: "system".to_string(),
        });
        rows
    }

    // ---- validation and submission ---------------------------------------

    /// Every check the client runs before it will save.
    pub(crate) fn validate(&self) -> Result<(), String> {
        let profile_name = self.effective_profile_name();
        if self.creating_new_profile && profile_name.is_empty() {
            return Err("Enter a name for the new profile.".to_string());
        }
        if let Some(error) = validate_identifier(&profile_name, "Profile name", false) {
            return Err(error);
        }
        if let Some(error) = validate_accounting_currency(self) {
            return Err(error);
        }
        if let Some(error) = validate_identifier(self.table_name.trim(), "Table name", true) {
            return Err(error);
        }
        if self.table_name_conflicts() {
            return Err(format!(
                "A table named `{}` already exists in profile `{}`.",
                self.table_name, profile_name
            ));
        }
        if self.columns.is_empty() {
            return Err("Add at least one column before saving.".to_string());
        }
        self.columns.validate()
    }

    pub(crate) fn into_request(mut self) -> Result<PostTableDefinitionRequest, String> {
        self.table_name = self.table_name.trim().to_string();
        self.validate()?;

        Ok(PostTableDefinitionRequest {
            table_name: self.table_name.clone(),
            profile_name: self.effective_profile_name(),
            columns: proto_columns(&self.columns.added),
            indexes: self.columns.selected_index_names(),
            links: self
                .links
                .iter()
                .filter(|link| link.mode.is_active())
                .map(|link| ProtoTableLink {
                    linked_table_name: link.linked_table_name.clone(),
                    required: link.mode.is_required(),
                    name: link.linked_table_name.clone(),
                })
                .collect(),
            accounting_currency: if self.creating_new_profile {
                self.accounting_currency.trim().to_ascii_uppercase()
            } else {
                String::new()
            },
            row_display_columns: self.row_display_columns.clone(),
        })
    }
}

pub(crate) fn validate_accounting_currency(draft: &TableDraft) -> Option<String> {
    if !draft.creating_new_profile {
        return None;
    }
    let currency = draft.accounting_currency.to_ascii_uppercase();
    if rusty_money::iso::find(&currency).is_none() {
        return Some("Accounting currency must be a three-letter ISO-4217 code".to_string());
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::{ColumnDefinition, MoneyMode};

    fn draft_with_column(name: &str, data_type: &str) -> TableDraft {
        let mut draft = TableDraft::new();
        // The loader fills this in from the backend; a draft under test gets
        // the same vocabulary directly.
        draft.columns.catalog = crate::schema::tests::catalog();
        draft.profile_name = "billing".to_string();
        draft.table_name = "invoice".to_string();
        draft.columns.added.push(ColumnDefinition {
            name: name.to_string(),
            data_type: data_type.to_string(),
            indexed: false,
            quantity_ledger: false,
            money_mode: MoneyMode::Exact,
            currency: if matches!(data_type, "money" | "accounting") {
                "EUR".to_string()
            } else {
                String::new()
            },
        });
        draft
    }

    #[test]
    fn new_profile_accounting_currency_must_exist_in_the_iso_registry() {
        let mut draft = draft_with_column("total", "int");
        draft.creating_new_profile = true;
        draft.profile_name_input = "billing".to_string();

        draft.accounting_currency = "AAA".to_string();
        assert!(draft.validate().is_err());

        draft.accounting_currency = "eur".to_string();
        assert!(draft.validate().is_ok());
        assert_eq!(draft.into_request().unwrap().accounting_currency, "EUR");
    }

    #[test]
    fn existing_profile_sends_no_accounting_currency() {
        let draft = draft_with_column("total", "int");
        let request = draft.into_request().unwrap();

        assert_eq!(request.accounting_currency, "");
        assert_eq!(request.profile_name, "billing");
    }

    #[test]
    fn duplicate_table_names_in_the_profile_are_refused() {
        let mut draft = draft_with_column("total", "int");
        draft.existing_profile_tables = vec!["invoice".to_string()];

        assert!(draft.validate().is_err());
    }

    #[test]
    fn reserved_profile_names_are_refused() {
        let mut draft = draft_with_column("total", "int");
        draft.profile_name = "pg_catalog".to_string();

        assert!(draft.validate().is_err());
    }

    #[test]
    fn a_table_with_no_columns_is_refused() {
        let mut draft = draft_with_column("total", "int");
        draft.remove_column(0).unwrap();

        assert!(draft.validate().is_err());
    }

    #[test]
    fn links_keep_their_mode_when_the_table_list_is_reloaded() {
        let mut draft = draft_with_column("total", "int");
        draft.set_available_relation_tables(vec!["customer".into(), "project".into()]);
        draft.cycle_link_mode(0); // none -> optional
        draft.cycle_link_mode(0); // optional -> required

        draft.set_available_relation_tables(vec![
            "customer".into(),
            "project".into(),
            "address".into(),
        ]);

        assert_eq!(draft.links[0].mode, LinkMode::Required);
        assert_eq!(draft.links[2].mode, LinkMode::None);

        let request = draft.into_request().unwrap();
        assert_eq!(request.links.len(), 1);
        assert_eq!(request.links[0].linked_table_name, "customer");
        assert!(request.links[0].required);
    }

    #[test]
    fn a_table_never_links_to_itself() {
        let mut draft = draft_with_column("total", "int");
        draft.set_available_relation_tables(vec!["invoice".into(), "customer".into()]);

        assert_eq!(draft.links.len(), 1);
        assert_eq!(draft.links[0].linked_table_name, "customer");
    }

    #[test]
    fn row_display_columns_toggle_in_the_order_they_were_chosen() {
        let mut draft = draft_with_column("number", "text");
        draft.columns.added.push(ColumnDefinition {
            name: "issued_on".to_string(),
            data_type: "date".to_string(),
            indexed: false,
            quantity_ledger: false,
            money_mode: MoneyMode::Exact,
            currency: String::new(),
        });

        draft.toggle_row_display_candidate(2); // issued_on
        draft.toggle_row_display_candidate(1); // number
        assert_eq!(draft.row_display_columns, vec!["issued_on", "number"]);
        assert_eq!(draft.row_display_position("number"), Some(2));

        // Index 0 is `id`: choosing it clears the list.
        draft.toggle_row_display_candidate(0);
        assert!(draft.row_display_columns.is_empty());
    }

    /// A compound column expands into schema-managed companions, so there is
    /// no column of that name for a row to be identified by — the builder does
    /// not offer it, and a crafted post cannot choose it either.
    #[test]
    fn a_compound_column_never_identifies_a_row() {
        let mut draft = draft_with_column("number", "text");
        draft.columns.added.push(ColumnDefinition {
            name: "accounting".to_string(),
            data_type: "accounting".to_string(),
            indexed: false,
            quantity_ledger: false,
            money_mode: MoneyMode::Exact,
            currency: "EUR".to_string(),
        });

        draft.toggle_row_display_candidate(2);

        assert!(draft.row_display_columns.is_empty());
    }

    #[test]
    fn removing_a_column_drops_it_from_the_display_columns() {
        let mut draft = draft_with_column("number", "text");
        draft.toggle_row_display_candidate(1);
        assert_eq!(draft.row_display_columns, vec!["number"]);

        draft.remove_column(0).unwrap();
        assert!(draft.row_display_columns.is_empty());
    }

    #[test]
    fn the_preview_shows_system_relation_and_user_columns() {
        let mut draft = draft_with_column("number", "text");
        draft.set_available_relation_tables(vec!["customer".into()]);
        draft.cycle_link_mode(0);

        let rows = draft.preview_rows();
        let columns = rows
            .iter()
            .map(|row| row.column.as_str())
            .collect::<Vec<_>>();

        assert_eq!(
            columns,
            vec!["id", "deleted", "customer_id", "number", "created_at"]
        );
        assert_eq!(rows[2].option, "optional");
        // No display column chosen, so `id` identifies the row.
        assert_eq!(rows[0].mark, "[x]");
    }

    #[test]
    fn indexed_columns_become_the_index_list() {
        let mut draft = draft_with_column("number", "text");
        draft.columns.toggle_indexed(0);

        assert_eq!(draft.into_request().unwrap().indexes, vec!["number"]);
    }
}
