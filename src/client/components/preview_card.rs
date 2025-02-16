// src/client/components/preview_card.rs
use ratatui::{
    widgets::{Block, List, ListItem},
    layout::Rect,
    style::Style,
    text::Text,
    Frame,
};
use crate::client::colors::PastelGrayTheme;

pub fn render_preview_card(f: &mut Frame, area: Rect, fields: &[&String]) {
    let card = Block::default()
        .borders(ratatui::widgets::Borders::ALL)
        .border_style(Style::default().fg(DoomColors::HL))
        .title(" Preview Card ")
        .style(Style::default().bg(DoomColors::BG));

    let _inner_area = card.inner(area); // Prefix with underscore to indicate intentional unused
                                        
    let items = vec![
        ListItem::new(Text::from(format!("Firma: {}", fields[0]))),
        ListItem::new(Text::from(format!("Ulica: {}", fields[1]))),
        // ... other fields ...
    ];

    let list = List::new(items)
        .block(card)
        .style(Style::default().bg(DoomColors::BG).fg(DoomColors::FG));

    f.render_widget(list, area);
}
