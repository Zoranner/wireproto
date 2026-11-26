//! Codec-level errors.
//!
//! The type covers two layers: JSON encode and decode failures, and failed
//! specification constraints. Transport errors such as connection failures, timeouts,
//! and HTTP status codes belong to the caller's network layer.

use std::fmt;

/// Codec-level error.
#[derive(Debug)]
pub enum Error {
    /// JSON decoding or encoding failed, including missing fields, type mismatches, and non-UTF-8 bytes.
    Json(serde_json::Error),
    /// A specification constraint failed; returned by a protocol module's `validate()`.
    Validation {
        /// Field that failed the check.
        field: &'static str,
        /// Constraint that failed.
        message: &'static str,
    },
    /// Stream text is not valid UTF-8.
    Utf8(std::str::Utf8Error),
}

/// `Result` alias for this crate.
pub type Result<T> = core::result::Result<T, Error>;

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(error) => write!(formatter, "json codec error: {error}"),
            Self::Validation { field, message } => {
                write!(formatter, "validation failed for `{field}`: {message}")
            }
            Self::Utf8(error) => write!(formatter, "utf-8 decoding error: {error}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Json(error) => Some(error),
            Self::Validation { .. } | Self::Utf8(_) => None,
        }
    }
}

impl From<serde_json::Error> for Error {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}
