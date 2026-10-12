//! Response bodies read with a size cap, so a misbehaving server cannot make
//! the caller buffer an unbounded amount of memory.

/// Why a capped body could not be read.
#[derive(Debug)]
pub enum BodyError {
    /// The declared or received length exceeds the cap.
    TooLarge,
    /// The connection failed while the body was streaming.
    Transport(reqwest::Error),
}

/// Reads the whole body, rejecting it as soon as it is known to exceed
/// `max_bytes`: up front from `Content-Length`, otherwise chunk by chunk.
pub async fn read_capped(
    mut response: reqwest::Response,
    max_bytes: usize,
) -> Result<Vec<u8>, BodyError> {
    if response
        .content_length()
        .is_some_and(|length| length > max_bytes as u64)
    {
        return Err(BodyError::TooLarge);
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(BodyError::Transport)? {
        if bytes.len().saturating_add(chunk.len()) > max_bytes {
            return Err(BodyError::TooLarge);
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}
