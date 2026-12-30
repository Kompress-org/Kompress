//! The functions a key can be bound to, shared by the terminal and GUI frontends.
//!
//! A function exists whether or not any key points at it. Default keys live in
//! `builtin_keys.toml` and the config files; each frontend maps [`KeyFunction`] onto its
//! own implementation with an exhaustive match, so adding a function here does not
//! compile until both have decided what it does.
//!
//! Canvas actions are not listed: their vocabulary belongs to `tui-pages`.

/// Everything a user can name in `[keybindings.*]`, apart from canvas actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyFunction {
    AccountingRefresh,
    AccountingReopen,
    AccountingClose,
    AccountingPeriods,
    Accounting,
    FocusNext,
    FocusPrev,
    CarryNextAction,
    CarryPreviousAction,
    CarryRule,
    CarryDeleteRule,
    CarrySearch,
    NavUp,
    NavDown,
    NavLeft,
    NavRight,
    MoveNext,
    MovePrevious,
    Select,
    Exit,
    ToggleSidebar,
    ToggleBufferList,
    Save,
    SaveAndNextEntry,
    ForceQuit,
    Quit,
    SaveAndQuit,
    Revert,
    RevertAndPreviousEntry,
    PreviousEntry,
    NextEntry,
    DeleteEntry,
    SaveVersion,
    GoToDefinition,
    ChooseRate,
    FindFilePaletteToggle,
    PickerToggle,
    PickerToggleCurrent,
    ToggleFilter,
    FormFilter,
    ToggleGridView,
    KeybindingsPicker,
    KeysSearch,
    KeysProblems,
    KeysConfig,
    KeysMode,
    KeysClear,
    KeysPress,
    Print,
    EnterCommandMode,
    CommandBackspace,
    CommandAutocomplete,
    CommandAutocompletePrevious,
    NextBuffer,
    PreviousBuffer,
    CloseBuffer,
    SplitVertical,
    SplitHorizontal,
    ClosePane,
    FocusNextPane,
    FocusPrevPane,
    IntroTableDigit(u8),
    IntroTableBackspace,
    CancelFormSearch,
    Refresh,
    RecordPanel,
    EditField,
    ConfirmYes,
    ConfirmNo,
    Magnify,
    MagnifyIn,
    MagnifyOut,
}

/// A function's config name and description, and the sections it is listed under.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FunctionInfo {
    pub function: KeyFunction,
    pub name: &'static str,
    pub description: &'static str,
    pub modes: &'static [&'static str],
}

const GLOBAL: &[&str] = &["global"];
const CARRY: &[&str] = &["carry"];
const GENERAL: &[&str] = &["general", "carry"];
const INTRO: &[&str] = &["intro"];
const COMMAND: &[&str] = &["command"];
const NOR: &[&str] = &["nor"];
const INTERACTION: &[&str] = &["general", "command", "palette", "picker", "carry"];

const fn entry(
    function: KeyFunction,
    name: &'static str,
    description: &'static str,
    modes: &'static [&'static str],
) -> FunctionInfo {
    FunctionInfo {
        function,
        name,
        description,
        modes,
    }
}

