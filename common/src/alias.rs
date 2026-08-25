use icu_casemap::CaseMapper;
use unicode_normalization::UnicodeNormalization;
use unicode_properties::emoji::{
    is_emoji_presentation_selector, is_tag_character, is_text_presentation_selector, is_zwj,
};
use unicode_properties::{GeneralCategoryGroup, UnicodeEmoji, UnicodeGeneralCategory};

/// PostgreSQL's identifier limit. Display aliases are used as result-column
/// labels in a few query paths, so the limit is measured in UTF-8 bytes.
pub const MAX_ALIAS_BYTES: usize = 63;

/// The case-insensitive key used to compare public table names. Table names
/// have a deliberately small ASCII vocabulary, so PostgreSQL's `lower()` and
/// this function produce the same stored key.
pub fn canonical_table_name(table_name: &str) -> String {
    table_name.to_ascii_lowercase()
}

/// Whether a display alias contains control, formatting, private-use, or
/// unassigned characters that should never be persisted as visible naming.
pub fn has_disallowed_alias_characters(alias: &str) -> bool {
    alias
        .chars()
        .any(|character| {
            character.general_category_group() == GeneralCategoryGroup::Other
                && !is_zwj(character)
                && !is_emoji_presentation_selector(character)
                && !is_text_presentation_selector(character)
                && !is_tag_character(character)
        })
}

/// The hidden key used to compare and resolve public column aliases.
///
/// Display spelling is never changed. Compatibility-equivalent spelling and
/// case compare alike, whitespace runs compare as one space, and emoji are
/// ignored. Letters, marks, numbers, punctuation and useful non-emoji symbols
/// remain significant.
pub fn canonical_alias(alias: &str) -> String {
    let compatible = alias.nfkc().collect::<String>();
    let folded = CaseMapper::new().fold_string(&compatible).into_owned();
    let mut canonical = String::new();
    let mut pending_space = false;

    for character in folded.chars() {
        match character.general_category_group() {
            GeneralCategoryGroup::Letter
            | GeneralCategoryGroup::Mark
            | GeneralCategoryGroup::Number
            | GeneralCategoryGroup::Punctuation => {
                if pending_space && !canonical.is_empty() {
                    canonical.push(' ');
                }
                pending_space = false;
                canonical.push(character);
            }
            GeneralCategoryGroup::Symbol if !character.is_emoji_char() => {
                if pending_space && !canonical.is_empty() {
                    canonical.push(' ');
                }
                pending_space = false;
                canonical.push(character);
            }
            GeneralCategoryGroup::Separator => {
                pending_space = !canonical.is_empty();
            }
            GeneralCategoryGroup::Symbol | GeneralCategoryGroup::Other => {}
        }
    }

    canonical.nfc().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_names_compare_without_ascii_case() {
        assert_eq!(canonical_table_name("Sales-2026_Q4"), "sales-2026_q4");
    }

    #[test]
    fn aliases_compare_by_compatibility_case_and_without_emoji() {
        assert_eq!(canonical_alias("Apple"), "apple");
        assert_eq!(canonical_alias("APPLE🙂"), "apple");
        assert_eq!(canonical_alias("Ａｐｐｌｅ"), "apple");
        assert_eq!(canonical_alias("Straße"), canonical_alias("STRASSE"));
        assert_eq!(canonical_alias("Apple👨‍👩‍👧"), "apple");
        assert!(!has_disallowed_alias_characters("Apple👨‍👩‍👧"));
    }

    #[test]
    fn punctuation_and_useful_symbols_remain_significant() {
        assert_eq!(canonical_alias("Apple."), "apple.");
        assert_eq!(canonical_alias("Apple!"), "apple!");
        assert_eq!(canonical_alias("Price €"), "price €");
    }

    #[test]
    fn whitespace_runs_compare_as_one_space() {
        assert_eq!(canonical_alias("First   Name"), "first name");
    }
}
