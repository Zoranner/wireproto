//! Specification constraints for `/images/generations` requests.

use crate::error::{Error, Result};

use super::GenerationRequest;

/// Checks the specification constraints. `from_slice` performs none of these, so a
/// gateway can accept a message before judging it.
///
/// One rule today: `prompt` must not be empty after trimming. Length limits, values of
/// `n`, and model and parameter combinations follow real needs.
pub fn validate(request: &GenerationRequest) -> Result<()> {
    if request.prompt.trim().is_empty() {
        return Err(Error::Validation {
            field: "prompt",
            message: "must not be empty",
        });
    }

    Ok(())
}
