//! Closed vocabulary. Unknown strings fail with a constant error, never their input.
use serde::{Deserialize, Deserializer, Serialize};
use std::{fmt, str::FromStr};
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InvalidId;
impl fmt::Display for InvalidId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("unknown guide identifier")
    }
}
impl std::error::Error for InvalidId {}
macro_rules! vocabulary {
    ($name:ident { $($variant:ident => $value:literal),+ $(,)? }) => {
        #[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize)]
        #[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
        pub enum $name { $(#[serde(rename = $value)] $variant),+ }
        impl $name {
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];
            pub const fn as_str(self) -> &'static str { match self { $(Self::$variant => $value),+ } }
        }
        impl FromStr for $name {
            type Err = InvalidId;
            fn from_str(value: &str) -> Result<Self, InvalidId> { match value { $($value => Ok(Self::$variant),)+ _ => Err(InvalidId) } }
        }
        impl fmt::Display for $name { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str(self.as_str()) } }
        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                let value = String::deserialize(d)?;
                value.parse().map_err(|_| serde::de::Error::custom("unknown guide identifier"))
            }
        }
    };
}
vocabulary! {
    ClientKind {
        Tui => "tui",
        Gui => "gui",
    }
}
vocabulary! {
    PageKind {
        Welcome => "welcome",
        Connections => "connections",
        Intro => "intro",
        Auth => "auth",
        Login => "login",
        Register => "register",
        ChangePassword => "change_password",
        SshAuth => "ssh_auth",
        Security => "security",
        Admin => "admin",
        NonAdmin => "non_admin",
        Print => "print",
        PrintPreview => "print_preview",
        AddValidation => "add_validation",
        AddValidationSet => "add_validation_set",
        AddValidationRule => "add_validation_rule",
        AddValidationRulePicker => "add_validation_rule_picker",
        AddLogic => "add_logic",
        AddTable => "add_table",
        Import => "import",
        Export => "export",
        TableForm => "table_form",
        Accounting => "accounting",
        Preview => "preview",
        Scratch => "scratch",
        Home => "home",
        Tables => "tables",
        DataEntrySettings => "data_entry_settings",
        KeybindingDiagnostics => "keybinding_diagnostics",
        Settings => "settings",
        Documents => "documents",
        History => "history",
        Permissions => "permissions",
        PostingTemplates => "posting_templates",
        TableSettings => "table_settings",
        ProfileSettings => "profile_settings",
        CreateTable => "create_table",
        Logic => "logic",
        Validation => "validation",
        ExchangeRates => "exchange_rates",
        Sales => "sales",
        Eshop => "eshop",
        BankReconciliation => "bank_reconciliation",
        Pricing => "pricing",
        Einvoicing => "einvoicing",
        LegalArchive => "legal_archive",
        Inventory => "inventory",
        Errors => "errors",
        Analytics => "analytics",
        Server => "server",
    }
}
vocabulary! {
    ModeKind {
        General => "general",
        Normal => "normal",
        Insert => "insert",
        Select => "select",
        Command => "command",
        Search => "search",
        Picker => "picker",
        Palette => "palette",
        Intro => "intro",
        Common => "common",
        Global => "global",
    }
}
vocabulary! {
    FocusKind {
        None => "none",
        Button => "button",
        Input => "input",
        Table => "table",
        CommandLine => "command_line",
        Sidebar => "sidebar",
        Menu => "menu",
        Dialog => "dialog",
        Editor => "editor",
    }
}
vocabulary! {
    OverlayKind {
        None => "none",
        Dialog => "dialog",
        Picker => "picker",
        Palette => "palette",
        BufferList => "buffer_list",
        Help => "help",
        Completion => "completion",
    }
}
vocabulary! {
    DestinationId {
        Intro => "intro",
        Table => "table",
        Accounting => "accounting",
        Admin => "admin",
        Security => "security",
        TableDefinition => "table_definition",
        Validation => "validation",
        Scripts => "scripts",
        Roles => "roles",
        Users => "users",
        Profiles => "profiles",
        Modules => "modules",
        Diagnostics => "diagnostics",
        Import => "import",
        Export => "export",
        Welcome => "welcome",
        Connections => "connections",
        Auth => "auth",
        Login => "login",
        Register => "register",
        ChangePassword => "change_password",
        SshAuth => "ssh_auth",
        NonAdmin => "non_admin",
        Print => "print",
        PrintPreview => "print_preview",
        AddValidation => "add_validation",
        AddValidationSet => "add_validation_set",
        AddValidationRule => "add_validation_rule",
        AddValidationRulePicker => "add_validation_rule_picker",
        AddLogic => "add_logic",
        AddTable => "add_table",
        Preview => "preview",
        Home => "home",
        Tables => "tables",
        DataEntrySettings => "data_entry_settings",
        KeybindingDiagnostics => "keybinding_diagnostics",
        Settings => "settings",
        Documents => "documents",
        History => "history",
        Permissions => "permissions",
        PostingTemplates => "posting_templates",
        TableSettings => "table_settings",
        ProfileSettings => "profile_settings",
        CreateTable => "create_table",
        Logic => "logic",
        ExchangeRates => "exchange_rates",
        Sales => "sales",
        Eshop => "eshop",
        BankReconciliation => "bank_reconciliation",
        Pricing => "pricing",
        Einvoicing => "einvoicing",
        LegalArchive => "legal_archive",
        Inventory => "inventory",
        Errors => "errors",
        Analytics => "analytics",
        Server => "server",
    }
}
vocabulary! {
    WorkflowId {
        InspectCurrentLocation => "inspect_current_location",
        ClosePeriod => "close_period",
        ReopenPeriod => "reopen_period",
        ApproveProfile => "approve_profile",
        FullBackup => "full_backup",
        DifferentialBackup => "differential_backup",
        IncrementalBackup => "incremental_backup",
        CheckBackup => "check_backup",
        RestoreDump => "restore_dump",
        CreateTable => "create_table",
        CreateLogic => "create_logic",
        AssignValidation => "assign_validation",
        CreateValidationSet => "create_validation_set",
        CreateValidationRule => "create_validation_rule",
        ConfigureProfile => "configure_profile",
        ConfigureModules => "configure_modules",
        ViewTrialBalance => "view_trial_balance",
        CreateProfile => "create_profile",
        EditTableDefinition => "edit_table_definition",
        EditTablePresentation => "edit_table_presentation",
        CopyTables => "copy_tables",
        DeleteTable => "delete_table",
        ExportBlueprint => "export_blueprint",
        ImportBlueprint => "import_blueprint",
        ReindexTable => "reindex_table",
        ReindexProfile => "reindex_profile",
        CreateDatabase => "create_database",
        RunMigrations => "run_migrations",
        CreateDump => "create_dump",
        SetupBackup => "setup_backup",
        StoreArchiveFile => "store_archive_file",
        BrowseArchive => "browse_archive",
        CreatePeriod => "create_period",
        ViewBookBalances => "view_book_balances",
        ViewDenominationBalances => "view_denomination_balances",
        ViewOpeningBalances => "view_opening_balances",
        InspectJournals => "inspect_journals",
        CloseSingleEntryPeriod => "close_single_entry_period",
        ReopenSingleEntryPeriod => "reopen_single_entry_period",
        PrepareCarryForward => "prepare_carry_forward",
        PostWithTemplate => "post_with_template",
        FinancialStatements => "financial_statements",
        BankImport => "bank_import",
        BankReconcile => "bank_reconcile",
        BankUndoResolution => "bank_undo_resolution",
        GenerateInvoiceDocument => "generate_invoice_document",
        SendEinvoice => "send_einvoice",
        ReceiveEinvoice => "receive_einvoice",
        SalesDocumentTransition => "sales_document_transition",
        InventoryValuationOperation => "inventory_valuation_operation",
        DeleteProfile => "delete_profile",
        ManageRolesAndGrants => "manage_roles_and_grants",
        AssignUserRole => "assign_user_role",
        ResetUserPassword => "reset_user_password",
        RevokeUserSessions => "revoke_user_sessions",
        ViewInternalErrors => "view_internal_errors",
        ImportCsv => "import_csv",
        ExportCsv => "export_csv",
        InspectJournalSource => "inspect_journal_source",
    }
}
vocabulary! {
    StructArea {
        Profile => "profile",
        Table => "table",
        Script => "script",
        Validation => "validation",
        Role => "role",
        User => "user",
        Accounting => "accounting",
        Analytics => "analytics",
        Backup => "backup",
    }
}
vocabulary! {
    PermissionAction {
        Manage => "manage",
        Read => "read",
        Insert => "insert",
        Update => "update",
        Delete => "delete",
        Export => "export",
        Import => "import",
    }
}
vocabulary! {
    ModuleId {
        Accounting => "accounting",
        ExchangeRates => "exchange_rates",
        DocumentsTypst => "documents_typst",
        DocumentsText => "documents_text",
        FinancialReports => "financial_reports",
        PostingTemplates => "posting_templates",
        LegalArchive => "legal_archive",
        Xml => "xml",
        Einvoicing => "einvoicing",
        Eshop => "eshop",
        BankReconciliation => "bank_reconciliation",
        SingleEntryAccounting => "single_entry_accounting",
        Sales => "sales",
        Companies => "companies",
        CompanyDirectory => "company_directory",
        InventoryValuation => "inventory_valuation",
        Pricing => "pricing",
    }
}
vocabulary! {
    BlockReasonKind {
        MissingPermission => "missing_permission",
        ModuleDisabled => "module_disabled",
        PeriodClosedGeneric => "period_closed_generic",
        Precondition => "precondition",
    }
}
vocabulary! {
    PreconditionId {
        LoggedIn => "logged_in",
        ProfileSelected => "profile_selected",
        TableSelected => "table_selected",
        ModuleConfigured => "module_configured",
        PeriodOpen => "period_open",
        PredecessorClosed => "predecessor_closed",
        ProfileApproved => "profile_approved",
        ProfileNotApproved => "profile_not_approved",
        PeriodClosed => "period_closed",
        LatestClosedPeriod => "latest_closed_period",
        AllPeriodsClosed => "all_periods_closed",
        NoBlockingJournals => "no_blocking_journals",
        CloseReviewReady => "close_review_ready",
        BackupConfigured => "backup_configured",
        EmptyInactiveDatabase => "empty_inactive_database",
        ReadableDump => "readable_dump",
        DraftSaved => "draft_saved",
        NoUnsavedEdits => "no_unsaved_edits",
        NoOperationRunning => "no_operation_running",
        // The runtime-selected table/source must authorize the workflow action independently.
        TargetPermissionRequired => "target_permission_required",
        // The caller must outrank the target user/role and may grant only authorized permissions.
        TargetHierarchyRequired => "target_hierarchy_required",
    }
}
vocabulary! {
    ConfirmationId {
        ConfirmSave => "confirm_save",
        ConfirmDelete => "confirm_delete",
        ConfirmImport => "confirm_import",
        ConfirmExport => "confirm_export",
        ConfirmPeriodClose => "confirm_period_close",
        ConfirmPeriodReopen => "confirm_period_reopen",
        ConfirmProfileApproval => "confirm_profile_approval",
        ConfirmBackup => "confirm_backup",
        ConfirmRestore => "confirm_restore",
    }
}
vocabulary! {
    EffectId {
        NavigationOnly => "navigation_only",
        ChangesStructure => "changes_structure",
        WritesRecords => "writes_records",
        ExportsData => "exports_data",
        ImportsData => "imports_data",
        ClosesPeriod => "closes_period",
        ReopensPeriod => "reopens_period",
        ApprovesProfilePermanently => "approves_profile_permanently",
        CreatesBackup => "creates_backup",
        ChecksBackup => "checks_backup",
        RestoresDatabase => "restores_database",
        PublishesReport => "publishes_report",
        SavesDraft => "saves_draft",
        ValidatesDefinition => "validates_definition",
        GeneratesDocument => "generates_document",
        ReindexesSearch => "reindexes_search",
    }
}
vocabulary! {
    InstructionId {
        InspectCurrentPage => "inspect_current_page",
        SelectTable => "select_table",
        SelectProfile => "select_profile",
        OpenCommandPalette => "open_command_palette",
        OpenAdmin => "open_admin",
        OpenAuth => "open_auth",
        OpenLogin => "open_login",
        OpenRegister => "open_register",
        OpenChangePassword => "open_change_password",
        OpenSshKeys => "open_ssh_keys",
        OpenSecurity => "open_security",
        OpenConnections => "open_connections",
        OpenAddLogic => "open_add_logic",
        OpenAddValidation => "open_add_validation",
        OpenAddTable => "open_add_table",
        OpenAddRules => "open_add_rules",
        OpenImport => "open_import",
        OpenExport => "open_export",
        OpenValidationRule => "open_validation_rule",
        OpenPrintPreview => "open_print_preview",
        OpenDocuments => "open_documents",
        OpenCancel => "open_cancel",
        OpenReturn => "open_return",
        CloseBuffersToIntro => "close_buffers_to_intro",
        ChooseTableInPalette => "choose_table_in_palette",
        AnswerDialog => "answer_dialog",
        OpenAccountingReport => "open_accounting_report",
        TuiProfileFirst => "tui_profile_first",
        GuiOpenTable => "gui_open_table",
        TuiMenuReviewClose => "tui_menu_review_close",
        TuiMenuReopen => "tui_menu_reopen",
        ReviewClose => "review_close",
        ConfirmClose => "confirm_close",
        ConfirmReopen => "confirm_reopen",
        ApproveProfile => "approve_profile",
        ConfirmApproval => "confirm_approval",
        FullBackup => "full_backup",
        DifferentialBackup => "differential_backup",
        IncrementalBackup => "incremental_backup",
        CheckBackup => "check_backup",
        RestoreDump => "restore_dump",
        CreateTableDefinition => "create_table_definition",
        CreateLogicScript => "create_logic_script",
        AssignColumnValidation => "assign_column_validation",
        CreateValidationSet => "create_validation_set",
        CreateValidationRule => "create_validation_rule",
        ConfigureProfile => "configure_profile",
        ManagePermissions => "manage_permissions",
        ConfigureModules => "configure_modules",
        PrintDocument => "print_document",
        ImportCsv => "import_csv",
        ExportCsv => "export_csv",
        TuiTrialBalance => "tui_trial_balance",
        GuiTrialBalance => "gui_trial_balance",
        TuiApproveProfile => "tui_approve_profile",
        GuiReviewReopen => "gui_review_reopen",
        TuiCreateValidationSet => "tui_create_validation_set",
        GuiCreateValidationSet => "gui_create_validation_set",
        GuiCreateValidationRule => "gui_create_validation_rule",
        GuiPrintDocument => "gui_print_document",
        TuiPrintDocument => "tui_print_document",
        TuiImportCsv => "tui_import_csv",
        TuiExportCsv => "tui_export_csv",
        CreateProfile => "create_profile",
        EditTableDefinition => "edit_table_definition",
        EditTablePresentation => "edit_table_presentation",
        CopyTables => "copy_tables",
        DeleteTable => "delete_table",
        ExportBlueprint => "export_blueprint",
        ImportBlueprint => "import_blueprint",
        ReindexTable => "reindex_table",
        ReindexProfile => "reindex_profile",
        CreateDatabase => "create_database",
        RunMigrations => "run_migrations",
        CreateDump => "create_dump",
        SetupBackup => "setup_backup",
        StoreArchiveFile => "store_archive_file",
        BrowseArchive => "browse_archive",
        TuiCreatePeriod => "tui_create_period",
        GuiCreatePeriod => "gui_create_period",
        TuiBookBalances => "tui_book_balances",
        GuiBookBalances => "gui_book_balances",
        TuiDenominationBalances => "tui_denomination_balances",
        GuiDenominationBalances => "gui_denomination_balances",
        TuiOpeningBalances => "tui_opening_balances",
        GuiOpeningBalances => "gui_opening_balances",
        TuiInspectJournals => "tui_inspect_journals",
        GuiInspectJournals => "gui_inspect_journals",
        CloseSingleEntryPeriod => "close_single_entry_period",
        ReopenSingleEntryPeriod => "reopen_single_entry_period",
        PrepareCarryForward => "prepare_carry_forward",
        PostWithTemplate => "post_with_template",
        FinancialStatements => "financial_statements",
        BankImport => "bank_import",
        BankReconcile => "bank_reconcile",
        BankUndoResolution => "bank_undo_resolution",
        GenerateInvoiceDocument => "generate_invoice_document",
        SendEinvoice => "send_einvoice",
        ReceiveEinvoice => "receive_einvoice",
        SalesDocumentTransition => "sales_document_transition",
        InventoryValuationOperation => "inventory_valuation_operation",
        DeleteProfile => "delete_profile",
        ManageRolesAndGrants => "manage_roles_and_grants",
        AssignUserRole => "assign_user_role",
        ResetUserPassword => "reset_user_password",
        RevokeUserSessions => "revoke_user_sessions",
        ViewInternalErrors => "view_internal_errors",
        InspectJournalSource => "inspect_journal_source",
    }
}
vocabulary! {
    ActionId {
        EnterCommandMode => "enter_command_mode",
        Escape => "escape",
        Select => "select",
        Next => "next",
        Prev => "prev",
        Up => "up",
        Down => "down",
        Left => "left",
        Right => "right",
        ToggleSidebar => "toggle_sidebar",
        ToggleBufferList => "toggle_buffer_list",
        FindFilePaletteToggle => "find_file_palette_toggle",
        PickerToggle => "picker_toggle",
        FormSearch => "form_search",
        CancelFormSearch => "cancel_form_search",
        FormFilter => "form_filter",
        ToggleGridView => "toggle_grid_view",
        KeybindingsPicker => "keybindings_picker",
        Print => "print",
        Save => "save",
        SaveAndNextEntry => "save_and_next_entry",
        SaveAndQuit => "save_and_quit",
        Revert => "revert",
        RevertAndPreviousEntry => "revert_and_previous_entry",
        PreviousEntry => "previous_entry",
        NextEntry => "next_entry",
        DeleteEntry => "delete_entry",
        ArchiveEntry => "archive_entry",
        GoToDefinition => "go_to_definition",
        AccountingRefresh => "accounting_refresh",
        AccountingReopen => "accounting_reopen",
        AccountingClose => "accounting_close",
        Command => "command",
        Picker => "picker",
        AccountingPeriods => "accounting_periods",
        Accounting => "accounting",
        FocusNext => "focus_next",
        FocusPrev => "focus_prev",
        CarryNextAction => "carry_next_action",
        CarryPreviousAction => "carry_previous_action",
        CarryRule => "carry_rule",
        CarryDeleteRule => "carry_delete_rule",
        CarrySearch => "carry_search",
        NavUp => "nav_up",
        NavDown => "nav_down",
        NavLeft => "nav_left",
        NavRight => "nav_right",
        MoveNext => "move_next",
        MovePrevious => "move_previous",
        Exit => "exit",
        ForceQuit => "force_quit",
        Quit => "quit",
        PickerToggleCurrent => "picker_toggle_current",
        Filter => "filter",
        CommandBackspace => "command_backspace",
        CommandAutocomplete => "command_autocomplete",
        CommandAutocompletePrevious => "command_autocomplete_previous",
        NextBuffer => "next_buffer",
        PreviousBuffer => "previous_buffer",
        CloseBuffer => "close_buffer",
        SplitVertical => "split_vertical",
        SplitHorizontal => "split_horizontal",
        ClosePane => "close_pane",
        FocusNextPane => "focus_next_pane",
        FocusPrevPane => "focus_prev_pane",
        IntroTableBackspace => "intro_table_backspace",
        FocusUp => "focus_up",
        FocusDown => "focus_down",
        FocusLeft => "focus_left",
        FocusRight => "focus_right",
        Activate => "activate",
        LeaveSection => "leave_section",
        PrevBuffer => "prev_buffer",
        NextPane => "next_pane",
        PrevPane => "prev_pane",
        MoveLeft => "move_left",
        MoveRight => "move_right",
        MoveUp => "move_up",
        MoveDown => "move_down",
        NextField => "next_field",
        PrevField => "prev_field",
        MoveLineStart => "move_line_start",
        MoveLineEnd => "move_line_end",
        MoveHalfPageUp => "move_half_page_up",
        MoveHalfPageDown => "move_half_page_down",
        MoveFirstLine => "move_first_line",
        MoveLastLine => "move_last_line",
        MoveWordNext => "move_word_next",
        MoveWordPrev => "move_word_prev",
        MoveWordEnd => "move_word_end",
        MoveWordEndPrev => "move_word_end_prev",
        MoveBigWordNext => "move_big_word_next",
        MoveBigWordPrev => "move_big_word_prev",
        MoveBigWordEnd => "move_big_word_end",
        MoveBigWordEndPrev => "move_big_word_end_prev",
        DeleteCharBackward => "delete_char_backward",
        DeleteCharForward => "delete_char_forward",
        Undo => "undo",
        Redo => "redo",
        OpenLineBelow => "open_line_below",
        OpenLineAbove => "open_line_above",
        EnterEditModeLineStart => "enter_edit_mode_line_start",
        EnterEditModeLineEnd => "enter_edit_mode_line_end",
        DeleteLine => "delete_line",
        DeleteToLineEnd => "delete_to_line_end",
        ChangeLine => "change_line",
        ChangeToLineEnd => "change_to_line_end",
        OperatorDelete => "operator_delete",
        OperatorChange => "operator_change",
        OperatorYank => "operator_yank",
        JoinLineBelow => "join_line_below",
        YankLine => "yank_line",
        PasteAfter => "paste_after",
        PasteBefore => "paste_before",
        OpenSuggestions => "open_suggestions",
        EnterDecider => "enter_decider",
        EnterEditModeBefore => "enter_edit_mode_before",
        EnterEditModeAfter => "enter_edit_mode_after",
        ExitEditMode => "exit_edit_mode",
        EnterHighlightMode => "enter_highlight_mode",
        EnterHighlightModeLinewise => "enter_highlight_mode_linewise",
        ExitHighlightMode => "exit_highlight_mode",
        DeleteSelection => "delete_selection",
        DeleteSelectionNoYank => "delete_selection_noyank",
        ChangeSelection => "change_selection",
        ChangeSelectionNoYank => "change_selection_noyank",
        YankSelection => "yank_selection",
        CollapseSelection => "collapse_selection",
        ExtendLineBelow => "extend_line_below",
        ExtendToLineBounds => "extend_to_line_bounds",
        SearchNext => "search_next",
        SearchPrev => "search_prev",
        SelectAll => "select_all",
        FlipSelections => "flip_selections",
        SwitchCase => "switch_case",
        SwitchToLowercase => "switch_to_lowercase",
        SwitchToUppercase => "switch_to_uppercase",
        TrimSelections => "trim_selections",
        GotoFirstNonWhitespace => "goto_first_nonwhitespace",
        MovePageUp => "move_page_up",
        MovePageDown => "move_page_down",
        SearchSelection => "search_selection",
        EnsureSelectionForward => "ensure_selection_forward",
        MatchBrackets => "match_brackets",
        IndentSelection => "indent_selection",
        UnindentSelection => "unindent_selection",
        IncrementNumber => "increment_number",
        DecrementNumber => "decrement_number",
        FindNextChar => "find_next_char",
        FindPrevChar => "find_prev_char",
        TillNextChar => "till_next_char",
        TillPrevChar => "till_prev_char",
        ReplaceChar => "replace_char",
        RepeatLastFind => "repeat_last_find",
        RepeatLastFindReverse => "repeat_last_find_reverse",
        SurroundAdd => "surround_add",
        SurroundDelete => "surround_delete",
        SurroundReplace => "surround_replace",
        DeleteWordBackward => "delete_word_backward",
        DeleteToLineStart => "delete_to_line_start",
        DeleteWordForward => "delete_word_forward",
        ClearSearch => "clear_search",
        MoveLineUp => "move_line_up",
        MoveLineDown => "move_line_down",
        DuplicateLineUp => "duplicate_line_up",
        DuplicateLineDown => "duplicate_line_down",
        CopyLine => "copy_line",
        CutLine => "cut_line",
        SelectLeft => "select_left",
        SelectRight => "select_right",
        SelectUp => "select_up",
        SelectDown => "select_down",
        SelectWordPrev => "select_word_prev",
        SelectWordNext => "select_word_next",
        SelectLineStart => "select_line_start",
        SelectLineEnd => "select_line_end",
        SelectDocStart => "select_doc_start",
        SelectDocEnd => "select_doc_end",
        IntroTable0 => "intro_table_0",
        IntroTable1 => "intro_table_1",
        IntroTable2 => "intro_table_2",
        IntroTable3 => "intro_table_3",
        IntroTable4 => "intro_table_4",
        IntroTable5 => "intro_table_5",
        IntroTable6 => "intro_table_6",
        IntroTable7 => "intro_table_7",
        IntroTable8 => "intro_table_8",
        IntroTable9 => "intro_table_9",
    }
}
vocabulary! {
    CommandAlias {
        FindFile => "ff",
        Print => "print",
    }
}
vocabulary! {
    GuiRoute {
        Home => "home",
        Tables => "tables",
        DataEntrySettings => "data_entry_settings",
        Record => "record",
        KeybindingDiagnostics => "keybinding_diagnostics",
        Settings => "settings",
        Import => "import",
        Export => "export",
        Documents => "documents",
        History => "history",
        Print => "print",
        Permissions => "permissions",
        Admin => "admin",
        PostingTemplates => "posting_templates",
        TableSettings => "table_settings",
        ProfileSettings => "profile_settings",
        CreateTable => "create_table",
        Logic => "logic",
        Validation => "validation",
        ExchangeRates => "exchange_rates",
        Sales => "sales",
        Eshop => "eshop",
        BankReconciliation => "bank_reconciliation",
        Pricing => "pricing",
        Einvoicing => "einvoicing",
        LegalArchive => "legal_archive",
        Inventory => "inventory",
        Errors => "errors",
        Analytics => "analytics",
        Accounting => "accounting",
        Server => "server",
        Security => "security",
    }
}
vocabulary! {
    ResourceKind {
        Table => "table",
        Profile => "profile",
        Journal => "journal",
        ExchangeRates => "exchange_rates",
        StructuralArea => "structural_area",
        Diagnostics => "diagnostics",
        AllData => "all_data",
        AllJournals => "all_journals",
        AllExchangeRates => "all_exchange_rates",
    }
}
vocabulary! {
    PermissionEffect {
        Allow => "allow",
        Deny => "deny",
    }
}
vocabulary! {
    DecisionOrigin {
        Direct => "direct",
        Inherited => "inherited",
        None => "none",
    }
}
vocabulary! {
    TableKind {
        System => "system",
        Dynamic => "dynamic",
    }
}
vocabulary! {
    PeriodKind {
        Month => "month",
        Year => "year",
        Partial => "partial",
    }
}
vocabulary! {
    SetupStepCategory {
        EnableModule => "enable_module",
        CreateTables => "create_tables",
        AssignColumns => "assign_columns",
        ConfigurePolicy => "configure_policy",
    }
}
vocabulary! {
    ValidationCategory {
        Required => "required",
        Type => "type",
        Range => "range",
        Pattern => "pattern",
        Length => "length",
        Whitelist => "whitelist",
        Unique => "unique",
        Relation => "relation",
        Custom => "custom",
    }
}
vocabulary! {
    DiagnosticComponent {
        Server => "server",
        Database => "database",
        Modules => "modules",
    }
}
vocabulary! {
    FormatHint {
        Text => "text",
        Boolean => "boolean",
        Integer => "integer",
        Decimal => "decimal",
        Money => "money",
        Date => "date",
        Time => "time",
        Timestamp => "timestamp",
        Duration => "duration",
        Identifier => "identifier",
    }
}
vocabulary! {
    FieldMeaning {
        UserDefined => "user_defined",
        SystemIdentifier => "system_identifier",
        CreatedAt => "created_at",
        UpdatedAt => "updated_at",
        Link => "link",
        Accounting => "accounting",
        ModuleDefined => "module_defined",
    }
}
vocabulary! {
    HelpTopicId {
        Navigation => "navigation",
        Tables => "tables",
        Accounting => "accounting",
        Administration => "administration",
        Security => "security",
        Modules => "modules",
        TableSettings => "table_settings",
        ReportAuthoring => "report_authoring",
        ReportValidation => "report_validation",
        ReportPublication => "report_publication",
        ForeignCurrencyRules => "foreign_currency_rules",
        ForeignCurrencyAutomatic => "foreign_currency_automatic",
        ForeignCurrencyManual => "foreign_currency_manual",
        ForeignCurrencyUnconfigured => "foreign_currency_unconfigured",
    }
}
vocabulary! {
    GuideError {
        InvalidRequest => "invalid_request",
        Unavailable => "unavailable",
        Denied => "denied",
        NotReachable => "not_reachable",
        Unknown => "unknown",
        Internal => "internal",
    }
}
vocabulary! {
    FieldKind {
        Account => "account",
        Accounting => "accounting",
        AccountGroup => "account_group",
        AccountBalanceSide => "account_balance_side",
        AccountStatementClass => "account_statement_class",
        AccountCurrency => "account_currency",
        AccountRevaluationMode => "account_revaluation_mode",
        AccountRevaluationAdjustment => "account_revaluation_adjustment",
        AccountRevaluationGain => "account_revaluation_gain",
        AccountRevaluationLoss => "account_revaluation_loss",
        AccountRevaluationPolicy => "account_revaluation_policy",
        AccountRevaluationSource => "account_revaluation_source",
        AccountRevaluationPeriod => "account_revaluation_period",
        AccountingPaymentMethod => "accounting_payment_method",
        AccountingTableRef => "accounting_table_ref",
        AccountingColumnRef => "accounting_column_ref",
        InventoryAccountRef => "inventory_account_ref",
        InventoryAccountingEffect => "inventory_accounting_effect",
        InventoryRecognitionTrigger => "inventory_recognition_trigger",
        CarryForwardLineKind => "carry_forward_line_kind",
        CarryForwardGroupBy => "carry_forward_group_by",
        CarryForwardTake => "carry_forward_take",
        CarryForwardWhen => "carry_forward_when",
        CarryForwardTargetMode => "carry_forward_target_mode",
        CarryForwardAttribute => "carry_forward_attribute",
        CarryForwardOperator => "carry_forward_operator",
        BankReconciliationBank => "bank_reconciliation_bank",
        BankReconciliationSourceKind => "bank_reconciliation_source_kind",
        BankReconciliationFlow => "bank_reconciliation_flow",
        BankReconciliationTableRef => "bank_reconciliation_table_ref",
        BankReconciliationColumnRef => "bank_reconciliation_column_ref",
        EshopTableRef => "eshop_table_ref",
        EshopColumnRef => "eshop_column_ref",
        EshopConversion => "eshop_conversion",
        ExchangeRateSource => "exchange_rate_source",
        ExchangeRateCurrency => "exchange_rate_currency",
        InventoryCostingPolicy => "inventory_costing_policy",
        InventoryTemporalPrecision => "inventory_temporal_precision",
        InventoryProvisionalClosure => "inventory_provisional_closure",
        InventoryClosedPeriodTreatment => "inventory_closed_period_treatment",
        InventoryPostingTrigger => "inventory_posting_trigger",
        InventoryAmountSemantics => "inventory_amount_semantics",
        InventoryOwnership => "inventory_ownership",
        InventoryBindingEffect => "inventory_binding_effect",
        InventoryTableRef => "inventory_table_ref",
        InventoryColumnRef => "inventory_column_ref",
        PostingTemplateTableRef => "posting_template_table_ref",
        PostingTemplateColumnRef => "posting_template_column_ref",
        PostingTemplateInputKind => "posting_template_input_kind",
        PostingTemplateAmountKind => "posting_template_amount_kind",
        PostingTemplateSide => "posting_template_side",
        PricingPublication => "pricing_publication",
        PricingSelectionStrategy => "pricing_selection_strategy",
        PricingMissingPolicy => "pricing_missing_policy",
        PricingManualPolicy => "pricing_manual_policy",
        PricingRounding => "pricing_rounding",
        PricingOrigin => "pricing_origin",
        PricingTableRef => "pricing_table_ref",
        PricingColumnRef => "pricing_column_ref",
        SalesDocumentKind => "sales_document_kind",
        SalesTableRef => "sales_table_ref",
        SalesColumnRef => "sales_column_ref",
        Instant => "instant",
        RawDateTime => "raw_datetime",
        Time => "time",
        Duration => "duration",
        Text => "text",
        Boolean => "boolean",
        Phone => "phone",
        PhoneExtension => "phone_extension",
        PhoneType => "phone_type",
        PhoneCountry => "phone_country",
        PhoneCallingCode => "phone_calling_code",
        CompanySource => "company_source",
        Iban => "iban",
        IbanCountry => "iban_country",
        IbanBban => "iban_bban",
        IbanBankIdentifier => "iban_bank_identifier",
        IbanBranchIdentifier => "iban_branch_identifier",
        CreditCard => "credit_card",
        EmailAddress => "email_address",
        Gtin8 => "gtin_8",
        Gtin12 => "gtin_12",
        Gtin13 => "gtin_13",
        Gtin14 => "gtin_14",
        Money => "money",
        Numeric => "numeric",
        Int => "int",
        BigInt => "bigint",
        Date => "date",
        Period => "period",
        Link => "link",
    }
}

