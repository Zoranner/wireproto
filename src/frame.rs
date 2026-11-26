//! Frame abstraction.
//!
//! SSE produces text frames; WebSocket needs text and binary frames. Both share this
//! type. The module parses no protocol semantics and does no buffering or fragmentation.

/// One frame on the wire.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Frame {
    /// Text frame.
    Text(String),
    /// Binary frame.
    Binary(Vec<u8>),
}

impl Frame {
    /// Text content. Returns `None` for binary frames.
    pub fn as_text(&self) -> Option<&str> {
        match self {
            Self::Text(text) => Some(text),
            Self::Binary(_) => None,
        }
    }
}
