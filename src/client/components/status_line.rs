// src/client/components/status_line.rs
use ratatui::{
    widgets::{Paragraph, Block},
    style::Style,
    layout::{Rect, Alignment},
    text::{Line, Span},
    Frame,
};
use crate::client::colors::Theme;

pub fn render_status_line(
    f: &mut Frame,
    area: Rect,
    current_dir: &str,
    theme: &Theme,
    is_edit_mode: bool
) {

    // Program name and version
    let program_info = format!("multieko2 v{}", env!("CARGO_PKG_VERSION"));

    let mode_text = if is_edit_mode {
        "[EDIT]"
    } else {
        "[READ-ONLY]"
    };

    // Render the status line
    let text = format!(" {} | {}", mode_text, current_dir);
    let paragraph = Paragraph::new(text)
        .style(Style::default().fg(theme.fg).bg(theme.bg));

    f.render_widget(paragraph, area);
}
