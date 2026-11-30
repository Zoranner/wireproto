//! OpenAI Images codec.
//!
//! Scope: `POST /images/generations` with a JSON request, a JSON response, the
//! partial-image event stream, and an error body.
//!
//! Fields follow the `openai-python` types generated from the OpenAPI specification, read
//! on 2026-11-26: `types/image_generate_params.py`, `types/image.py`,
//! `types/images_response.py`, and `types/shared/error_object.py`, plus the
//! `developers.openai.com` API reference for `POST /images/generations`, read on
//! 2026-11-30. `style`, `response_format`, and `user` are legacy or deprecated in the
//! specification and stay as fields because upstreams still accept them.
//!
//! # Example
//!
//! ```
//! use wireproto::protocols::openai_images::{GenerationRequest, validate};
//!
//! let bytes = br#"{"model":"gpt-image-2","prompt":"a cat sleeping on a keyboard"}"#;
//! let request = GenerationRequest::from_slice(bytes)?;
//! validate(&request)?;
//! assert_eq!(request.prompt, "a cat sleeping on a keyboard");
//! # Ok::<(), wireproto::Error>(())
//! ```

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::error::{Error, Result};

mod stream;
mod validate;

pub use stream::{EVENT_COMPLETED, EVENT_PARTIAL_IMAGE, StreamEvent};
pub use validate::validate;

/// `POST /images/generations`
pub const GENERATIONS_PATH: &str = "/images/generations";

/// `size`: decided by the model.
pub const SIZE_AUTO: &str = "auto";
/// `size`: 1024x1024.
pub const SIZE_1024X1024: &str = "1024x1024";
/// `size`: 1536x1024.
pub const SIZE_1536X1024: &str = "1536x1024";
/// `size`: 1024x1536.
pub const SIZE_1024X1536: &str = "1024x1536";

/// `quality`: decided by the model.
pub const QUALITY_AUTO: &str = "auto";
/// `quality`: low.
pub const QUALITY_LOW: &str = "low";
/// `quality`: medium.
pub const QUALITY_MEDIUM: &str = "medium";
/// `quality`: high.
pub const QUALITY_HIGH: &str = "high";
/// `quality`: xhigh; only some GPT Image models support it.
pub const QUALITY_XHIGH: &str = "xhigh";
/// `quality`: max; only some GPT Image models support it.
pub const QUALITY_MAX: &str = "max";

/// `style`: vivid. Legacy; only retired DALL-E models use it.
pub const STYLE_VIVID: &str = "vivid";
/// `style`: natural. Legacy; only retired DALL-E models use it.
pub const STYLE_NATURAL: &str = "natural";

/// `response_format`: url. Legacy; GPT Image models ignore it.
pub const RESPONSE_FORMAT_URL: &str = "url";
/// `response_format`: b64_json. Legacy; GPT Image models always return base64.
pub const RESPONSE_FORMAT_B64_JSON: &str = "b64_json";

/// `background`: transparent.
pub const BACKGROUND_TRANSPARENT: &str = "transparent";
/// `background`: opaque.
pub const BACKGROUND_OPAQUE: &str = "opaque";
/// `background`: decided by the model.
pub const BACKGROUND_AUTO: &str = "auto";

/// `complexity`: low.
pub const COMPLEXITY_LOW: &str = "low";
/// `complexity`: medium.
pub const COMPLEXITY_MEDIUM: &str = "medium";
/// `complexity`: high.
pub const COMPLEXITY_HIGH: &str = "high";

/// `moderation`: relaxed filtering.
pub const MODERATION_LOW: &str = "low";
/// `moderation`: default filtering.
pub const MODERATION_AUTO: &str = "auto";

/// `output_format`: PNG.
pub const OUTPUT_FORMAT_PNG: &str = "png";
/// `output_format`: WebP.
pub const OUTPUT_FORMAT_WEBP: &str = "webp";
/// `output_format`: JPEG.
pub const OUTPUT_FORMAT_JPEG: &str = "jpeg";
/// `output_format`: GIF.
pub const OUTPUT_FORMAT_GIF: &str = "gif";
/// `output_format`: SVG.
pub const OUTPUT_FORMAT_SVG: &str = "svg";

