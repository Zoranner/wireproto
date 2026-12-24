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
    crate::observe::model::Model::validate_constraints(request)
}

pub(super) fn check_constraints(request: &Request) -> Result<()> {
    validate_model(&request.model)?;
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
    validate_temperature(request.temperature)?;
    validate_top_p(request.top_p)?;
    validate_top_logprobs(request.top_logprobs)?;
    validate_max_output_tokens(request.max_output_tokens)?;
    if request.stream_options.is_some() && request.stream != Some(true) {
        return Err(Error::Validation {
            field: "stream_options",
            message: "is only allowed when stream is true",
        });
    }
    if let Some(safety_identifier) = &request.safety_identifier {
        validate_safety_identifier(safety_identifier.as_str())?;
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

pub(super) fn constraint_model(decoded: &crate::observe::model::Decoded) -> Result<()> {
    validate_model(constraint_value(decoded, "model")?)
}

pub(super) fn constraint_temperature(decoded: &crate::observe::model::Decoded) -> Result<()> {
    validate_temperature(*constraint_value(decoded, "temperature")?)
}

pub(super) fn constraint_top_p(decoded: &crate::observe::model::Decoded) -> Result<()> {
    validate_top_p(*constraint_value(decoded, "top_p")?)
}

pub(super) fn constraint_top_logprobs(decoded: &crate::observe::model::Decoded) -> Result<()> {
    validate_top_logprobs(*constraint_value(decoded, "top_logprobs")?)
}

pub(super) fn constraint_max_output_tokens(decoded: &crate::observe::model::Decoded) -> Result<()> {
    validate_max_output_tokens(*constraint_value(decoded, "max_output_tokens")?)
}

pub(super) fn constraint_safety_identifier(decoded: &crate::observe::model::Decoded) -> Result<()> {
    constraint_value::<Option<String>>(decoded, "safety_identifier")?
        .as_deref()
        .map_or(Ok(()), validate_safety_identifier)
}

pub(super) fn constraint_metadata(decoded: &crate::observe::model::Decoded) -> Result<()> {
    constraint_value::<Option<BTreeMap<String, String>>>(decoded, "metadata")?
        .as_ref()
        .map_or(Ok(()), validate_metadata)
}

pub(super) fn constraint_text(decoded: &crate::observe::model::Decoded) -> Result<()> {
    constraint_value::<Option<TextConfig>>(decoded, "text")?
        .as_ref()
        .map_or(Ok(()), validate_text)
}

pub(super) fn constraint_tool_choice(decoded: &crate::observe::model::Decoded) -> Result<()> {
    constraint_value::<Option<ToolChoice>>(decoded, "tool_choice")?
        .as_ref()
        .map_or(Ok(()), validate_tool_choice)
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

fn validate_model(value: &Option<String>) -> Result<()> {
    if let Some(model) = value {
        if model.trim().is_empty() {
            return Err(Error::Validation {
                field: "model",
                message: "must not be empty",
            });
        }
    }
    Ok(())
}

fn validate_temperature(value: Option<f64>) -> Result<()> {
    validate_range(value, 0.0, 2.0, "temperature", "must be between 0 and 2")
}

fn validate_top_p(value: Option<f64>) -> Result<()> {
    validate_range(value, 0.0, 1.0, "top_p", "must be between 0 and 1")
}

fn validate_top_logprobs(value: Option<u32>) -> Result<()> {
    if value.is_some_and(|value| value > 20) {
        return Err(Error::Validation {
            field: "top_logprobs",
            message: "must be between 0 and 20",
        });
    }
    Ok(())
}

fn validate_max_output_tokens(value: Option<u32>) -> Result<()> {
    if value.is_some_and(|value| value < 16) {
        return Err(Error::Validation {
            field: "max_output_tokens",
            message: "must be at least 16",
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
