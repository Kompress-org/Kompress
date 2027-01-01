use sha2::{Digest, Sha256};

use super::values::ReviewToken;

/// Something a person reviewed, with the token that proves the reviewed state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reviewed<T> {
    pub subject: T,
    pub token: ReviewToken,
}

impl<T> Reviewed<T> {
    pub fn new(subject: T, token: ReviewToken) -> Self {
        Self { subject, token }
    }

    /// Whether the person reviewed what is there now. Build `current` in the
    /// transaction of the operation, under its locks.
    pub fn is_current(&self, current: &ReviewToken) -> bool {
        self.token == *current
    }
}

/// Builds the token of a review from everything the person saw.
///
/// Every value is written with its length, so two different reviews never give
/// the same bytes. Write the number of entries before each list, and a list
/// without an order of its own sorted.
///
/// The token is compared within one server. It is no fingerprint to store.
pub struct ReviewDigest(Sha256);

impl ReviewDigest {
    /// `purpose` keeps the tokens of different operations apart.
    pub fn new(purpose: &str) -> Self {
        let mut digest = Self(Sha256::new());
        digest.field(purpose);
        digest
    }

    pub fn field(&mut self, value: impl AsRef<[u8]>) -> &mut Self {
        let value = value.as_ref();
        self.0.update((value.len() as u64).to_be_bytes());
        self.0.update(value);
        self
    }

    pub fn number(&mut self, value: i64) -> &mut Self {
        self.field(value.to_be_bytes())
    }

    /// An absent value differs from an empty one.
    pub fn optional(&mut self, value: Option<impl AsRef<[u8]>>) -> &mut Self {
        match value {
            Some(value) => self.number(1).field(value),
            None => self.number(0),
        }
    }

    pub fn finish(self) -> ReviewToken {
        use std::fmt::Write;
        let mut text = String::with_capacity(64);
        for byte in self.0.finalize() {
            write!(text, "{byte:02x}").expect("writing to a string cannot fail");
        }
        text.try_into().expect("hexadecimal digits are a token")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn token(purpose: &str, fields: &[&str]) -> ReviewToken {
        let mut digest = ReviewDigest::new(purpose);
        for field in fields {
            digest.field(field);
        }
        digest.finish()
    }

    #[test]
    fn values_cannot_move_between_fields_or_operations() {
        assert_eq!(token("delete", &["ab", "c"]), token("delete", &["ab", "c"]));
        assert_ne!(token("delete", &["ab", "c"]), token("delete", &["a", "bc"]));
        assert_ne!(token("delete", &["ab"]), token("delete", &["ab", ""]));
        assert_ne!(token("delete", &["ab"]), token("post", &["ab"]));
    }

    #[test]
    fn a_missing_value_is_not_an_empty_one() {
        let of = |value: Option<&str>| {
            let mut digest = ReviewDigest::new("optional");
            digest.optional(value);
            digest.finish()
        };
        assert_ne!(of(None), of(Some("")));
    }

    #[test]
    fn a_review_counts_only_for_the_state_it_was_made_of() {
        let reviewed = Reviewed::new((), token("delete", &["script"]));
        assert!(reviewed.is_current(&token("delete", &["script"])));
        assert!(!reviewed.is_current(&token("delete", &["script", "another script"])));
    }
}
