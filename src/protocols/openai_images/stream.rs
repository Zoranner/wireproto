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

crate::model_macro::protocol_model! {
    /// One image generation event. Both events share this struct; fields appear by event type.
    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    pub struct StreamEvent {
        required "type" [] {
            /// Event name, see `EVENT_*`; new event types also decode.
            pub kind: String,
        }
        optional "b64_json" [] {
            /// Base64-encoded image data.
            pub b64_json: Option<String>,
        }
        optional "background" [] {
            /// Background setting.
            pub background: Option<String>,
        }
        optional "created_at" [] {
            /// Event creation time as a Unix timestamp in seconds.
            pub created_at: Option<u64>,
        }
        optional "output_format" [] {
            /// Output format.
            pub output_format: Option<String>,
        }
        optional "partial_image_index" [] {
            /// Zero-based index of the partial image.
            pub partial_image_index: Option<u32>,
        }
        optional "quality" [] {
            /// Quality setting.
            pub quality: Option<String>,
        }
        optional "size" [] {
            /// Dimensions.
            pub size: Option<String>,
        }
        optional "usage" [] {
            /// Token usage.
            pub usage: Option<Value>,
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

    /// Whether this is the final-image event.
    pub fn is_completed(&self) -> bool {
        self.kind == EVENT_COMPLETED
    }
}
