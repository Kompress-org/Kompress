// src/state/pages/multi_canvas_state.rs (or your chosen filename)
use std::cmp::min;

/// Trait for managing the state of a multiline text editor.
pub trait MultilineEditorState {
    fn lines(&self) -> &Vec<String>;
    fn active_line_index(&self) -> usize;
    fn cursor_char_pos_in_active_line(&self) -> usize;
    fn has_unsaved_changes(&self) -> bool;
    fn get_label(&self) -> Option<&str>; // Optional label for the editor

    // Methods to be called by your event handling logic to modify the state
    fn set_lines(&mut self, lines: Vec<String>);
    fn set_active_line_index(&mut self, index: usize);
    fn set_cursor_char_pos_in_active_line(&mut self, pos: usize);
    fn set_has_unsaved_changes(&mut self, changed: bool);

    // Basic editing operations
    fn insert_char_at_cursor(&mut self, ch: char);
    fn delete_char_before_cursor(&mut self); // Handles Backspace
    fn delete_char_at_cursor(&mut self); // Handles Delete
    fn insert_newline_at_cursor(&mut self); // Handles Enter
    fn move_cursor_left(&mut self);
    fn move_cursor_right(&mut self);
    fn move_cursor_up(&mut self);
    fn move_cursor_down(&mut self);
}

#[derive(Debug, Clone)]
pub struct BasicMultilineEditor {
    pub lines: Vec<String>,
    pub active_line_idx: usize,
    pub cursor_char_pos: usize, // Cursor char position in the active_line_idx
    pub unsaved_changes: bool,
    pub label: Option<String>,
}

impl Default for BasicMultilineEditor {
    fn default() -> Self {
        Self {
            lines: vec!["".to_string()], // Start with one empty line
            active_line_idx: 0,
            cursor_char_pos: 0,
            unsaved_changes: false,
            label: None,
        }
    }
}

impl BasicMultilineEditor {
    pub fn new(initial_text: Option<String>, label: Option<String>) -> Self {
        let mut lines_vec = match initial_text {
            Some(text) if !text.is_empty() => {
                text.lines().map(String::from).collect()
            }
            _ => Vec::new(), // Handle empty initial text
        };

        // Ensure there's always at least one line, even if it's empty
        if lines_vec.is_empty() {
            lines_vec.push("".to_string());
        }

        Self {
            lines: lines_vec,
            active_line_idx: 0,
            cursor_char_pos: 0,
            unsaved_changes: false,
            label,
        }
    }

    // Helper to get mutable access to the current line, ensuring it exists
    #[allow(dead_code)] // May not be used directly if functions use self.lines.get_mut directly
    fn current_line_mut(&mut self) -> Option<&mut String> {
        self.lines.get_mut(self.active_line_idx)
    }

    // Helper to get immutable access to the current line
    #[allow(dead_code)] // May not be used directly
    fn current_line(&self) -> Option<&String> {
        self.lines.get(self.active_line_idx)
    }

    // This method is crucial and used by others.
    fn clamp_cursor_to_current_line(&mut self) {
        let active_idx = self.active_line_idx; // Read before any potential borrow of self.lines
        let current_cursor = self.cursor_char_pos; // Read before any potential borrow

        let new_cursor_val = if let Some(line) = self.lines.get(active_idx) { // Immutable borrow
            min(current_cursor, line.chars().count())
        } else {
            0 // Should not happen if lines always has at least one element and active_idx is valid
        };
        self.cursor_char_pos = new_cursor_val; // Assign after borrow
    }
}

impl MultilineEditorState for BasicMultilineEditor {
    fn lines(&self) -> &Vec<String> {
        &self.lines
    }

    fn active_line_index(&self) -> usize {
        self.active_line_idx
    }

    fn cursor_char_pos_in_active_line(&self) -> usize {
        self.cursor_char_pos
    }

    fn has_unsaved_changes(&self) -> bool {
        self.unsaved_changes
    }

    fn get_label(&self) -> Option<&str> {
        self.label.as_deref()
    }

    fn set_lines(&mut self, mut new_lines: Vec<String>) {
        if new_lines.is_empty() {
            new_lines.push("".to_string());
        }
        self.lines = new_lines;
        self.active_line_idx =
            min(self.active_line_idx, self.lines.len().saturating_sub(1));
        self.clamp_cursor_to_current_line();
    }

    fn set_active_line_index(&mut self, index: usize) {
        self.active_line_idx =
            min(index, self.lines.len().saturating_sub(1));
        self.clamp_cursor_to_current_line();
    }

    fn set_cursor_char_pos_in_active_line(&mut self, pos: usize) {
        self.cursor_char_pos = pos;
        self.clamp_cursor_to_current_line();
    }

    fn set_has_unsaved_changes(&mut self, changed: bool) {
        self.unsaved_changes = changed;
    }

    fn insert_char_at_cursor(&mut self, ch: char) {
        let char_pos = self.cursor_char_pos; // Read before mutable borrow of self.lines
        let active_idx = self.active_line_idx;
        let mut modified = false;

        if let Some(line) = self.lines.get_mut(active_idx) {
            let byte_idx = line
                .char_indices()
                .nth(char_pos)
                .map_or(line.len(), |(idx, _)| idx);
            line.insert(byte_idx, ch);
            modified = true;
            // `line` borrow ends here
        }

        if modified {
            self.cursor_char_pos += 1; // Modify after `line` borrow ended
            self.unsaved_changes = true;
        }
    }

