use common::field_type::FieldType;
use serde::{Deserialize, Serialize};

/// What one field is filled with when a new row appears.
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum FieldBehaviour {
    /// Nothing. Spelled out so a table can opt a field out of a rule it would
    /// otherwise inherit.
    Unset,
    /// The value from the row that was left.
    Copy,
    /// The value last typed into this field, whichever row that was.
    Sticky,
    /// The value from the row that was left, with its trailing number raised by
    /// one and its width kept: `2026/0417` becomes `2026/0418`.
    #[serde(rename = "+1")]
    Increment,
    /// Today's date.
    Today,
    /// Empty, even where a new row would otherwise install a default.
    Clear,
}

impl FieldBehaviour {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Unset => "unset",
            Self::Copy => "copy",
            Self::Sticky => "sticky",
            Self::Increment => "+1",
            Self::Today => "today",
            Self::Clear => "clear",
        }
    }

    /// What the rule does, phrased for the reader of a completion list. Kept in
    /// step with the comments at the top of `form_navigation.toml`, so the two
    /// places a user meets these words say the same thing.
    pub fn description(&self) -> &'static str {
        match self {
            Self::Unset => "nothing — opt the field out of a rule",
            Self::Copy => "the value from the last saved row",
            Self::Sticky => "the value you last typed in this field, on any row",
            Self::Increment => "the copied value, trailing number raised by one",
            Self::Today => "today's date, written the way the field displays it",
            Self::Clear => "empty, even where a new row installs a default",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "unset" => Some(Self::Unset),
            "copy" => Some(Self::Copy),
            "sticky" => Some(Self::Sticky),
            "+1" => Some(Self::Increment),
            "today" => Some(Self::Today),
            "clear" => Some(Self::Clear),
            _ => None,
        }
    }

    pub const ALL: [Self; 6] = [
        Self::Unset,
        Self::Copy,
        Self::Sticky,
        Self::Increment,
        Self::Today,
        Self::Clear,
    ];

    /// Whether this rule makes sense for a field of `field_type`: today only
    /// for a date, a raised number only for text and whole numbers.
    pub fn fits(self, field_type: &FieldType) -> bool {
        match self {
            Self::Today => matches!(field_type, FieldType::Date),
            Self::Increment => {
                matches!(field_type, FieldType::Text) || field_type.is_integer()
            }
            Self::Unset | Self::Copy | Self::Sticky | Self::Clear => true,
        }
    }
}

/// Find the phone field associated with a schema field named `<phone>_ext`.
pub fn phone_number_field_index<'a>(
    extension_key: &str,
    extension_type: Option<&FieldType>,
    fields: impl IntoIterator<Item = (&'a str, Option<&'a FieldType>)>,
) -> Option<usize> {
    if !matches!(extension_type, Some(FieldType::PhoneExtension)) {
        return None;
    }
    let number_key = extension_key.strip_suffix("_ext")?;
    fields.into_iter().position(|(key, field_type)| {
        key == number_key && matches!(field_type, Some(FieldType::Phone))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use common::field_type::FieldPrecision;

    #[test]
    fn today_fits_only_dates_and_increment_only_text_and_integers() {
        let precision = FieldPrecision::default();
        assert!(FieldBehaviour::Today.fits(&FieldType::Date));
        assert!(!FieldBehaviour::Today.fits(&FieldType::Text));
        assert!(!FieldBehaviour::Today.fits(&FieldType::Instant(precision)));
        assert!(!FieldBehaviour::Today.fits(&FieldType::RawDateTime(precision)));
        assert!(!FieldBehaviour::Today.fits(&FieldType::Time(precision)));
        assert!(FieldBehaviour::Increment.fits(&FieldType::Text));
        assert!(FieldBehaviour::Increment.fits(&FieldType::Int));
        assert!(FieldBehaviour::Increment.fits(&FieldType::BigInt));
        assert!(!FieldBehaviour::Increment.fits(&FieldType::Numeric));
        assert!(!FieldBehaviour::Increment.fits(&FieldType::Money));
        assert!(!FieldBehaviour::Increment.fits(&FieldType::Date));
        for field_type in [FieldType::Money, FieldType::Boolean, FieldType::Link("t".into())] {
            assert!(FieldBehaviour::Copy.fits(&field_type));
            assert!(FieldBehaviour::Sticky.fits(&field_type));
            assert!(FieldBehaviour::Clear.fits(&field_type));
        }
    }
}
