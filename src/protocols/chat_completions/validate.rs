//! Specification constraints for `/chat/completions` requests.

use std::collections::BTreeMap;

use crate::error::{Error, Result};

use super::{
    FunctionDefinition, MODALITY_AUDIO, Message, RESPONSE_FORMAT_JSON_SCHEMA, Request, Stop,
};

/// Checks the specification constraints. `from_slice` performs none of these, so a
/// gateway can accept a message before judging it.
///
/// Covers a non-empty `model` and `messages`, `temperature` in 0..=2,
/// `presence_penalty` / `frequency_penalty` in -2..=2, `top_p` in 0..=1, `n` in
/// 1..=128, `top_logprobs` in 0..=20 with `logprobs` true, `logit_bias` values in
/// -100..=100, `stop` with 1..=4 sequences, `stream_options` only with `stream`,
/// `audio` with the audio modality, `json_schema` response formats with a schema,
/// `safety_identifier` at most 128 characters, metadata limits, and at most 128
/// `functions`. Tool combinations and model-specific policy stay with the caller.
pub fn validate(request: &Request) -> Result<()> {
    validate_model(&request.model)?;

    validate_messages(&request.messages)?;

    validate_temperature(request.temperature)?;
    validate_range(
        request.presence_penalty,
        -2.0,
        2.0,
        "presence_penalty",
        "must be between -2 and 2",
    )?;
    validate_range(
        request.frequency_penalty,
        -2.0,
        2.0,
        "frequency_penalty",
        "must be between -2 and 2",
    )?;

    if let Some(logit_bias) = &request.logit_bias {
        validate_logit_bias(logit_bias)?;
    }

    validate_range(request.top_p, 0.0, 1.0, "top_p", "must be between 0 and 1")?;

    validate_n(request.n)?;

    if let Some(top_logprobs) = request.top_logprobs {
        if top_logprobs > 20 {
            return Err(Error::Validation {
                field: "top_logprobs",
                message: "must be between 0 and 20",
            });
        }
        if request.logprobs != Some(true) {
            return Err(Error::Validation {
                field: "top_logprobs",
                message: "requires logprobs to be true",
            });
        }
    }

    if let Some(stop) = &request.stop {
        validate_stop(stop)?;
    }

    if request.stream_options.is_some() && request.stream != Some(true) {
        return Err(Error::Validation {
            field: "stream_options",
            message: "is only allowed when stream is true",
        });
    }

    let audio_requested = request.modalities.as_ref().is_some_and(|modalities| {
        modalities
            .iter()
            .any(|modality| modality.as_str() == MODALITY_AUDIO)
    });
    if audio_requested && request.audio.is_none() {
        return Err(Error::Validation {
            field: "audio",
            message: "is required when modalities includes audio",
        });
    }

    if let Some(response_format) = &request.response_format {
        if response_format.kind.as_str() == RESPONSE_FORMAT_JSON_SCHEMA
            && response_format.json_schema.is_none()
        {
            return Err(Error::Validation {
                field: "response_format",
                message: "json_schema is required when type is json_schema",
            });
        }
    }

    if let Some(safety_identifier) = &request.safety_identifier {
        validate_safety_identifier(safety_identifier)?;
    }

    if let Some(metadata) = &request.metadata {
        validate_metadata(metadata)?;
    }

    validate_functions(request.functions.as_deref())?;

    Ok(())
}

pub(super) fn constraint_model(decoded: &crate::observe::model::Decoded) -> Result<()> {
    validate_model(constraint_value::<String>(decoded, "model")?)
}

pub(super) fn constraint_temperature(decoded: &crate::observe::model::Decoded) -> Result<()> {
    validate_temperature(*constraint_value::<Option<f64>>(decoded, "temperature")?)
}

pub(super) fn constraint_n(decoded: &crate::observe::model::Decoded) -> Result<()> {
    validate_n(*constraint_value::<Option<u32>>(decoded, "n")?)
}

pub(super) fn constraint_top_p(decoded: &crate::observe::model::Decoded) -> Result<()> {
    validate_range(
        *constraint_value::<Option<f64>>(decoded, "top_p")?,
        0.0,
        1.0,
        "top_p",
        "must be between 0 and 1",
    )
}

pub(super) fn constraint_presence_penalty(decoded: &crate::observe::model::Decoded) -> Result<()> {
    validate_range(
        *constraint_value::<Option<f64>>(decoded, "presence_penalty")?,
        -2.0,
        2.0,
        "presence_penalty",
        "must be between -2 and 2",
    )
}

pub(super) fn constraint_frequency_penalty(decoded: &crate::observe::model::Decoded) -> Result<()> {
    validate_range(
        *constraint_value::<Option<f64>>(decoded, "frequency_penalty")?,
        -2.0,
        2.0,
        "frequency_penalty",
        "must be between -2 and 2",
    )
}

pub(super) fn constraint_messages(decoded: &crate::observe::model::Decoded) -> Result<()> {
    validate_messages(constraint_value::<Vec<Message>>(decoded, "messages")?)
}

pub(super) fn constraint_logit_bias(decoded: &crate::observe::model::Decoded) -> Result<()> {
    constraint_value::<Option<BTreeMap<String, i32>>>(decoded, "logit_bias")?
        .as_ref()
        .map_or(Ok(()), validate_logit_bias)
}

pub(super) fn constraint_stop(decoded: &crate::observe::model::Decoded) -> Result<()> {
    constraint_value::<Option<Stop>>(decoded, "stop")?
        .as_ref()
        .map_or(Ok(()), validate_stop)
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

pub(super) fn constraint_functions(decoded: &crate::observe::model::Decoded) -> Result<()> {
    validate_functions(
        constraint_value::<Option<Vec<FunctionDefinition>>>(decoded, "functions")?.as_deref(),
    )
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

fn validate_temperature(value: Option<f64>) -> Result<()> {
    validate_range(value, 0.0, 2.0, "temperature", "must be between 0 and 2")
}

fn validate_n(value: Option<u32>) -> Result<()> {
    if value.is_some_and(|n| !(1..=128).contains(&n)) {
        return Err(Error::Validation {
            field: "n",
            message: "must be between 1 and 128",
        });
    }
    Ok(())
}

fn validate_messages(value: &[Message]) -> Result<()> {
    if value.is_empty() {
        return Err(Error::Validation {
            field: "messages",
            message: "must not be empty",
        });
    }
    Ok(())
}

fn validate_logit_bias(value: &BTreeMap<String, i32>) -> Result<()> {
    if value.values().any(|value| !(-100..=100).contains(value)) {
        return Err(Error::Validation {
            field: "logit_bias",
            message: "values must be between -100 and 100",
        });
    }
    Ok(())
}

fn validate_stop(value: &Stop) -> Result<()> {
    if let Stop::Many(sequences) = value {
        if sequences.is_empty() || sequences.len() > 4 {
            return Err(Error::Validation {
                field: "stop",
                message: "must contain between 1 and 4 sequences",
            });
        }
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

fn validate_functions(value: Option<&[FunctionDefinition]>) -> Result<()> {
    if value.is_some_and(|functions| functions.len() > 128) {
        return Err(Error::Validation {
            field: "functions",
            message: "must contain at most 128 entries",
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