/// Every function. Order matters: the first entry for an action is the name it exports under.
pub const FUNCTIONS: &[FunctionInfo] = {
    use KeyFunction as F;
    &[
        entry(F::AccountingRefresh, "accounting_refresh", "Refresh accounting", GLOBAL),
        entry(F::AccountingReopen, "accounting_reopen", "Reopen accounting period", GLOBAL),
        entry(F::AccountingClose, "accounting_close", "Review period closing", GLOBAL),
        entry(F::AccountingPeriods, "accounting_periods", "Select accounting period", GLOBAL),
        entry(F::Accounting, "accounting", "Open accounting actions", GLOBAL),
        entry(F::FocusNext, "focus_next", "Next field", GENERAL),
        entry(F::FocusPrev, "focus_prev", "Previous field", GENERAL),
        entry(F::CarryNextAction, "carry_next_action", "Next carry action", CARRY),
        entry(F::CarryPreviousAction, "carry_previous_action", "Previous carry action", CARRY),
        entry(F::CarryRule, "carry_rule", "Choose carry rule", CARRY),
        entry(F::CarryDeleteRule, "carry_delete_rule", "Delete carry rule", CARRY),
        entry(F::CarrySearch, "carry_search", "Find carry field", CARRY),
        entry(F::NavUp, "nav_up", "Move up", GENERAL),
        entry(F::NavDown, "nav_down", "Move down", GENERAL),
        entry(F::NavLeft, "nav_left", "Move left", GENERAL),
        entry(F::NavRight, "nav_right", "Move right", GENERAL),
        entry(F::MoveNext, "move_next", "Move to the next item in the active context", INTERACTION),
        entry(F::MovePrevious, "move_previous", "Move to the previous item in the active context", INTERACTION),
        entry(F::Select, "select", "Select in the active context", &["general", "command", "palette", "picker", "carry", "company_completion"]),
        entry(F::Exit, "exit", "Exit the active context", INTERACTION),
        entry(F::ToggleSidebar, "toggle_sidebar", "Show/hide the sidebar", GLOBAL),
        entry(F::ToggleBufferList, "toggle_buffer_list", "Show/hide the buffer list", GLOBAL),
        entry(F::Save, "save", "Save", GLOBAL),
        entry(F::SaveAndNextEntry, "save_and_next_entry", "Save and go to next entry", NOR),
        entry(F::ForceQuit, "force_quit", "Quit without saving", GLOBAL),
        entry(F::Quit, "quit", "Quit", GLOBAL),
        entry(F::SaveAndQuit, "save_and_quit", "Save and quit", GLOBAL),
        entry(F::Revert, "revert", "Revert changes", GLOBAL),
        entry(F::RevertAndPreviousEntry, "revert_and_previous_entry", "Revert and go to previous entry", NOR),
        entry(F::PreviousEntry, "previous_entry", "Previous entry", NOR),
        entry(F::NextEntry, "next_entry", "Next entry", NOR),
        entry(F::DeleteEntry, "delete_entry", "Delete entry", NOR),
        entry(F::SaveVersion, "save_version", "Create a named version of the current record", NOR),
        entry(F::GoToDefinition, "go_to_definition", "Go to the table this reference field points at", NOR),
        entry(F::ChooseRate, "choose_rate", "Choose the exchange rate for this row", NOR),
        entry(F::FindFilePaletteToggle, "find_file_palette_toggle", "Toggle the find-file palette", GLOBAL),
        entry(F::PickerToggle, "picker_toggle", "Toggle the picker", GLOBAL),
        entry(F::PickerToggleCurrent, "picker_toggle_current", "Toggle the picker on the current item", GLOBAL),
        entry(F::ToggleFilter, "toggle_filter", "Turn the form filter on (fill in fields) or off", NOR),
        entry(F::FormFilter, "filter", "Apply the last current-table picker search as a form filter", NOR),
        entry(F::ToggleGridView, "toggle_grid_view", "Toggle the editable table grid", NOR),
        entry(F::KeybindingsPicker, "keybindings_picker", "Show keybindings", GLOBAL),
        entry(F::KeysSearch, "keys_search", "Search bindings", &["keybindings"]),
        entry(F::KeysProblems, "keys_problems", "Toggle problems", &["keybindings"]),
        entry(F::KeysConfig, "keys_config", "Toggle my config", &["keybindings"]),
        entry(F::KeysMode, "keys_mode", "Cycle mode", &["keybindings"]),
        entry(F::KeysClear, "keys_clear", "Clear filters", &["keybindings"]),
        entry(F::KeysPress, "keys_press", "Press a key", &["keybindings"]),
        entry(F::Print, "print", "Open print page", GLOBAL),
        entry(F::EnterCommandMode, "enter_command_mode", "Enter command mode", GLOBAL),
        entry(F::CommandBackspace, "command_backspace", "Delete a character in command mode", COMMAND),
        entry(F::CommandAutocomplete, "command_autocomplete", "Autocomplete in command mode / pickers", GLOBAL),
        entry(F::CommandAutocompletePrevious, "command_autocomplete_previous", "Select the previous command completion", COMMAND),
        entry(F::NextBuffer, "next_buffer", "Next buffer", GLOBAL),
        entry(F::PreviousBuffer, "previous_buffer", "Previous buffer", GLOBAL),
        entry(F::CloseBuffer, "close_buffer", "Close buffer", GLOBAL),
        entry(F::SplitVertical, "split_vertical", "Split the pane vertically", GLOBAL),
        entry(F::SplitHorizontal, "split_horizontal", "Split the pane horizontally", GLOBAL),
        entry(F::ClosePane, "close_pane", "Close the pane", GLOBAL),
        entry(F::FocusNextPane, "focus_next_pane", "Focus the next pane", GLOBAL),
        entry(F::FocusPrevPane, "focus_prev_pane", "Focus the previous pane", GLOBAL),
        entry(F::IntroTableDigit(0), "intro_table_0", "Enter a table number on the intro page", INTRO),
        entry(F::IntroTableDigit(1), "intro_table_1", "Enter a table number on the intro page", INTRO),
        entry(F::IntroTableDigit(2), "intro_table_2", "Enter a table number on the intro page", INTRO),
        entry(F::IntroTableDigit(3), "intro_table_3", "Enter a table number on the intro page", INTRO),
        entry(F::IntroTableDigit(4), "intro_table_4", "Enter a table number on the intro page", INTRO),
        entry(F::IntroTableDigit(5), "intro_table_5", "Enter a table number on the intro page", INTRO),
        entry(F::IntroTableDigit(6), "intro_table_6", "Enter a table number on the intro page", INTRO),
        entry(F::IntroTableDigit(7), "intro_table_7", "Enter a table number on the intro page", INTRO),
        entry(F::IntroTableDigit(8), "intro_table_8", "Enter a table number on the intro page", INTRO),
        entry(F::IntroTableDigit(9), "intro_table_9", "Enter a table number on the intro page", INTRO),
        entry(F::IntroTableBackspace, "intro_table_backspace", "Delete the last intro table-number digit", INTRO),
        entry(F::CancelFormSearch, "cancel_form_search", "Cancel the active form search", &["form_search"]),
        entry(F::Refresh, "refresh", "Refresh the current view", &["tauri"]),
        entry(F::RecordPanel, "record_panel", "Show/hide the record panel", &["tauri"]),
        entry(F::EditField, "edit_field", "Edit the active field", &["tauri"]),
        entry(F::ConfirmYes, "confirm_yes", "Confirm", &["confirm"]),
        entry(F::ConfirmNo, "confirm_no", "Decline", &["confirm"]),
        entry(F::Magnify, "magnify", "Magnify, or zoom in by another 25%", &["tauri"]),
        entry(F::MagnifyIn, "magnify_in", "Zoom in by 25% while magnified", &["magnify"]),
        entry(F::MagnifyOut, "magnify_out", "Zoom out by 25% while magnified", &["magnify"]),
    ]
};

/// The function a config name refers to.
pub fn find(name: &str) -> Option<&'static FunctionInfo> {
    FUNCTIONS.iter().find(|info| info.name == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_name_resolves_to_its_own_function() {
        for info in FUNCTIONS {
            assert_eq!(find(info.name), Some(info), "{}", info.name);
        }
    }
}
