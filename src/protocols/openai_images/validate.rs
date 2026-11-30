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
    if request.model.trim().is_empty() {
        return Err(Error::Validation {
            field: "model",
            message: "must not be empty",
        });
    }

    if request.prompt.trim().is_empty() {
        return Err(Error::Validation {
            field: "prompt",
            message: "must not be empty",
        });
    }

    if request.prompt.chars().count() > 32_000 {
        return Err(Error::Validation {
            field: "prompt",
            message: "must be at most 32000 characters",
        });
    }

    if request.partial_images.is_some_and(|value| value > 3) {
        return Err(Error::Validation {
            field: "partial_images",
            message: "must be between 0 and 3",
        });
    }

    if request
        .frame_count
        .is_some_and(|value| !(2..=16).contains(&value))
    {
        return Err(Error::Validation {
            field: "frame_count",
            message: "must be between 2 and 16",
        });
    }

    if request.output_compression.is_some_and(|value| value > 100) {
        return Err(Error::Validation {
            field: "output_compression",
            message: "must be between 0 and 100",
        });
    }

    if request.n.is_some_and(|value| !(1..=10).contains(&value)) {
        return Err(Error::Validation {
            field: "n",
            message: "must be between 1 and 10",
        });
    }

    if request.frame_duration_ms.is_some_and(|value| value < 20) {
        return Err(Error::Validation {
            field: "frame_duration_ms",
            message: "must be at least 20",
        });
    }

    if let Some(safety_identifier) = &request.safety_identifier {
        if safety_identifier.chars().count() > 128 {
            return Err(Error::Validation {
                field: "safety_identifier",
                message: "must be at most 128 characters",
            });
        }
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
