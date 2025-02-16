// src/client/components/form.rs
use ratatui::{
    widgets::{Paragraph, Block, Borders},
    layout::{Layout, Constraint, Direction, Rect, Margin, Position},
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

    // Split the inner area into two columns: labels and inputs
    let columns = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(30), Constraint::Percentage(70)])
        .split(inner_area);

    // Create a bordered block for the input area
    let input_block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme.accent));

    // Render the labels on the left
    let label_area = columns[0];
    for (i, field) in fields.iter().enumerate() {
        let label = Paragraph::new(Line::from(Span::styled(
            field.to_string(),
            Style::default().fg(theme.fg),
        )));
        f.render_widget(label, Rect {
            x: label_area.x,
            y: label_area.y + i as u16,
            width: label_area.width,
            height: 1,
        });
    }

    // Render the inputs inside the bordered block
    let input_area = input_block.inner(columns[1]);
    f.render_widget(input_block, columns[1]);

    for (i, input) in inputs.iter().enumerate() {
        let input_paragraph = Paragraph::new(input.as_str())
            .style(if i == *current_field {
                Style::default().fg(theme.highlight)
            } else {
                Style::default().fg(theme.fg)
            });

        f.render_widget(input_paragraph, Rect {
            x: input_area.x,
            y: input_area.y + i as u16,
            width: input_area.width,
            height: 1,
        });

        // Render the cursor in the active field
        if i == *current_field {
            let cursor_x = input_area.x + input.len() as u16;
            let cursor_y = input_area.y + i as u16;
            f.set_cursor_position(Position::new(cursor_x, cursor_y));
        }
    }
}
