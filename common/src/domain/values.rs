use std::fmt;
use std::str::FromStr;

/// The value that is missing or cannot be what it stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InvalidValue {
    TableId,
    RecordId,
    DocumentId,
    PostingTemplateId,
    TableRevision,
    ImportRevision,
    RecordRevision,
    DocumentRevision,
    ReviewToken,
    SettingsToken,
    AnswerToken,
    ProfileName,
    /// The preview belongs to other values than the ones to apply.
    OtherPreview,
    /// The reviewed record is another one than the row points to.
    OtherRecord,
    /// The reviewed record has another revision by now.
    OtherRevision,
}

impl fmt::Display for InvalidValue {
    /// One sentence for the person, whatever is missing. Clients find its
    /// translation by this exact English text, and `Debug` names the value.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(
            "Some required data is missing or invalid. Load it again and repeat the action.",
        )
    }
}

impl std::error::Error for InvalidValue {}

/// A positive counter or identity. Zero is what an unset field decodes to, so
/// it is never one of them.
macro_rules! positive {
    ($(#[$doc:meta])* $name:ident($int:ty)) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name($int);

        impl $name {
            pub const fn get(self) -> $int {
                self.0
            }
        }

        impl TryFrom<$int> for $name {
            type Error = InvalidValue;

            fn try_from(value: $int) -> Result<Self, InvalidValue> {
                if value > 0 { Ok(Self(value)) } else { Err(InvalidValue::$name) }
            }
        }

        impl From<$name> for $int {
            fn from(value: $name) -> Self {
                value.0
            }
        }

        impl FromStr for $name {
            type Err = InvalidValue;

            fn from_str(text: &str) -> Result<Self, InvalidValue> {
                let value = text.parse::<$int>().map_err(|_| InvalidValue::$name)?;
                Self::try_from(value)
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                fmt::Display::fmt(&self.0, formatter)
            }
        }
    };
}

/// The desktop's numbers are exact only up to 2^53, so 64-bit values cross to
/// it as decimal text and come back the same way.
macro_rules! decimal_text {
    ($($name:ident),+ $(,)?) => {$(
        impl serde::Serialize for $name {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.collect_str(self)
            }
        }

        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let text = <std::borrow::Cow<'de, str> as serde::Deserialize>::deserialize(deserializer)?;
                text.parse().map_err(serde::de::Error::custom)
            }
        }
    )+};
}

/// A value the server made up and the caller only hands back.
macro_rules! token {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
        #[serde(try_from = "String", into = "String")]
        pub struct $name(String);

        impl $name {
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl TryFrom<String> for $name {
            type Error = InvalidValue;

            fn try_from(text: String) -> Result<Self, InvalidValue> {
                if is_token(&text) { Ok(Self(text)) } else { Err(InvalidValue::$name) }
            }
        }

        impl FromStr for $name {
            type Err = InvalidValue;

            fn from_str(text: &str) -> Result<Self, InvalidValue> {
                text.to_owned().try_into()
            }
        }

        impl From<$name> for String {
            fn from(token: $name) -> Self {
                token.0
            }
        }
    };
}

fn is_token(text: &str) -> bool {
    !text.is_empty() && text.len() <= 1024 && text.bytes().all(|byte| byte.is_ascii_graphic())
}

positive! {
    /// A table, whatever it is called. A recreated table has another id.
    TableId(i64)
}
positive! {
    /// A record within its table.
    RecordId(i64)
}
positive! {
    /// A document within its profile.
    DocumentId(i64)
}
positive! {
    /// A posting template within its profile.
    PostingTemplateId(i64)
}
positive! {
    /// Advances when the definition of a table changes.
    TableRevision(i64)
}
positive! {
    /// Advances when prepared import data could stop fitting, which scripts and
    /// validation rules cause without a new table revision.
    ImportRevision(i64)
}
positive! {
    /// Advances when a business record changes. The column behind it is
    /// `row_revision`.
    RecordRevision(i64)
}
positive! {
    /// Position in the snapshots of one document, discarded drafts included.
    #[derive(serde::Serialize, serde::Deserialize)]
    #[serde(try_from = "i32", into = "i32")]
    DocumentRevision(i32)
}

decimal_text!(
    TableId, RecordId, DocumentId, PostingTemplateId, TableRevision, ImportRevision, RecordRevision,
);

token! {
    /// Proves which state a person reviewed before an operation.
    ReviewToken
}
token! {
    /// Proves which validator settings an administrator reviewed.
    SettingsToken
}
token! {
    /// Proves which answers to an invoice a person reviewed.
    AnswerToken
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unset_and_negative_numbers_are_never_an_identity_or_a_revision() {
        for value in [0, -1, i64::MIN] {
            assert_eq!(TableId::try_from(value), Err(InvalidValue::TableId));
            assert_eq!(ImportRevision::try_from(value), Err(InvalidValue::ImportRevision));
            assert_eq!(RecordRevision::try_from(value), Err(InvalidValue::RecordRevision));
        }
        assert_eq!(DocumentRevision::try_from(0), Err(InvalidValue::DocumentRevision));
        assert_eq!(TableId::try_from(7).unwrap().get(), 7);
    }

    #[test]
    fn identities_above_two_to_the_53_cross_json_exactly() {
        let id = RecordId::try_from(9_007_199_254_740_993).unwrap();
        let json = serde_json::to_value(id).unwrap();
        assert_eq!(json, "9007199254740993");
        assert_eq!(serde_json::from_value::<RecordId>(json).unwrap(), id);
        for wrong in [serde_json::json!(7), "".into(), "0".into(), "-1".into(), "7.5".into(), "9223372036854775808".into()] {
            assert!(serde_json::from_value::<RecordId>(wrong).is_err());
        }
    }

    #[test]
    fn a_document_revision_stays_a_json_number() {
        let revision = DocumentRevision::try_from(4).unwrap();
        assert_eq!(serde_json::to_value(revision).unwrap(), 4);
        assert!(serde_json::from_value::<DocumentRevision>(0.into()).is_err());
    }

    #[test]
    fn an_empty_or_altered_token_is_refused() {
        for text in ["", " ", "a b", "a\n", "é"] {
            assert_eq!(text.parse::<ReviewToken>(), Err(InvalidValue::ReviewToken));
        }
        assert_eq!("x".repeat(1025).parse::<SettingsToken>(), Err(InvalidValue::SettingsToken));
        assert!(serde_json::from_value::<AnswerToken>("".into()).is_err());
        assert_eq!("abc-1".parse::<AnswerToken>().unwrap().as_str(), "abc-1");
    }
}
