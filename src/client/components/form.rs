// src/client/components/form.rs
use ratatui::{
    widgets::{Paragraph, Block, Borders},
    layout::{Layout, Constraint, Direction, Rect, Margin},
    style::Style,
    text::{Line, Span, Text},
    Frame,
};
use crate::client::colors::Theme;

pub fn render_form(
    f: &mut Frame,
    area: Rect,
    fields: &[&str],
    current_field: &usize,
    inputs: &[&String],
    theme: &Theme,
) {
    // Create a block for the Adresar card
    let adresar_card = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme.border))
        .title(" Adresar ")
        .style(Style::default().bg(theme.bg).fg(theme.fg));

    // Render the card first
    f.render_widget(adresar_card, area);

    // Define the inner area for the form (inside the card)
    let inner_area = area.inner(Margin {
        horizontal: 1,
        vertical: 1,
    });

    // Split the inner area into a single column layout
    let form_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints(vec![Constraint::Length(1); fields.len()]) // Each field takes 1 row
        .split(inner_area);

    for (i, field) in fields.iter().enumerate() {
        let input = inputs[i].clone();
        let is_active = i == *current_field;

        // Split each row into two parts: label and input
        let row_chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(30), Constraint::Percentage(70)])
            .split(form_chunks[i]);

        // Render the label on the left
        let label = Paragraph::new(Line::from(Span::styled(
            field.to_string(),
            Style::default().fg(theme.fg),
        )));
        f.render_widget(label, row_chunks[0]);

        // Render the input on the right
        let input_block = Block::default()
            .borders(if is_active {
                Borders::ALL // Add a border around the active field
            } else {
                Borders::NONE
            })
            .border_style(Style::default().fg(theme.accent)); // Use the accent color for the border

        let input_paragraph = Paragraph::new(input.as_str())
            .block(input_block)
            .style(if is_active {
                Style::default().fg(theme.highlight)
            } else {
                Style::default().fg(theme.fg)
            });

        f.render_widget(input_paragraph, row_chunks[1]);

        // Render the cursor in the active field
        if is_active {
            let cursor_x = row_chunks[1].x + input.len() as u16 + 1; // Calculate cursor position
            let cursor_y = row_chunks[1].y;
            f.set_cursor(cursor_x, cursor_y); // Set the cursor position
        }
    }
}
