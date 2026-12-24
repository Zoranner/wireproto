//! Specification constraints for `/images/generations` requests.

use crate::error::{Error, Result};

use super::{
    BACKGROUND_TRANSPARENT, GenerationRequest, OUTPUT_FORMAT_GIF, OUTPUT_FORMAT_JPEG,
    OUTPUT_FORMAT_PNG, OUTPUT_FORMAT_SVG, OUTPUT_FORMAT_WEBP,
};

/// Checks the specification constraints. `from_slice` performs none of these, so a
/// gateway can accept a message before judging it.
///
/// Covers a non-empty `model` and `prompt` of at most 32000 characters,
/// `n` in 1..=10, `partial_images` in 0..=3, `frame_count` in 2..=16,
/// `frame_duration_ms` at least 20, `output_compression` in 0..=100,
/// `safety_identifier` at most 128 characters, SVG output constraints, GIF output
/// constraints, and transparent background formats. Model-specific combinations
/// stay with the caller.
pub fn validate(request: &GenerationRequest) -> Result<()> {
    validate_model(&request.model)?;

    validate_prompt(&request.prompt)?;

    if request.partial_images.is_some_and(|value| value > 3) {
        return Err(Error::Validation {
            field: "partial_images",
            message: "must be between 0 and 3",
        });
    }

    validate_frame_count(request.frame_count)?;
    validate_output_compression(request.output_compression)?;

    validate_n(request.n)?;

    validate_frame_duration(request.frame_duration_ms)?;

    if let Some(safety_identifier) = &request.safety_identifier {
        validate_safety_identifier(safety_identifier)?;
    }

    if let Some(svg) = &request.svg {
        if request.output_format.as_deref() != Some(OUTPUT_FORMAT_SVG) {
            return Err(Error::Validation {
                field: "svg",
                message: "requires output_format=svg",
            });
        }
        if svg.model.trim().is_empty() {
            return Err(Error::Validation {
                field: "svg",
                message: "model must not be empty",
            });
        }
    }

    if request.output_format.as_deref() == Some(OUTPUT_FORMAT_SVG) {
        if request.n.is_some_and(|value| value != 1) {
            return Err(Error::Validation {
                field: "n",
                message: "requires n=1",
            });
        }
        if request.stream == Some(true) {
            return Err(Error::Validation {
                field: "svg",
                message: "does not support streaming",
            });
        }
        if request.partial_images.is_some_and(|value| value > 0) {
            return Err(Error::Validation {
                field: "svg",
                message: "does not support partial_images",
            });
        }
        if request.output_compression.is_some() {
            return Err(Error::Validation {
                field: "svg",
                message: "does not support output_compression",
            });
        }
    }

    if request.output_format.as_deref() == Some(OUTPUT_FORMAT_GIF) {
        if request.stream == Some(true) {
            return Err(Error::Validation {
                field: "stream",
                message: "GIF output does not support streaming",
            });
        }
        if request.partial_images.is_some_and(|value| value > 0) {
            return Err(Error::Validation {
                field: "partial_images",
                message: "GIF output does not support partial_images",
            });
        }
        if request.output_compression.is_some() {
            return Err(Error::Validation {
                field: "output_compression",
                message: "GIF output does not support output_compression",
            });
        }
    }

    if request.output_compression.is_some()
        && !matches!(
            request.output_format.as_deref(),
            Some(OUTPUT_FORMAT_WEBP | OUTPUT_FORMAT_JPEG)
        )
    {
        return Err(Error::Validation {
            field: "output_compression",
            message: "requires output_format=webp or jpeg",
        });
    }

    if request.frame_count.is_some() && request.output_format.as_deref() != Some(OUTPUT_FORMAT_GIF)
    {
        return Err(Error::Validation {
            field: "frame_count",
            message: "requires output_format=gif",
        });
    }

    if request.frame_duration_ms.is_some()
        && request.output_format.as_deref() != Some(OUTPUT_FORMAT_GIF)
    {
        return Err(Error::Validation {
            field: "frame_duration_ms",
            message: "requires output_format=gif",
        });
    }

    if request.background.as_deref() == Some(BACKGROUND_TRANSPARENT) {
        if let Some(output_format) = request.output_format.as_deref() {
            if output_format != OUTPUT_FORMAT_PNG && output_format != OUTPUT_FORMAT_WEBP {
                return Err(Error::Validation {
                    field: "background",
                    message: "transparent requires output_format=png or webp",
                });
            }
        }
    }

    Ok(())
}

