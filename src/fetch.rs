//! What every client of a foreign server needs.

use reqwest::Response;

/// The body, `None` when it is larger than `most` bytes. The length in the
/// head may lie, and a packed one is counted unpacked.
pub async fn body(mut answer: Response, most: usize) -> Result<Option<Vec<u8>>, reqwest::Error> {
    let mut body = Vec::new();
    while let Some(part) = answer.chunk().await? {
        if body.len() + part.len() > most {
            return Ok(None);
        }
        body.extend_from_slice(&part);
    }
    Ok(Some(body))
}