    fn delete_char_before_cursor(&mut self) {
        // Backspace
        if self.cursor_char_pos > 0 {
            let char_pos_to_delete = self.cursor_char_pos - 1;
            let active_idx = self.active_line_idx;
            let mut modified_in_line = false;

            if let Some(line) = self.lines.get_mut(active_idx) {
                if let Some((byte_idx, _)) =
                    line.char_indices().nth(char_pos_to_delete)
                {
                    line.remove(byte_idx);
                    modified_in_line = true;
                }
                // `line` borrow ends here
            }

            if modified_in_line {
                self.cursor_char_pos -= 1;
                self.unsaved_changes = true;
            }
        } else if self.active_line_idx > 0 {
            // At the beginning of a line (not the first line), merge with previous
            let idx_to_remove = self.active_line_idx;
            // Ensure the line to remove exists and there's a previous line
            if idx_to_remove < self.lines.len() {
                let line_to_append_content = self.lines.remove(idx_to_remove);
                // The line we are merging into is now at idx_to_remove - 1
                let target_line_idx = idx_to_remove - 1;

                let mut merged = false;
                if let Some(target_line) = self.lines.get_mut(target_line_idx) {
                    let original_target_len = target_line.chars().count();
                    target_line.push_str(&line_to_append_content);
                    // target_line borrow ends here
                    self.cursor_char_pos = original_target_len; // Set cursor after borrow
                    merged = true;
                }

                if merged {
                    self.active_line_idx = target_line_idx; // Update active_line_idx
                    self.unsaved_changes = true;
                }
            }
        }
    }

    fn delete_char_at_cursor(&mut self) {
        // Delete key
        let current_char_pos = self.cursor_char_pos;
        let current_active_line_idx = self.active_line_idx;
        let mut processed = false;

        // Try to delete within the current line
        if let Some(line_mut) = self.lines.get_mut(current_active_line_idx) {
            if current_char_pos < line_mut.chars().count() {
                if let Some((byte_idx, _)) =
                    line_mut.char_indices().nth(current_char_pos)
                {
                    line_mut.remove(byte_idx);
                    self.unsaved_changes = true;
                    // Cursor position does not change
                }
                processed = true;
            }
            // line_mut borrow ends here
        }

        // If not processed (i.e., cursor was at end of line), try to merge with next
        if !processed {
            if current_active_line_idx < self.lines.len() - 1 {
                // There is a next line
                let next_line_content =
                    self.lines.remove(current_active_line_idx + 1);
                // self.lines.remove() has happened.
                // Now get the current line again to append to it.
                if let Some(current_line_again) =
                    self.lines.get_mut(current_active_line_idx)
                {
                    current_line_again.push_str(&next_line_content);
                    self.unsaved_changes = true;
                    // Cursor position (self.cursor_char_pos) remains at current_char_pos,
                    // which was the end of the original current line.
                }
            }
        }
    }

    fn insert_newline_at_cursor(&mut self) {
        // Enter key
        let char_pos = self.cursor_char_pos;
        let current_active_idx = self.active_line_idx;
        let mut rest_of_line_opt: Option<String> = None;

        if let Some(line_mut_ref) = self.lines.get_mut(current_active_idx) {
            let byte_idx = line_mut_ref
                .char_indices()
                .nth(char_pos)
                .map_or(line_mut_ref.len(), |(idx, _)| idx);
            rest_of_line_opt = Some(line_mut_ref.split_off(byte_idx));
            // line_mut_ref's borrow ends here
        }

        if let Some(rest_of_line) = rest_of_line_opt {
            let new_active_idx = current_active_idx + 1;
            self.lines.insert(new_active_idx, rest_of_line);
            self.active_line_idx = new_active_idx; // Update after insert
            self.cursor_char_pos = 0;
            self.unsaved_changes = true;
        }
    }

    fn move_cursor_left(&mut self) {
        if self.cursor_char_pos > 0 {
            self.cursor_char_pos -= 1;
        } else if self.active_line_idx > 0 {
            // Move to end of previous line
            self.active_line_idx -= 1;
            // active_line_idx is updated, now clamp/set cursor_char_pos
            let new_cursor_pos = self
                .lines
                .get(self.active_line_idx)
                .map_or(0, |prev_line| prev_line.chars().count());
            self.cursor_char_pos = new_cursor_pos;
        }
    }

    fn move_cursor_right(&mut self) {
        let current_line_len = self
            .lines
            .get(self.active_line_idx)
            .map_or(0, |line| line.chars().count());

        if self.cursor_char_pos < current_line_len {
            self.cursor_char_pos += 1;
        } else if self.active_line_idx < self.lines.len() - 1 {
            // Move to start of next line
            self.active_line_idx += 1;
            self.cursor_char_pos = 0;
        }
    }

    fn move_cursor_up(&mut self) {
        if self.active_line_idx > 0 {
            self.active_line_idx -= 1;
            self.clamp_cursor_to_current_line(); // Relies on updated active_line_idx
        }
    }

    fn move_cursor_down(&mut self) {
        if self.active_line_idx < self.lines.len() - 1 {
            self.active_line_idx += 1;
            self.clamp_cursor_to_current_line(); // Relies on updated active_line_idx
        }
    }
}
