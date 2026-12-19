//! What each column of a table is, in typed terms both clients render.
//!
//! The record form and grid tag every column with where its value comes from
//! (a link, a formula, a ledger, ...), say whether the user may edit it, and
//! show its formula, inputs, validation rules and carry rule. This module
//! works all of that out once from the server's schema messages, so the TUI
//! and the GUI never classify a column differently. It produces data only;
//! each client owns the localized words it shows for it.

pub mod builder;
pub mod model;

pub use builder::{
    build_table_column_info, downstream_script_targets, link_display_key, parse_link_display_key,
    rate_group_source, script_reads_column,
};
pub use common::steel::formula::{formula_preview, preview_equation, readable_formula};
pub use model::{
    BooleanLedgerOperator, ChildReferenceInfo, ColumnCarryRule, ColumnInfo, ColumnLinkMode,
    ColumnScriptInfo, ColumnValidationRules, FieldEditability, FieldFilterCategory,
    FieldOriginKind, LedgerSourceInfo, LedgerTargetInfo, LinkedValueSource, ScriptInputKind,
    SourceScriptInfo,
};

#[cfg(test)]
mod tests;