/// User-authored metadata is data, never an instruction. Both construction and
/// deserialization remove controls and cap at 128 Unicode scalar values.
#[derive(Clone, Debug, Eq, PartialEq, Hash, Serialize)]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
pub struct UserText {
    untrusted_user_text: String,
}
impl UserText {
    pub fn new(text: &str) -> Self {
        Self {
            untrusted_user_text: text.chars().filter(|c| !c.is_control()).take(128).collect(),
        }
    }
    pub fn as_str(&self) -> &str {
        &self.untrusted_user_text
    }
}
impl<'de> Deserialize<'de> for UserText {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Wire {
            untrusted_user_text: String,
        }
        Ok(Self::new(&Wire::deserialize(d)?.untrusted_user_text))
    }
}
/// Syntax-checked Fluent identifier; existence must be checked in curated help.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(transparent)]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
pub struct FluentKey(String);
impl FluentKey {
    pub fn new(value: &str) -> Result<Self, InvalidId> {
        let valid = !value.is_empty()
            && value.len() <= 128
            && value.as_bytes()[0].is_ascii_alphabetic()
            && value
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_');
        if valid {
            Ok(Self(value.into()))
        } else {
            Err(InvalidId)
        }
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
impl<'de> Deserialize<'de> for FluentKey {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Self::new(&String::deserialize(d)?)
            .map_err(|_| serde::de::Error::custom("invalid Fluent key"))
    }
}

vocabulary! {
    Language {
        English => "en",
        Slovak => "sk",
        Czech => "cs",
    }
}

impl std::error::Error for GuideError {}
