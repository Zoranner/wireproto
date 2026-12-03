//! Specification constraints for `/responses` requests.

use std::collections::BTreeMap;

use crate::error::{Error, Result};

use super::{Input, Request, TextConfig, ToolChoice, tool_choice_object_error};

/// Checks the specification constraints. `from_slice` performs none of these.
///
/// Covers a non-empty model and input when present, `temperature` in 0..=2,
/// `top_p` in 0..=1, `top_logprobs` in 0..=20, `max_output_tokens` at least 16,
/// `stream_options` only with `stream`, a `safety_identifier` of at most 128
/// characters, metadata limits, a complete `json_schema` text format, tagged tool
/// selection fields, and no `conversation` together with `previous_response_id`.
/// Absence of model and input is allowed by the API reference; other constraints
/// stay with the caller.
pub fn validate(request: &Request) -> Result<()> {
    if let Some(model) = &request.model {
        if model.trim().is_empty() {
            return Err(Error::Validation {
                field: "model",
                message: "must not be empty",
            });
        }
    }

    if let Some(input) = &request.input {
        let empty = match input {
            Input::Text(text) => text.trim().is_empty(),
            Input::Items(items) => items.is_empty(),
        };
        if empty {
            return Err(Error::Validation {
                field: "input",
                message: "must not be empty",
            });
        }
    }

    validate_range(
        request.temperature,
        0.0,
        2.0,
        "temperature",
        "must be between 0 and 2",
    )?;
    validate_range(request.top_p, 0.0, 1.0, "top_p", "must be between 0 and 1")?;

    if request.top_logprobs.is_some_and(|value| value > 20) {
        return Err(Error::Validation {
            field: "top_logprobs",
            message: "must be between 0 and 20",
        });
    }

    if request
        .max_output_tokens
        .is_some_and(|max_output_tokens| max_output_tokens < 16)
    {
        return Err(Error::Validation {
            field: "max_output_tokens",
            message: "must be at least 16",
        });
    }

    if request.stream_options.is_some() && request.stream != Some(true) {
        return Err(Error::Validation {
            field: "stream_options",
            message: "is only allowed when stream is true",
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

    if request.conversation.is_some() && request.previous_response_id.is_some() {
        return Err(Error::Validation {
            field: "conversation",
            message: "cannot be used with previous_response_id",
        });
    }

    if let Some(metadata) = &request.metadata {
        validate_metadata(metadata)?;
    }

    if let Some(text) = &request.text {
        validate_text(text)?;
    }

    if let Some(tool_choice) = &request.tool_choice {
        validate_tool_choice(tool_choice)?;
    }

    Ok(())
}

fn validate_range(
    value: Option<f64>,
    min: f64,
    max: f64,
    field: &'static str,
    message: &'static str,
) -> Result<()> {
    if let Some(value) = value {
        if !(min..=max).contains(&value) {
            return Err(Error::Validation { field, message });
        }
    }

    Ok(())
}

fn validate_metadata(metadata: &BTreeMap<String, String>) -> Result<()> {
    if metadata.len() > 16 {
        return Err(Error::Validation {
            field: "metadata",
            message: "must contain at most 16 entries",
        });
    }
    if metadata.keys().any(|key| key.chars().count() > 64) {
        return Err(Error::Validation {
            field: "metadata",
            message: "keys must be at most 64 characters",
        });
    }
    if metadata.values().any(|value| value.chars().count() > 512) {
        return Err(Error::Validation {
            field: "metadata",
            message: "values must be at most 512 characters",
        });
    }

    Ok(())
}

fn validate_text(text: &TextConfig) -> Result<()> {
    let Some(format) = &text.format else {
        return Ok(());
    };

    if format.kind.trim().is_empty() {
        return Err(Error::Validation {
            field: "text.format.type",
            message: "must not be empty",
        });
    }

    if format.kind == "json_schema" {
        let name = format.name.as_deref().unwrap_or_default();
        if name.trim().is_empty() {
            return Err(Error::Validation {
                field: "text.format.name",
                message: "is required for json_schema",
            });
        }
        if name.chars().count() > 64 {
            return Err(Error::Validation {
                field: "text.format.name",
                message: "must be at most 64 characters",
            });
        }
        if format
            .schema
            .as_ref()
            .is_none_or(|schema| !schema.is_object())
        {
            return Err(Error::Validation {
                field: "text.format.schema",
                message: "must be an object for json_schema",
            });
        }
    }

    Ok(())
}

fn validate_tool_choice(choice: &ToolChoice) -> Result<()> {
    match choice {
        ToolChoice::Mode(mode) if mode.trim().is_empty() => Err(Error::Validation {
            field: "tool_choice",
            message: "must not be empty",
        }),
        ToolChoice::Mode(_) => Ok(()),
        ToolChoice::Object(object) => {
            if let Some((field, message)) = tool_choice_object_error(object) {
                return Err(Error::Validation { field, message });
            }
            Ok(())
        }
    }
}
