// client/src/functions/modes/navigation/add_logic_nav.rs
use crate::config::binds::config::Config;
use crate::state::{
    app::state::AppState,
    pages::add_logic::{AddLogicFocus, AddLogicState},
    app::buffer::AppView,
    app::buffer::BufferState,
};
use crate::state::pages::canvas_state::CanvasState;
use crossterm::event::{KeyEvent, KeyCode}; // Added KeyCode here
use crate::services::GrpcClient;
use tokio::sync::mpsc;
use anyhow::Result;
use common::proto::multieko2::table_script::{PostTableScriptRequest};
// Import the trait your BasicMultilineEditor implements
use crate::state::pages::multi_canvas_state::MultilineEditorState;

pub type SaveLogicResultSender = mpsc::Sender<Result<String>>;

pub fn handle_add_logic_navigation(
    key: KeyEvent,
    config: &Config,
    app_state: &mut AppState,
    add_logic_state: &mut AddLogicState,
    is_edit_mode: &mut bool,
    buffer_state: &mut BufferState,
    grpc_client: GrpcClient,
    save_logic_sender: SaveLogicResultSender,
    command_message: &mut String,
) -> bool {
    let action = config.get_general_action(key.code, key.modifiers).map(String::from);
    let mut handled = false;

    // Check if focus is on canvas input fields (single-line ones)
    let _focus_on_canvas_inputs = matches!( // Renamed as it's not directly used below for multiline
        add_logic_state.current_focus,
        AddLogicFocus::InputLogicName | AddLogicFocus::InputTargetColumn | AddLogicFocus::InputDescription
    );

    // Handle script content editing separately (multiline)
    if *is_edit_mode && add_logic_state.current_focus == AddLogicFocus::InputScriptContent {
        // Use methods from MultilineEditorState trait
        match key.code {
            KeyCode::Char(c) => {
                add_logic_state.script_editor.insert_char_at_cursor(c);
                add_logic_state.script_editor.set_has_unsaved_changes(true); // Mark editor as changed
                // add_logic_state.has_unsaved_changes = true; // Optionally mark the whole page state
                handled = true;
            }
            KeyCode::Enter => {
                add_logic_state.script_editor.insert_newline_at_cursor();
                add_logic_state.script_editor.set_has_unsaved_changes(true);
                // Scrolling is handled internally by the editor's state or renderer,
                // or by dedicated scroll commands if you add them.
                // We don't directly manipulate scroll here anymore.
                handled = true;
            }
            KeyCode::Backspace => {
                add_logic_state.script_editor.delete_char_before_cursor();
                add_logic_state.script_editor.set_has_unsaved_changes(true);
                handled = true;
            }
            // Add other key handling for the multiline editor as needed:
            // KeyCode::Delete => {
            //     add_logic_state.script_editor.delete_char_at_cursor();
            //     add_logic_state.script_editor.set_has_unsaved_changes(true);
            //     handled = true;
            // }
            // KeyCode::Left => {
            //     add_logic_state.script_editor.move_cursor_left();
            //     handled = true;
            // }
            // KeyCode::Right => {
            //     add_logic_state.script_editor.move_cursor_right();
            //     handled = true;
            // }
            KeyCode::Up => { // In edit mode, up in multiline editor moves cursor up a line
                add_logic_state.script_editor.move_cursor_up();
                handled = true;
            }
            KeyCode::Down => { // In edit mode, down in multiline editor moves cursor down a line
                add_logic_state.script_editor.move_cursor_down();
                handled = true;
            }
            // Potentially PageUp, PageDown, Home, End etc.
            _ => {} // Let other handlers or default behavior take over
        }
    }

    if !handled {
        match action.as_deref() {
            Some("exit_view") | Some("cancel_action") => {
                buffer_state.update_history(AppView::Admin);
                app_state.ui.focus_outside_canvas = true;
                *command_message = "Exited Add Logic".to_string();
                handled = true;
            }
            Some("next_field") => { // Tab
                let previous_focus = add_logic_state.current_focus;
                add_logic_state.current_focus = match add_logic_state.current_focus {
                    AddLogicFocus::InputLogicName => AddLogicFocus::InputTargetColumn,
                    AddLogicFocus::InputTargetColumn => AddLogicFocus::InputDescription,
                    AddLogicFocus::InputDescription => AddLogicFocus::InputScriptContent,
                    AddLogicFocus::InputScriptContent => AddLogicFocus::SaveButton, // Move from script editor to Save
                    AddLogicFocus::SaveButton => AddLogicFocus::CancelButton,
                    AddLogicFocus::CancelButton => AddLogicFocus::InputLogicName,
                };

                if matches!(previous_focus, AddLogicFocus::InputLogicName | AddLogicFocus::InputTargetColumn) {
                    if matches!(add_logic_state.current_focus, AddLogicFocus::InputTargetColumn | AddLogicFocus::InputDescription) {
                        let new_field = match add_logic_state.current_focus {
                            AddLogicFocus::InputTargetColumn => 1,
                            AddLogicFocus::InputDescription => 2,
                            _ => 0,
                        };
                        add_logic_state.set_current_field(new_field);
                    }
                }

                app_state.ui.focus_outside_canvas = !matches!(
                    add_logic_state.current_focus,
                    AddLogicFocus::InputLogicName | AddLogicFocus::InputTargetColumn | AddLogicFocus::InputDescription | AddLogicFocus::InputScriptContent
                );

                *command_message = format!("Focus: {:?}", add_logic_state.current_focus);
                *is_edit_mode = matches!(add_logic_state.current_focus,
                    AddLogicFocus::InputLogicName | AddLogicFocus::InputTargetColumn |
                    AddLogicFocus::InputDescription | AddLogicFocus::InputScriptContent);
                handled = true;
            }
            Some("prev_field") => { // Shift-Tab
                let _previous_focus = add_logic_state.current_focus; // Keep for potential future use
                add_logic_state.current_focus = match add_logic_state.current_focus {
                    AddLogicFocus::InputLogicName => AddLogicFocus::CancelButton,
                    AddLogicFocus::InputTargetColumn => AddLogicFocus::InputLogicName,
                    AddLogicFocus::InputDescription => AddLogicFocus::InputTargetColumn,
                    AddLogicFocus::InputScriptContent => AddLogicFocus::InputDescription, // Move from script editor to Description
                    AddLogicFocus::SaveButton => AddLogicFocus::InputScriptContent,
                    AddLogicFocus::CancelButton => AddLogicFocus::SaveButton,
                };

                // This logic for setting single-line canvas field might need adjustment
                // if previous_focus was InputScriptContent
                if matches!(add_logic_state.current_focus, AddLogicFocus::InputLogicName | AddLogicFocus::InputTargetColumn | AddLogicFocus::InputDescription) {
                     let new_field_index = match add_logic_state.current_focus {
                        AddLogicFocus::InputLogicName => 0,
                        AddLogicFocus::InputTargetColumn => 1,
                        AddLogicFocus::InputDescription => 2,
                        _ => add_logic_state.current_field(), // Should not happen
                    };
                    add_logic_state.set_current_field(new_field_index);
                }


                app_state.ui.focus_outside_canvas = !matches!(
                    add_logic_state.current_focus,
                    AddLogicFocus::InputLogicName | AddLogicFocus::InputTargetColumn | AddLogicFocus::InputDescription | AddLogicFocus::InputScriptContent
                );

                *command_message = format!("Focus: {:?}", add_logic_state.current_focus);
                *is_edit_mode = matches!(add_logic_state.current_focus,
                    AddLogicFocus::InputLogicName | AddLogicFocus::InputTargetColumn |
                    AddLogicFocus::InputDescription | AddLogicFocus::InputScriptContent);
                handled = true;
            }
            // "next_option" and "previous_option" (likely right/left arrow in non-edit mode)
            // These typically navigate between focusable elements like buttons or cycle through fields.
            // If current focus is InputScriptContent and not in edit mode, these might scroll the content.
            Some("next_option") => {
                if !*is_edit_mode && add_logic_state.current_focus == AddLogicFocus::InputScriptContent {
                    // TODO: Implement horizontal scroll for BasicMultilineEditor if needed
                    // add_logic_state.script_editor.scroll_right();
                    *command_message = "Horizontal scroll right (not implemented for script editor)".to_string();
                    handled = true;
                } else {
                    // Default horizontal navigation logic (copied from next_field for now, adjust as needed)
                    add_logic_state.current_focus = match add_logic_state.current_focus {
                        AddLogicFocus::InputLogicName => AddLogicFocus::InputTargetColumn,
                        AddLogicFocus::InputTargetColumn => AddLogicFocus::InputDescription,
                        AddLogicFocus::InputDescription => AddLogicFocus::InputScriptContent,
                        AddLogicFocus::InputScriptContent => AddLogicFocus::SaveButton,
                        AddLogicFocus::SaveButton => AddLogicFocus::CancelButton,
                        AddLogicFocus::CancelButton => AddLogicFocus::InputLogicName,
                    };
                    if matches!(add_logic_state.current_focus, AddLogicFocus::InputLogicName | AddLogicFocus::InputTargetColumn | AddLogicFocus::InputDescription) {
                        let new_field = match add_logic_state.current_focus {
                            AddLogicFocus::InputLogicName => 0,
                            AddLogicFocus::InputTargetColumn => 1,
                            AddLogicFocus::InputDescription => 2,
                            _ => add_logic_state.current_field(),
                        };
                        add_logic_state.set_current_field(new_field);
                    }
                    app_state.ui.focus_outside_canvas = !matches!(
                        add_logic_state.current_focus,
                        AddLogicFocus::InputLogicName | AddLogicFocus::InputTargetColumn | AddLogicFocus::InputDescription | AddLogicFocus::InputScriptContent
                    );
                    *command_message = format!("Focus: {:?}", add_logic_state.current_focus);
                    *is_edit_mode = matches!(add_logic_state.current_focus,
                        AddLogicFocus::InputLogicName | AddLogicFocus::InputTargetColumn |
                        AddLogicFocus::InputDescription | AddLogicFocus::InputScriptContent);
                    handled = true;
                }
            }
            Some("previous_option") => {
                 if !*is_edit_mode && add_logic_state.current_focus == AddLogicFocus::InputScriptContent {
                    // TODO: Implement horizontal scroll for BasicMultilineEditor if needed
                    // add_logic_state.script_editor.scroll_left();
                    *command_message = "Horizontal scroll left (not implemented for script editor)".to_string();
                    handled = true;
                } else {
                    // Default horizontal navigation logic (copied from prev_field for now, adjust as needed)
                    add_logic_state.current_focus = match add_logic_state.current_focus {
                        AddLogicFocus::InputLogicName => AddLogicFocus::CancelButton,
                        AddLogicFocus::InputTargetColumn => AddLogicFocus::InputLogicName,
                        AddLogicFocus::InputDescription => AddLogicFocus::InputTargetColumn,
                        AddLogicFocus::InputScriptContent => AddLogicFocus::InputDescription,
                        AddLogicFocus::SaveButton => AddLogicFocus::InputScriptContent,
                        AddLogicFocus::CancelButton => AddLogicFocus::SaveButton,
                    };
                     if matches!(add_logic_state.current_focus, AddLogicFocus::InputLogicName | AddLogicFocus::InputTargetColumn | AddLogicFocus::InputDescription) {
                        let new_field = match add_logic_state.current_focus {
                            AddLogicFocus::InputLogicName => 0,
                            AddLogicFocus::InputTargetColumn => 1,
                            AddLogicFocus::InputDescription => 2,
                            _ => add_logic_state.current_field(),
                        };
                        add_logic_state.set_current_field(new_field);
                    }
                    app_state.ui.focus_outside_canvas = !matches!(
                        add_logic_state.current_focus,
                        AddLogicFocus::InputLogicName | AddLogicFocus::InputTargetColumn | AddLogicFocus::InputDescription | AddLogicFocus::InputScriptContent
                    );
                    *command_message = format!("Focus: {:?}", add_logic_state.current_focus);
                    *is_edit_mode = matches!(add_logic_state.current_focus,
                        AddLogicFocus::InputLogicName | AddLogicFocus::InputTargetColumn |
                        AddLogicFocus::InputDescription | AddLogicFocus::InputScriptContent);
                    handled = true;
                }
            }
            Some("select") => { // Enter key in navigation mode
                match add_logic_state.current_focus {
                    AddLogicFocus::SaveButton => {
                        if let Some(table_def_id) = add_logic_state.selected_table_id {
                            // Use the new get_script_content method
                            let script_content = add_logic_state.get_script_content();
                            if add_logic_state.target_column_input.trim().is_empty() {
                                *command_message = "Cannot save: Target Column cannot be empty.".to_string();
                            } else if script_content.trim().is_empty() { // Check content from editor
                                *command_message = "Cannot save: Script Content cannot be empty.".to_string();
                            } else {
                                *command_message = "Saving logic script...".to_string();
                                app_state.show_loading_dialog("Saving Script", "Please wait...");

                                let request = PostTableScriptRequest {
                                    table_definition_id: table_def_id,
                                    target_column: add_logic_state.target_column_input.trim().to_string(),
                                    script: script_content.trim().to_string(), // Use content from editor
                                    description: add_logic_state.description_input.trim().to_string(),
                                };

                                let mut client_clone = grpc_client.clone();
                                let sender_clone = save_logic_sender.clone();

                                tokio::spawn(async move {
                                    let result = client_clone.post_table_script(request).await
                                        .map(|res| format!("Script saved with ID: {}", res.id))
                                        .map_err(|e| anyhow::anyhow!("gRPC call failed: {}", e));
                                    let _ = sender_clone.send(result).await;
                                });
                            }
                        } else {
                            *command_message = "Cannot save: Table Definition ID is missing.".to_string();
                        }
                        handled = true;
                    }
                    AddLogicFocus::CancelButton => {
                        buffer_state.update_history(AppView::Admin);
                        app_state.ui.focus_outside_canvas = true;
                        *command_message = "Cancelled Add Logic".to_string();
                        handled = true;
                    }
                    // If Enter is pressed on an input field (including script content), switch to edit mode
                    AddLogicFocus::InputLogicName | AddLogicFocus::InputTargetColumn |
                    AddLogicFocus::InputDescription | AddLogicFocus::InputScriptContent => {
                        if !*is_edit_mode {
                             *is_edit_mode = true;
                             *command_message = "Edit mode: ON".to_string();
                             // Ensure focus_outside_canvas is false when entering edit mode for any input
                             app_state.ui.focus_outside_canvas = false;
                        }
                        handled = true;
                    }
                }
            }
            Some("toggle_edit_mode") => {
                *is_edit_mode = !*is_edit_mode;
                *command_message = format!("Edit mode: {}", if *is_edit_mode { "ON" } else { "OFF" });
                // When toggling edit mode, adjust focus_outside_canvas
                if *is_edit_mode {
                    // If entering edit mode, and focus is on an input, ensure canvas has focus
                    if matches!(add_logic_state.current_focus,
                        AddLogicFocus::InputLogicName | AddLogicFocus::InputTargetColumn |
                        AddLogicFocus::InputDescription | AddLogicFocus::InputScriptContent) {
                        app_state.ui.focus_outside_canvas = false;
                    }
                } else {
                    // If exiting edit mode, and focus was on an input, it might now be considered "outside"
                    // This depends on your desired navigation flow after exiting edit mode.
                    // For now, let's assume it stays on the element but is no longer editable.
                    // If you want focus to jump to a button, handle that explicitly.
                }
                handled = true;
            }
            // Handle script content scrolling when not in edit mode using arrow keys
            _ if !*is_edit_mode && add_logic_state.current_focus == AddLogicFocus::InputScriptContent => {
                // This specific block for action.as_deref() might be redundant if
                // KeyCode::Up/Down are handled directly above for edit mode.
                // However, if "move_up"/"move_down" are distinct actions in your config for non-edit mode scrolling:
                match action.as_deref() {
                    Some("move_up") => {
                        add_logic_state.script_editor.move_cursor_up(); // Or a dedicated scroll_up method
                        handled = true;
                    }
                    Some("move_down") => {
                        add_logic_state.script_editor.move_cursor_down(); // Or a dedicated scroll_down method
                        handled = true;
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    handled
}
