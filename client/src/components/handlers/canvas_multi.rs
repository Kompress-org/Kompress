// src/components/handlers/canvas_multi.rs
use ratatui::{
    widgets::{Paragraph, Block, Borders},
    layout::{Layout, Constraint, Direction, Rect},
    style::{Style, Modifier},
    text::{Line, Span},
    Frame,
    prelude::Alignment,
};
use crate::config::colors::themes::Theme;
use crate::state::pages::canvas_state::CanvasState; // Ensure this trait is adapted
use crate::state::app::highlight::HighlightState;
use std::cmp::{min, max};

// Note to user: The CanvasState trait will need to be significantly adapted.
// It should effectively manage a multiline text buffer.
// - `inputs` (passed to this function) should be the lines from CanvasState.
// - `current_field_idx` (passed here) should be the active line index from CanvasState.
// - `form_state.current_cursor_pos()` should return cursor char position in the active line.
// - CanvasState should ensure `inputs` is ideally never empty (e.g., init with `vec!["".to_string()]`).

pub fn render_canvas(
    f: &mut Frame,
    area: Rect, // Total area for this component
    form_state: &impl CanvasState,
    fields: &[&str], // fields[0] is an optional label for the editor
    inputs: &[&String], // These are the lines of text for the editor
    current_field_idx: &usize, // Active_line_idx within editor_lines
    theme: &Theme,
    is_edit_mode: bool,
    highlight_state: &HighlightState,
) -> Option<Rect> {
    // Interpret parameters for the multiline editor context
    let editor_label_str = fields.get(0).filter(|s| !s.is_empty()).map(|s| *s);
    let editor_lines = inputs; // These are the lines of text
    let active_line_idx = *current_field_idx; // Current active line
    let cursor_char_pos_in_active_line = form_state.current_cursor_pos();

    // Determine layout: optional label column, editor column
    let (label_column_rect_opt, editor_area_rect) =
        if editor_label_str.is_some() {
            let chunks = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([
                    Constraint::Percentage(30), // Label width
                    Constraint::Percentage(70), // Editor width
                ])
                .split(area);
            (Some(chunks[0]), chunks[1])
        } else {
            (None, area) // Editor takes full area if no label
        };

    // --- Input Block Setup ---
    let num_lines_in_editor = editor_lines.len().max(1); // Ensure at least 1 line height
    let editor_content_height = num_lines_in_editor as u16;
    let desired_input_block_height = editor_content_height + 2; // +2 for borders
    let input_block_actual_height =
        desired_input_block_height.min(editor_area_rect.height);

    let border_style = if form_state.has_unsaved_changes() {
        Style::default().fg(theme.warning)
    } else if is_edit_mode {
        Style::default().fg(theme.accent)
    } else {
        Style::default().fg(theme.secondary)
    };

    let input_container_widget = Block::default()
        .borders(Borders::ALL)
        .border_style(border_style)
        .style(Style::default().bg(theme.bg));

    let input_block_rect = Rect {
        x: editor_area_rect.x,
        y: editor_area_rect.y,
        width: editor_area_rect.width,
        height: input_block_actual_height,
    };

    f.render_widget(&input_container_widget, input_block_rect);

    let text_lines_render_area =
        input_container_widget.inner(input_block_rect);

    if text_lines_render_area.height == 0 || text_lines_render_area.width == 0 {
        return None; // No space to render text or cursor
    }

    let line_rows_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints(
            std::iter::repeat(Constraint::Length(1))
                .take(num_lines_in_editor)
                .collect::<Vec<_>>(),
        )
        .split(text_lines_render_area);

    let mut active_line_render_rect = None;

    // --- Render Label (if any) ---
    if let Some(label_col_rect) = label_column_rect_opt {
        if let Some(label_text) = editor_label_str {
            let label_paragraph = Paragraph::new(Line::from(Span::styled(
                format!("{}:", label_text),
                Style::default().fg(theme.fg),
            )));
            let label_y_pos = if input_block_rect.height > 0 {
                input_block_rect.y + 1 // Align with first text line
            } else {
                input_block_rect.y
            };
            let label_render_rect = Rect {
                x: label_col_rect.x,
                y: label_y_pos.min(label_col_rect.y + label_col_rect.height.saturating_sub(1)),
                width: label_col_rect.width.saturating_sub(1), // Prevent overflow
                height: 1,
            };
            if label_render_rect.area() > 0 {
                 f.render_widget(label_paragraph, label_render_rect);
            }
        }
    }

    // --- Render Text Lines and Cursor ---
    for (line_idx, current_line_str_ref) in editor_lines.iter().enumerate() {
        if line_idx >= line_rows_layout.len() { // Not enough vertical space in layout
            break;
        }

        let is_active_line = line_idx == active_line_idx;
        let text_content = current_line_str_ref.as_str();
        let text_len = text_content.chars().count();
        let current_line_target_rect = line_rows_layout[line_idx];

        let line_widget_content: Line; // Stores the styled Line for the paragraph

        // Define base styles for text
        let style_active_text = Style::default().fg(theme.highlight);
        let style_inactive_text = Style::default().fg(theme.fg);
        let style_highlight_selection_bg = Style::default().fg(theme.highlight).bg(theme.highlight_bg).add_modifier(Modifier::BOLD);

        // Determine the base style for text on this line (active/inactive)
        let base_text_style_for_line = if is_active_line && is_edit_mode {
            style_active_text
        } else {
            style_inactive_text
        };

        match highlight_state {
            HighlightState::Off => {
                line_widget_content = Line::from(Span::styled(
                    text_content,
                    base_text_style_for_line,
                ));
            }
            HighlightState::Characterwise { anchor } => {
                let (anchor_ln_idx, anchor_char_idx) = *anchor;
                let current_ln_idx = active_line_idx;
                let current_char_idx_on_line = cursor_char_pos_in_active_line;

                let selection_start_ln = min(anchor_ln_idx, current_ln_idx);
                let selection_end_ln = max(anchor_ln_idx, current_ln_idx);

                // Char pos on the line that starts the selection
                let sel_start_char = if anchor_ln_idx == current_ln_idx { min(anchor_char_idx, current_char_idx_on_line) }
                                     else if anchor_ln_idx < current_ln_idx { anchor_char_idx }
                                     else { current_char_idx_on_line };
                // Char pos on the line that ends the selection
                let sel_end_char = if anchor_ln_idx == current_ln_idx { max(anchor_char_idx, current_char_idx_on_line) }
                                   else if anchor_ln_idx < current_ln_idx { current_char_idx_on_line }
                                   else { anchor_char_idx };

                if line_idx >= selection_start_ln && line_idx <= selection_end_ln {
                    // This line is part of the selection
                    let text_style_within_selection = if is_edit_mode { style_active_text } else { style_inactive_text };

                    if selection_start_ln == selection_end_ln { // Single-line selection
                        let start_h = sel_start_char.min(text_len);
                        let end_h = sel_end_char.min(text_len); // end_h is inclusive char index

                        let before: String = text_content.chars().take(start_h).collect();
                        let highlighted: String = text_content.chars().skip(start_h).take(end_h.saturating_sub(start_h) + 1).collect();
                        let after: String = text_content.chars().skip(end_h + 1).collect();
                        line_widget_content = Line::from(vec![
                            Span::styled(before, text_style_within_selection),
                            Span::styled(highlighted, style_highlight_selection_bg),
                            Span::styled(after, text_style_within_selection),
                        ]);
                    } else if line_idx == selection_start_ln { // Start of multi-line selection
                        let start_h = sel_start_char.min(text_len);
                        let before: String = text_content.chars().take(start_h).collect();
                        let highlighted: String = text_content.chars().skip(start_h).collect();
                        line_widget_content = Line::from(vec![
                            Span::styled(before, text_style_within_selection),
                            Span::styled(highlighted, style_highlight_selection_bg),
                        ]);
                    } else if line_idx == selection_end_ln { // End of multi-line selection
                        let end_h_inclusive = sel_end_char.min(if text_len > 0 { text_len - 1 } else { 0 });
                        let highlighted: String = text_content.chars().take(end_h_inclusive + 1).collect();
                        let after: String = text_content.chars().skip(end_h_inclusive + 1).collect();
                        line_widget_content = Line::from(vec![
                            Span::styled(highlighted, style_highlight_selection_bg),
                            Span::styled(after, text_style_within_selection),
                        ]);
                    } else { // Middle of multi-line selection
                        line_widget_content = Line::from(Span::styled(text_content, style_highlight_selection_bg));
                    }
                } else { // Line is outside character-wise selection
                    line_widget_content = Line::from(Span::styled(text_content, base_text_style_for_line));
                }
            }
            HighlightState::Linewise { anchor_line } => {
                let selection_start_ln = min(*anchor_line, active_line_idx);
                let selection_end_ln = max(*anchor_line, active_line_idx);

                if line_idx >= selection_start_ln && line_idx <= selection_end_ln {
                    line_widget_content = Line::from(Span::styled(text_content, style_highlight_selection_bg));
                } else {
                    line_widget_content = Line::from(Span::styled(text_content, base_text_style_for_line));
                }
            }
        }

        let line_paragraph = Paragraph::new(line_widget_content).alignment(Alignment::Left);
        f.render_widget(line_paragraph, current_line_target_rect);

        if is_active_line {
            active_line_render_rect = Some(current_line_target_rect);
            if is_edit_mode {
                let max_cursor_x_offset = current_line_target_rect.width.saturating_sub(0); // Allow cursor at end of line
                let cursor_x_offset = (cursor_char_pos_in_active_line as u16).min(max_cursor_x_offset);
                let cursor_x = current_line_target_rect.x + cursor_x_offset;
                let cursor_y = current_line_target_rect.y;
                f.set_cursor_position((cursor_x, cursor_y));
            }
        }
    }

    // Handle case for an empty editor (e.g., initial state with one empty line)
    if editor_lines.is_empty() && num_lines_in_editor == 1 && active_line_idx == 0 && !line_rows_layout.is_empty() {
        let target_rect = line_rows_layout[0];
        // Render an empty paragraph if needed, or just set cursor
        // The loop above wouldn't run, so active_line_render_rect wouldn't be set.
        active_line_render_rect = Some(target_rect);
        if is_edit_mode {
             let cursor_x = target_rect.x + cursor_char_pos_in_active_line as u16;
             let cursor_y = target_rect.y;
             f.set_cursor_position((cursor_x, cursor_y));
        }
    }

    active_line_render_rect
}
