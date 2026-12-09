use serde::{Deserialize, Serialize};

use crate::proto::kompress::document_data as proto;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Paper {
    A4,
    Letter,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Orientation {
    Portrait,
    Landscape,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct TextPdfLayout {
    pub font_size_pt: u32,
    pub paper: Paper,
    pub orientation: Orientation,
    pub margin_top_mm: u32,
    pub margin_right_mm: u32,
    pub margin_bottom_mm: u32,
    pub margin_left_mm: u32,
}

/// Follows the Slovak STN 01 6910 letter layout: top ≥25 mm, left 25 mm,
/// right ≥15 mm; 10 pt is allowed for longer texts. The norm sets no bottom
/// margin; 20 mm is our choice.
impl Default for TextPdfLayout {
    fn default() -> Self {
        Self {
            font_size_pt: 10,
            paper: Paper::A4,
            orientation: Orientation::Portrait,
            margin_top_mm: 25,
            margin_right_mm: 15,
            margin_bottom_mm: 20,
            margin_left_mm: 25,
        }
    }
}

impl TextPdfLayout {
    pub fn validate(&self) -> Result<(), String> {
        if !(6..=24).contains(&self.font_size_pt) {
            return Err("PDF font size must be between 6 and 24 pt".into());
        }
        if [
            self.margin_top_mm,
            self.margin_right_mm,
            self.margin_bottom_mm,
            self.margin_left_mm,
        ]
        .iter()
        .any(|margin| *margin > 60)
        {
            return Err("PDF margins must be between 0 and 60 mm".into());
        }
        Ok(())
    }
}

impl TryFrom<proto::TextPdfLayout> for TextPdfLayout {
    type Error = String;

    fn try_from(value: proto::TextPdfLayout) -> Result<Self, Self::Error> {
        let layout = Self {
            font_size_pt: value.font_size_pt,
            paper: match proto::PdfPaper::try_from(value.paper) {
                Ok(proto::PdfPaper::A4) => Paper::A4,
                Ok(proto::PdfPaper::Letter) => Paper::Letter,
                _ => return Err("Invalid PDF paper".into()),
            },
            orientation: match proto::PdfOrientation::try_from(value.orientation) {
                Ok(proto::PdfOrientation::Portrait) => Orientation::Portrait,
                Ok(proto::PdfOrientation::Landscape) => Orientation::Landscape,
                _ => return Err("Invalid PDF orientation".into()),
            },
            margin_top_mm: value.margin_top_mm,
            margin_right_mm: value.margin_right_mm,
            margin_bottom_mm: value.margin_bottom_mm,
            margin_left_mm: value.margin_left_mm,
        };
        layout.validate()?;
        Ok(layout)
    }
}

impl From<TextPdfLayout> for proto::TextPdfLayout {
    fn from(value: TextPdfLayout) -> Self {
        Self {
            font_size_pt: value.font_size_pt,
            paper: match value.paper {
                Paper::A4 => proto::PdfPaper::A4,
                Paper::Letter => proto::PdfPaper::Letter,
            }
            .into(),
            orientation: match value.orientation {
                Orientation::Portrait => proto::PdfOrientation::Portrait,
                Orientation::Landscape => proto::PdfOrientation::Landscape,
            }
            .into(),
            margin_top_mm: value.margin_top_mm,
            margin_right_mm: value.margin_right_mm,
            margin_bottom_mm: value.margin_bottom_mm,
            margin_left_mm: value.margin_left_mm,
        }
    }
}