pub(super) fn constraint_model(decoded: &crate::observe::model::Decoded) -> Result<()> {
    validate_model(constraint_value::<String>(decoded, "model")?)
}

pub(super) fn constraint_prompt(decoded: &crate::observe::model::Decoded) -> Result<()> {
    validate_prompt(constraint_value::<String>(decoded, "prompt")?)
}

pub(super) fn constraint_n(decoded: &crate::observe::model::Decoded) -> Result<()> {
    validate_n(*constraint_value::<Option<u32>>(decoded, "n")?)
}

pub(super) fn constraint_partial_images(decoded: &crate::observe::model::Decoded) -> Result<()> {
    if constraint_value::<Option<u32>>(decoded, "partial_images")?.is_some_and(|value| value > 3) {
        return Err(Error::Validation {
            field: "partial_images",
            message: "must be between 0 and 3",
        });
    }
    Ok(())
}

pub(super) fn constraint_frame_count(decoded: &crate::observe::model::Decoded) -> Result<()> {
    validate_frame_count(*constraint_value::<Option<u32>>(decoded, "frame_count")?)
}

pub(super) fn constraint_output_compression(
    decoded: &crate::observe::model::Decoded,
) -> Result<()> {
    validate_output_compression(*constraint_value::<Option<u32>>(
        decoded,
        "output_compression",
    )?)
}

pub(super) fn constraint_frame_duration(decoded: &crate::observe::model::Decoded) -> Result<()> {
    validate_frame_duration(*constraint_value::<Option<u32>>(
        decoded,
        "frame_duration_ms",
    )?)
}

pub(super) fn constraint_safety_identifier(decoded: &crate::observe::model::Decoded) -> Result<()> {
    constraint_value::<Option<String>>(decoded, "safety_identifier")?
        .as_deref()
        .map_or(Ok(()), validate_safety_identifier)
}

fn constraint_value<'a, T: 'static>(
    decoded: &'a crate::observe::model::Decoded,
    field: &'static str,
) -> Result<&'a T> {
    decoded.downcast_ref().ok_or(Error::Validation {
        field,
        message: "field constraint received an incompatible decoded type",
    })
}

fn validate_model(value: &str) -> Result<()> {
    if value.trim().is_empty() {
        return Err(Error::Validation {
            field: "model",
            message: "must not be empty",
        });
    }
    Ok(())
}

fn validate_prompt(value: &str) -> Result<()> {
    if value.trim().is_empty() {
        return Err(Error::Validation {
            field: "prompt",
            message: "must not be empty",
        });
    }
    if value.chars().count() > 32_000 {
        return Err(Error::Validation {
            field: "prompt",
            message: "must be at most 32000 characters",
        });
    }
    Ok(())
}

fn validate_n(value: Option<u32>) -> Result<()> {
    if value.is_some_and(|value| !(1..=10).contains(&value)) {
        return Err(Error::Validation {
            field: "n",
            message: "must be between 1 and 10",
        });
    }
    Ok(())
}

fn validate_frame_count(value: Option<u32>) -> Result<()> {
    if value.is_some_and(|value| !(2..=16).contains(&value)) {
        return Err(Error::Validation {
            field: "frame_count",
            message: "must be between 2 and 16",
        });
    }
    Ok(())
}

fn validate_output_compression(value: Option<u32>) -> Result<()> {
    if value.is_some_and(|value| value > 100) {
        return Err(Error::Validation {
            field: "output_compression",
            message: "must be between 0 and 100",
        });
    }
    Ok(())
}

fn validate_frame_duration(value: Option<u32>) -> Result<()> {
    if value.is_some_and(|value| value < 20) {
        return Err(Error::Validation {
            field: "frame_duration_ms",
            message: "must be at least 20",
        });
    }
    Ok(())
}

fn validate_safety_identifier(value: &str) -> Result<()> {
    if value.chars().count() > 128 {
        return Err(Error::Validation {
            field: "safety_identifier",
            message: "must be at most 128 characters",
        });
    }
    Ok(())
}
