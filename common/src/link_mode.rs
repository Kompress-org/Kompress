// common/src/link_mode.rs
//! How links and the linked values read through them see the row they point at.

use crate::proto::kompress::table_definition::LinkMode;

impl LinkMode {
    /// Every mode, in the order editors offer them.
    pub const ALL: [LinkMode; 2] = [LinkMode::Lookup, LinkMode::Copied];

    /// The word editors show and accept.
    pub fn label(self) -> &'static str {
        match self {
            LinkMode::Lookup => "LOOKUP",
            LinkMode::Copied => "COPIED",
        }
    }

    /// Reads an editor word, ignoring surrounding spaces.
    pub fn from_label(text: &str) -> Option<LinkMode> {
        let text = text.trim();
        Self::ALL.into_iter().find(|mode| mode.label() == text)
    }

    /// Whether a linked value in `value` mode may be read through a link in
    /// `self` mode. A COPIED link pins everything read through it, so its
    /// linked values are COPIED too; a LOOKUP link carries either.
    ///
    /// Because of this, a linked value's own mode is always the mode it reads with.
    pub fn carries(self, value: LinkMode) -> bool {
        self == LinkMode::Lookup || value == LinkMode::Copied
    }
}

#[cfg(test)]
mod tests {
    use super::LinkMode;

    #[test]
    fn labels_round_trip() {
        for mode in LinkMode::ALL {
            assert_eq!(LinkMode::from_label(mode.label()), Some(mode));
        }
        assert_eq!(LinkMode::from_label(" COPIED "), Some(LinkMode::Copied));
        assert_eq!(LinkMode::from_label("copied"), None);
        assert_eq!(LinkMode::from_label("other"), None);
    }

    #[test]
    fn copied_links_carry_only_copied_values() {
        assert!(LinkMode::Lookup.carries(LinkMode::Lookup));
        assert!(LinkMode::Lookup.carries(LinkMode::Copied));
        assert!(LinkMode::Copied.carries(LinkMode::Copied));
        assert!(!LinkMode::Copied.carries(LinkMode::Lookup));
    }
}