/// `/images/generations` request body.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GenerationRequest {
    /// Text description of the desired image. The specification allows up to 32000
    /// characters; `validate()` enforces the limit.
    pub prompt: String,
    /// Model name. The specification requires it; the crate keeps no model catalog.
    pub model: String,
    /// Number of images.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub n: Option<u32>,
    /// Dimensions, see `SIZE_*`. Newer models also accept `widthxheight`, so the field stays a string.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<String>,
    /// Quality, see `QUALITY_*`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quality: Option<String>,
    /// Style, see `STYLE_*`. Legacy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<String>,
    /// Return form, see `RESPONSE_FORMAT_*`. Legacy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub response_format: Option<String>,
    /// End-user identifier. Deprecated; `safety_identifier` replaces it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,
    /// Return an event stream.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stream: Option<bool>,
    /// Number of partial images in the stream; the specification allows 0..=3.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub partial_images: Option<u32>,
    /// Background, see `BACKGROUND_*`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<String>,
    /// Compute spent planning the image, see `COMPLEXITY_*`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub complexity: Option<String>,
    /// Frame count for GIF output; the specification allows 2..=16.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame_count: Option<u32>,
    /// Frame duration for GIF output, in milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame_duration_ms: Option<u32>,
    /// Moderation strength, see `MODERATION_*`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moderation: Option<String>,
    /// Compression for WebP and JPEG; the specification allows 0..=100.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_compression: Option<u32>,
    /// Output format, see `OUTPUT_FORMAT_*`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_format: Option<String>,
    /// Safety identifier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub safety_identifier: Option<String>,
    /// Model selection for SVG output.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub svg: Option<SvgConfig>,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Model and reasoning settings for SVG output.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SvgConfig {
    /// Model that authors the SVG.
    pub model: String,
    /// Reasoning settings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning: Option<SvgReasoning>,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Reasoning effort for SVG authoring.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SvgReasoning {
    /// Effort, for example `none`, `minimal`, `low`, `medium`, `high`, `xhigh`, or `max`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// `/images/generations` response body.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GenerationResponse {
    /// Creation time as a Unix timestamp in seconds.
    pub created: u64,
    /// Generated images. The specification marks the field optional, so its absence does
    /// not reject the body.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<Vec<ImageData>>,
    /// Background used for this generation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<String>,
    /// Output format used for this generation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_format: Option<String>,
    /// Quality used for this generation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quality: Option<String>,
    /// Safety identifier used for this generation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub safety_identifier: Option<String>,
    /// Dimensions of this generation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<String>,
    /// Token usage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<ImageUsage>,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Token usage for image generation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImageUsage {
    /// Input token count.
    pub input_tokens: u32,
    /// Output token count.
    pub output_tokens: u32,
    /// Total token count.
    pub total_tokens: u32,
    /// Input token details.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_tokens_details: Option<ImageInputTokensDetails>,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Input token details for image generation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImageInputTokensDetails {
    /// Image tokens.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_tokens: Option<u32>,
    /// Text tokens.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_tokens: Option<u32>,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// One generated image. `url` and `b64_json` are alternatives that depend on the model and
/// `response_format`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImageData {
    /// Image URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Base64-encoded image data. The crate does not decode it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub b64_json: Option<String>,
    /// Prompt as rewritten by the model.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revised_prompt: Option<String>,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// OpenAI-style error response body.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ErrorBody {
    /// Error detail.
    pub error: ErrorDetail,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Error detail. All four fields are `Option`, because error bodies come from many
/// upstreams and gateways; a partial body still decodes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ErrorDetail {
    /// Human-readable error description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// Error category.
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// Related parameter name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub param: Option<String>,
    /// Machine-readable error code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

macro_rules! codec_methods {
    ($type:ty) => {
        impl $type {
            /// Decodes from bytes. Structure only; specification constraints go to `validate()`.
            pub fn from_slice(bytes: &[u8]) -> Result<Self> {
                serde_json::from_slice(bytes).map_err(Error::Json)
            }

            /// Encodes to bytes.
            pub fn to_vec(&self) -> Result<Vec<u8>> {
                serde_json::to_vec(self).map_err(Error::Json)
            }
        }
    };
}

codec_methods!(GenerationRequest);
codec_methods!(GenerationResponse);
codec_methods!(ImageData);
codec_methods!(ErrorBody);
codec_methods!(ErrorDetail);

#[cfg(test)]
mod tests;
