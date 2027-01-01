// common/src/password.rs

/// The longest password bcrypt reads whole. It works on 72 bytes and needs one
/// of them for the terminator, so anything longer would be cut silently.
/// This counts bytes, not characters: `č` takes two and an emoji at least three.
pub const MAX_PASSWORD_BYTES: usize = 71;
