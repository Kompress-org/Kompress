// src/client/colors.rs
use ratatui::style::Color;

// Pastel Gray Theme
pub struct PastelGrayTheme;

impl PastelGrayTheme {
    // Background colors
    pub const BG: Color = Color::Rgb(245, 245, 245); // Light gray
    pub const BG_DARK: Color = Color::Rgb(220, 220, 220); // Slightly darker gray

    // Text colors
    pub const FG: Color = Color::Rgb(64, 64, 64); // Dark gray
    pub const FG_LIGHT: Color = Color::Rgb(128, 128, 128); // Medium gray

    // Accent colors
    pub const ACCENT: Color = Color::Rgb(173, 216, 230); // Pastel blue
    pub const WARNING: Color = Color::Rgb(255, 182, 193); // Pastel pink
    pub const HIGHLIGHT: Color = Color::Rgb(152, 251, 152); // Pastel green
}
