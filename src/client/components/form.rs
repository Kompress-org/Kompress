// src/client/components/form.rs
use ratatui::{
    widgets::{Paragraph, Block, Borders},
    layout::{Layout, Constraint, Direction, Rect},
    style::Style,
    text::Line,
    Frame,
};
use crate::client::colors::PastelGrayTheme;

pub fn render_form(
    f: &mut Frame,
    area: Rect,
    fields: &[&str],
    current_field: &usize,
    inputs: &[&String],
) {
    let form_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints(vec![Constraint::Length(3); 8])
        .margin(1)
        .split(area);

    let form_blocks = form_chunks.iter().enumerate().map(|(_i, chunk)| {
        let chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
            .split(*chunk);

        vec![chunks[0], chunks[1]]
    }).flatten().collect::<Vec<Rect>>();

    for (i, field) in fields.iter().enumerate() {
        let input = inputs[i].clone();
        let is_active = i == *current_field;

        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(if is_active {
                PastelGrayTheme::ACCENT
            } else {
                PastelGrayTheme::FG_LIGHT
            }))
            .title(Line::from(field.to_string()))
            .style(Style::default().bg(PastelGrayTheme::BG).fg(PastelGrayTheme::FG));

        let paragraph = Paragraph::new(input.as_str())
            .block(block)
            .style(if is_active {
                Style::default().fg(PastelGrayTheme::HIGHLIGHT)
            } else {
                Style::default().fg(PastelGrayTheme::FG)
            });

        f.render_widget(paragraph, form_blocks[i]);
    }
}
