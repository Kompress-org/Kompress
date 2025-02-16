// src/client/components/command_line.rs
use ratatui::{
    widgets::{Block, Paragraph},
    style::Style,
    layout::Rect,
    Frame,
};
use crate::client::colors::Theme;

pub fn render_command_line(f: &mut Frame, area: Rect, input: &str, active: bool, theme: &Theme) {
    let prompt = if active {
        ": (w = save, q = quit)"
    } else {
        "Press ':' for commands (w = save, q = quit)"
    };
    let style = if active {
        Style::default().fg(theme.accent)
    } else {
        Style::default().fg(theme.fg)
    };

    let paragraph = Paragraph::new(format!("{}{}", prompt, input))
        .block(Block::default().style(Style::default().bg(theme.bg)))
        .style(style);

    f.render_widget(paragraph, area);
}
