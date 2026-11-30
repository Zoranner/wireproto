//! Specification constraints for `/chat/completions` requests.

use std::collections::BTreeMap;

use crate::error::{Error, Result};

use super::{MODALITY_AUDIO, RESPONSE_FORMAT_JSON_SCHEMA, Request, Stop};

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

    validate_range(
        request.temperature,
        0.0,
        2.0,
        "temperature",
        "must be between 0 and 2",
    )?;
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
        if logit_bias
            .values()
            .any(|value| !(-100..=100).contains(value))
        {
            return Err(Error::Validation {
                field: "logit_bias",
                message: "values must be between -100 and 100",
            });
        }
    }

    validate_range(request.top_p, 0.0, 1.0, "top_p", "must be between 0 and 1")?;

    if request.n.is_some_and(|n| !(1..=128).contains(&n)) {
        return Err(Error::Validation {
            field: "n",
            message: "must be between 1 and 128",
        });
    }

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

    if let Some(Stop::Many(sequences)) = &request.stop {
        if sequences.is_empty() || sequences.len() > 4 {
            return Err(Error::Validation {
                field: "stop",
                message: "must contain between 1 and 4 sequences",
            });
        }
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
        if safety_identifier.chars().count() > 128 {
            return Err(Error::Validation {
                field: "safety_identifier",
                message: "must be at most 128 characters",
            });
        }
    }

    if let Some(metadata) = &request.metadata {
        validate_metadata(metadata)?;
    }

    if request
        .functions
        .as_ref()
        .is_some_and(|functions| functions.len() > 128)
    {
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
