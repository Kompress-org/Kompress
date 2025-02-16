// src/client/colors.rs
use ratatui::style::Color;

#[derive(Debug, Clone)]
pub struct Theme {
    pub bg: Color,
    pub fg: Color,
    pub accent: Color,
    pub highlight: Color,
    pub warning: Color,
    pub border: Color,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            bg: Color::Rgb(245, 245, 245), // Light gray
            fg: Color::Rgb(64, 64, 64),    // Dark gray
            accent: Color::Rgb(173, 216, 230), // Pastel blue
            highlight: Color::Rgb(152, 251, 152), // Pastel green
            warning: Color::Rgb(255, 182, 193), // Pastel pink
            border: Color::Rgb(220, 220, 220), // Light gray border
        }
    }
}
