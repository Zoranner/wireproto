//! Image generation event stream.
//!
//! With `stream` enabled the specification emits two events:
//! `image_generation.partial_image` and `image_generation.completed`. Fields follow the
//! `openai-python` types `image_gen_partial_image_event.py` and
//! `image_gen_completed_event.py`, read on 2026-11-26. Neither event carries `[DONE]`;
//! the stream simply ends.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::error::{Error, Result};
use crate::sse;

/// Event: a partial image is available.
pub const EVENT_PARTIAL_IMAGE: &str = "image_generation.partial_image";
/// Event: the final image is available.
pub const EVENT_COMPLETED: &str = "image_generation.completed";

/// One image generation event. Both events share this struct; fields appear by event type.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StreamEvent {
    /// Event name, see `EVENT_*`; new event types also decode.
    #[serde(rename = "type")]
    pub kind: String,
    /// Base64-encoded image data. The crate does not decode it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub b64_json: Option<String>,
    /// Background setting.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<String>,
    /// Event creation time as a Unix timestamp in seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_at: Option<u64>,
    /// Output format.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_format: Option<String>,
    /// Zero-based index of the partial image; only partial-image events carry it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub partial_image_index: Option<u32>,
    /// Quality setting.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quality: Option<String>,
    /// Dimensions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<String>,
    /// Token usage. A completed event may carry it; the shape varies by model and stays raw.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<Value>,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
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

    /// Whether this is the final-image event.
    pub fn is_completed(&self) -> bool {
        self.kind == EVENT_COMPLETED
    }
}
