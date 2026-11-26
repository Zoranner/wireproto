//! Specification constraints for `/chat/completions` requests.

use crate::error::{Error, Result};

use super::Request;

/// Checks the specification constraints. `from_slice` performs none of these, so a
/// gateway can accept a message before judging it.
///
/// Covers a non-empty `model` and `messages`. Ranges for temperature and penalties,
/// values of `n`, and tool and `tool_choice` combinations follow real needs.
pub fn validate(request: &Request) -> Result<()> {
    if request.model.trim().is_empty() {
        return Err(Error::Validation {
            field: "model",
            message: "must not be empty",
        });
    }

    if request.messages.is_empty() {
        return Err(Error::Validation {
            field: "messages",
            message: "must not be empty",
        });
    }

    Ok(())
}
