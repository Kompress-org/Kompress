// src/state/pages/add_logic.rs
use crate::state::pages::canvas_state::CanvasState;
// Use your existing BasicMultilineEditor
use crate::state::pages::multi_canvas_state::BasicMultilineEditor;
// You might also need the trait if you pass it around as dyn MultilineEditorState
use crate::state::pages::multi_canvas_state::MultilineEditorState;


#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AddLogicFocus {
    #[default]
    InputLogicName,
    InputTargetColumn,
    InputScriptContent, // This will now refer to the BasicMultilineEditor
    InputDescription,
    SaveButton,
    CancelButton,
}

#[derive(Debug, Clone)]
pub struct AddLogicState {
    pub profile_name: String,
    pub selected_table_id: Option<i64>,
    pub selected_table_name: Option<String>,
    pub logic_name_input: String,
    pub target_column_input: String,
    // pub script_content_input: String, // Remove this
    pub description_input: String,
    pub current_focus: AddLogicFocus,
    pub logic_name_cursor_pos: usize,
    pub target_column_cursor_pos: usize,
    // pub script_content_scroll: (u16, u16), // Remove this
    pub description_cursor_pos: usize,
    pub has_unsaved_changes: bool, // For the single-line canvas fields
    // Add this field using your existing struct
    pub script_editor: BasicMultilineEditor,
}

impl Default for AddLogicState {
    fn default() -> Self {
        AddLogicState {
            profile_name: "default".to_string(),
            selected_table_id: None,
            selected_table_name: None,
            logic_name_input: String::new(),
            target_column_input: String::new(),
            description_input: String::new(),
            current_focus: AddLogicFocus::InputLogicName,
            logic_name_cursor_pos: 0,
            target_column_cursor_pos: 0,
            description_cursor_pos: 0,
            has_unsaved_changes: false,
            // Initialize your BasicMultilineEditor
            script_editor: BasicMultilineEditor::new(
                None, // No initial content
                Some("Steel Script Content".to_string()), // Optional label
            ),
        }
    }
}

impl AddLogicState {
    // Number of canvas-editable fields (for the top single-line inputs)
    pub const INPUT_FIELD_COUNT: usize = 3; // Logic Name, Target Column, Description

    // Method to get script content from the editor
    pub fn get_script_content(&self) -> String {
        // Assuming BasicMultilineEditor will have a method to get all lines as a single string
        // If not, we'll need to add it to BasicMultilineEditor or implement it here.
        // For now, let's assume it's:
        self.script_editor.lines().join("\n")
    }

    // Method to set script content in the editor (e.g., when loading to edit)
    pub fn set_script_content(&mut self, content: &str) {
        let lines: Vec<String> = content.lines().map(String::from).collect();
        self.script_editor.set_lines(lines);
        // self.script_editor.set_has_unsaved_changes(false); // If this is initial population
    }
}

// The CanvasState implementation remains for the single-line inputs.
impl CanvasState for AddLogicState {
    fn current_field(&self) -> usize {
        match self.current_focus {
            AddLogicFocus::InputLogicName => 0,
            AddLogicFocus::InputTargetColumn => 1,
            AddLogicFocus::InputDescription => 2,
            _ => 0,
        }
    }

    fn current_cursor_pos(&self) -> usize {
        match self.current_focus {
            AddLogicFocus::InputLogicName => self.logic_name_cursor_pos,
            AddLogicFocus::InputTargetColumn => self.target_column_cursor_pos,
            AddLogicFocus::InputDescription => self.description_cursor_pos,
            _ => 0,
        }
    }

    fn has_unsaved_changes(&self) -> bool {
        // This refers to the single-line fields.
        // The BasicMultilineEditor has its own `has_unsaved_changes`.
        // You might want a combined status:
        // self.has_unsaved_changes || self.script_editor.has_unsaved_changes()
        self.has_unsaved_changes
    }

    fn inputs(&self) -> Vec<&String> {
        vec![
            &self.logic_name_input,
            &self.target_column_input,
            &self.description_input,
        ]
    }

    fn get_current_input(&self) -> &str {
        match self.current_focus {
            AddLogicFocus::InputLogicName => &self.logic_name_input,
            AddLogicFocus::InputTargetColumn => &self.target_column_input,
            AddLogicFocus::InputDescription => &self.description_input,
            _ => "",
        }
    }

    fn get_current_input_mut(&mut self) -> &mut String {
        self.has_unsaved_changes = true;
        match self.current_focus {
            AddLogicFocus::InputLogicName => &mut self.logic_name_input,
            AddLogicFocus::InputTargetColumn => &mut self.target_column_input,
            AddLogicFocus::InputDescription => &mut self.description_input,
            _ => &mut self.logic_name_input,
        }
    }

    fn fields(&self) -> Vec<&str> {
        vec!["Logic Name", "Target Column", "Description"]
    }

    fn set_current_field(&mut self, index: usize) {
        self.current_focus = match index {
            0 => AddLogicFocus::InputLogicName,
            1 => AddLogicFocus::InputTargetColumn,
            2 => AddLogicFocus::InputDescription,
            _ => self.current_focus,
        };
    }

    fn set_current_cursor_pos(&mut self, pos: usize) {
        match self.current_focus {
            AddLogicFocus::InputLogicName => {
                self.logic_name_cursor_pos =
                    pos.min(self.logic_name_input.chars().count());
            }
            AddLogicFocus::InputTargetColumn => {
                self.target_column_cursor_pos =
                    pos.min(self.target_column_input.chars().count());
            }
            AddLogicFocus::InputDescription => {
                self.description_cursor_pos =
                    pos.min(self.description_input.chars().count());
            }
            _ => {}
        }
    }

    fn set_has_unsaved_changes(&mut self, changed: bool) {
        self.has_unsaved_changes = changed;
    }

    fn get_suggestions(&self) -> Option<&[String]> {
        None
    }

    fn get_selected_suggestion_index(&self) -> Option<usize> {
        None
    }
}
