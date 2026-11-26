//! Specification constraints for `/responses` requests.

use crate::error::{Error, Result};

use super::{Input, Request};

/// Checks the specification constraints. `from_slice` performs none of these.
///
/// Covers a non-empty model and input. Other ranges and combinations follow real needs.
pub fn validate(request: &Request) -> Result<()> {
    if request.model.trim().is_empty() {
        return Err(Error::Validation {
            field: "model",
            message: "must not be empty",
        });
    }

    let empty = match &request.input {
        Input::Text(text) => text.trim().is_empty(),
        Input::Items(items) => items.is_empty(),
    };
    if empty {
        return Err(Error::Validation {
            field: "input",
            message: "must not be empty",
        });
    }

    Ok(())
}
