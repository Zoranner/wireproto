use std::sync::Arc;

/// Bytes retained at the boundary owned by the caller.
///
/// A borrowed capture keeps the caller's slice. An owned capture shares immutable
/// storage without changing its bytes. Both expose the same byte sequence.
#[derive(Clone)]
pub enum Captured<'a> {
    /// Bytes borrowed from the caller.
    Borrowed(&'a [u8]),
    /// Bytes owned by the capture.
    Owned(Arc<[u8]>),
}

impl std::fmt::Debug for Captured<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Captured")
            .field("len", &self.as_bytes().len())
            .finish()
    }
}

impl<'a> Captured<'a> {
    /// Borrows a complete payload without copying it.
    pub fn borrowed(bytes: &'a [u8]) -> Self {
        Self::Borrowed(bytes)
    }

    /// Takes ownership of a complete payload.
    pub fn owned(bytes: impl Into<Arc<[u8]>>) -> Self {
        Self::Owned(bytes.into())
    }

    /// Returns the complete payload.
    pub fn as_bytes(&self) -> &[u8] {
        match self {
            Self::Borrowed(bytes) => bytes,
            Self::Owned(bytes) => bytes,
        }
    }

    /// Copies a borrowed payload now and shares an owned payload.
    pub fn into_owned(self) -> Captured<'static> {
        match self {
            Self::Borrowed(bytes) => Captured::Owned(Arc::from(bytes)),
            Self::Owned(bytes) => Captured::Owned(bytes),
        }
    }
}
