// src/client/components/form.rs
use ratatui::{
    widgets::Paragraph,
    layout::{Layout, Constraint, Direction, Rect},
    style::Style,
    text::{Line, Span},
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
    // Split the area into a single column layout
    let form_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints(vec![Constraint::Length(1); fields.len()]) // Each field takes 1 row
        .split(area);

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
        let input_paragraph = Paragraph::new(input.as_str()).style(if is_active {
            Style::default().fg(theme.highlight)
        } else {
            Style::default().fg(theme.fg)
        });
        f.render_widget(input_paragraph, row_chunks[1]);
    }
}
