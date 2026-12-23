//! Responses SSE event stream.
//!
//! The specification defines a wide event surface. One tolerant struct carries every
//! event: `type` keeps the event name, common fields are modelled, and the rest goes to
//! `extra`. The stream ends with `response.completed`, `response.failed`, or
//! `response.incomplete`; there is no `[DONE]` marker.
//!
//! The error event fields follow `response_error_event.py`, read on 2026-12-03.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::error::{Error, Result};
use crate::sse;

/// Event: response created.
pub const EVENT_CREATED: &str = "response.created";
/// Event: output item added.
pub const EVENT_OUTPUT_ITEM_ADDED: &str = "response.output_item.added";
/// Event: output item done.
pub const EVENT_OUTPUT_ITEM_DONE: &str = "response.output_item.done";
/// Event: text delta.
pub const EVENT_OUTPUT_TEXT_DELTA: &str = "response.output_text.delta";
/// Event: text done.
pub const EVENT_OUTPUT_TEXT_DONE: &str = "response.output_text.done";
/// Event: response completed.
pub const EVENT_COMPLETED: &str = "response.completed";
/// Event: response failed.
pub const EVENT_FAILED: &str = "response.failed";
/// Event: response incomplete.
pub const EVENT_INCOMPLETE: &str = "response.incomplete";
/// Event: stream error.
pub const EVENT_ERROR: &str = "error";

crate::model_macro::protocol_model! {
    /// One stream event.
    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    pub struct StreamEvent {
        required "type" [] {
            /// Event name, see `EVENT_*`; unknown events also decode.
            pub kind: String,
        }
        optional "sequence_number" [] {
            /// Event sequence number.
            pub sequence_number: Option<u64>,
        }
        optional "response" [] {
            /// Complete response snapshot, carried by `response.*` events.
            pub response: Option<super::Response>,
        }
        optional "item" [] {
            /// Related item, carried by `response.output_item.*` events.
            pub item: Option<super::OutputItem>,
        }
        optional "item_id" [] {
            /// Item id.
            pub item_id: Option<String>,
        }
        optional "output_index" [] {
            /// Index of the output item in the array.
            pub output_index: Option<u32>,
        }
        optional "content_index" [] {
            /// Index of the content part in the array.
            pub content_index: Option<u32>,
        }
        optional "delta" [] {
            /// Text delta.
            pub delta: Option<String>,
        }
        optional "text" [] {
            /// Complete text.
            pub text: Option<String>,
        }
        optional "code" [] {
            /// Error code, carried by the `error` event.
            pub code: Option<String>,
        }
        optional "message" [] {
            /// Error message, carried by the `error` event.
            pub message: Option<String>,
        }
        optional "param" [] {
            /// Error parameter, carried by the `error` event.
            pub param: Option<String>,
        }
        extension "extra" [] {
            /// Fields without a model, preserved as-is.
            pub extra: Map<String, Value>,
        }
    }
    validate = !;
}

impl StreamEvent {
    /// Parses the `data` field.
    pub fn from_data(data: &str) -> Result<Self> {
        serde_json::from_str(data).map_err(Error::Json)
    }

    /// Parses an SSE event.
    pub fn from_event(event: &sse::Event) -> Result<Self> {
        Self::from_data(&event.data)
    }

    /// Whether this is a terminal event.
    pub fn is_terminal(&self) -> bool {
        matches!(
            self.kind.as_str(),
            EVENT_COMPLETED | EVENT_FAILED | EVENT_INCOMPLETE
        )
    }
}

impl StreamEvent {
    /// Decodes from bytes.
    pub fn from_slice(bytes: &[u8]) -> Result<Self> {
        serde_json::from_slice(bytes).map_err(Error::Json)
    }

    /// Encodes to bytes.
    pub fn to_vec(&self) -> Result<Vec<u8>> {
        serde_json::to_vec(self).map_err(Error::Json)
    }
}
