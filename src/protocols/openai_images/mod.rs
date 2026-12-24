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

/// Non-normative observation of Images JSON bodies.
///
/// Results retain source ranges and cannot enter protocol encoders.
///
/// ```rust
/// use wireproto::observe::{Captured, FieldState, Limits};
/// use wireproto::protocols::openai_images::observation;
///
/// let bytes = br#"{"data":[{"b64_json":"AA=="}],"quality":"high"}"#;
/// let captured = Captured::borrowed(bytes);
/// let observed = observation::response(&captured, Limits::default());
/// assert_eq!(
///     observed.field("created").unwrap().state(),
///     FieldState::MissingRequired
/// );
/// assert_eq!(observed.field("quality").unwrap().state(), FieldState::Decoded);
/// ```
pub mod observation {
    use crate::observe;

    /// Observes an image-generation request without making it encodable.
    pub fn request<'content>(
        captured: &crate::observe::Captured<'content>,
        limits: crate::observe::Limits,
    ) -> crate::observe::Observation<'content, super::GenerationRequest> {
        observe::observe::<super::GenerationRequest>(captured, limits)
    }

    /// Observes an image-generation response without making it encodable.
    ///
    /// A response without the required creation time can still expose independent
    /// image data and report the missing field.
    pub fn response<'content>(
        captured: &crate::observe::Captured<'content>,
        limits: crate::observe::Limits,
    ) -> crate::observe::Observation<'content, super::GenerationResponse> {
        observe::observe::<super::GenerationResponse>(captured, limits)
    }

    /// Observes the JSON body of one image-generation stream event.
    pub fn event<'content>(
        captured: &crate::observe::Captured<'content>,
        limits: crate::observe::Limits,
    ) -> crate::observe::Observation<'content, super::StreamEvent> {
        let mut observed = observe::observe::<super::StreamEvent>(captured, limits);
        if let Some(kind) = observed
            .field("kind")
            .and_then(|field| field.value::<String>().cloned())
        {
            if kind != super::EVENT_PARTIAL_IMAGE && kind != super::EVENT_COMPLETED {
                observed.report_unmodeled_field("kind", "recognized event kind");
            }
        }
        observed
    }

    /// Observes an error response body without making it encodable.
    pub fn error<'content>(
        captured: &crate::observe::Captured<'content>,
        limits: crate::observe::Limits,
    ) -> crate::observe::Observation<'content, super::ErrorBody> {
        observe::observe::<super::ErrorBody>(captured, limits)
    }

    /// Observes an error detail object without making it encodable.
    pub fn error_detail<'content>(
        captured: &crate::observe::Captured<'content>,
        limits: crate::observe::Limits,
    ) -> crate::observe::Observation<'content, super::ErrorDetail> {
        observe::observe::<super::ErrorDetail>(captured, limits)
    }
}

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

crate::model_macro::protocol_model_with_constraints! {
    /// `/images/generations` request body.
    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    pub struct GenerationRequest {
        required "prompt" [] {
            /// Text description of the desired image.
            pub prompt: String,
        }
        required "model" [] {
            /// Model name.
            pub model: String,
        }
        optional "n" [] {
            /// Number of images.
            pub n: Option<u32>,
        }
        optional "size" [] {
            /// Dimensions, see `SIZE_*`.
            pub size: Option<String>,
        }
        optional "quality" [] {
            /// Quality, see `QUALITY_*`.
            pub quality: Option<String>,
        }
        optional "style" [] {
            /// Style, see `STYLE_*`.
            pub style: Option<String>,
        }
        optional "response_format" [] {
            /// Return form, see `RESPONSE_FORMAT_*`.
            pub response_format: Option<String>,
        }
        optional "user" [] {
            /// End-user identifier.
            pub user: Option<String>,
        }
        optional "stream" [] {
            /// Return an event stream.
            pub stream: Option<bool>,
        }
        optional "partial_images" [] {
            /// Number of partial images in the stream.
            pub partial_images: Option<u32>,
        }
        optional "background" [] {
            /// Background, see `BACKGROUND_*`.
            pub background: Option<String>,
        }
        optional "complexity" [] {
            /// Compute spent planning the image.
            pub complexity: Option<String>,
        }
        optional "frame_count" [] {
            /// Frame count for GIF output.
            pub frame_count: Option<u32>,
        }
        optional "frame_duration_ms" [] {
            /// Frame duration for GIF output, in milliseconds.
            pub frame_duration_ms: Option<u32>,
        }
        optional "moderation" [] {
            /// Moderation strength.
            pub moderation: Option<String>,
        }
        optional "output_compression" [] {
            /// Compression for WebP and JPEG.
            pub output_compression: Option<u32>,
        }
        optional "output_format" [] {
            /// Output format, see `OUTPUT_FORMAT_*`.
            pub output_format: Option<String>,
        }
        optional "safety_identifier" [] {
            /// Safety identifier.
            pub safety_identifier: Option<String>,
        }
        optional "svg" [] {
            /// Model selection for SVG output.
            pub svg: Option<SvgConfig>,
        }
        extension "extra" [] {
            /// Fields without a model, preserved as-is.
            pub extra: Map<String, Value>,
        }
    }
    constraints {
        model => validate::constraint_model,
        prompt => validate::constraint_prompt,
        partial_images => validate::constraint_partial_images,
        frame_count => validate::constraint_frame_count,
        output_compression => validate::constraint_output_compression,
        n => validate::constraint_n,
        frame_duration_ms => validate::constraint_frame_duration,
        safety_identifier => validate::constraint_safety_identifier,
    }
    validate = validate;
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

crate::model_macro::protocol_model! {
    /// `/images/generations` response body.
    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    pub struct GenerationResponse {
        required "created" [] {
            /// Creation time as a Unix timestamp in seconds.
            pub created: u64,
        }
        optional "data" [] {
            /// Generated images.
            pub data: Option<Vec<ImageData>>,
        }
        optional "background" [] {
            /// Background used for this generation.
            pub background: Option<String>,
        }
        optional "output_format" [] {
            /// Output format used for this generation.
            pub output_format: Option<String>,
        }
        optional "quality" [] {
            /// Quality used for this generation.
            pub quality: Option<String>,
        }
        optional "safety_identifier" [] {
            /// Safety identifier used for this generation.
            pub safety_identifier: Option<String>,
        }
        optional "size" [] {
            /// Dimensions of this generation.
            pub size: Option<String>,
        }
        optional "usage" [] {
            /// Token usage.
            pub usage: Option<ImageUsage>,
        }
        extension "extra" [] {
            /// Fields without a model, preserved as-is.
            pub extra: Map<String, Value>,
        }
    }
    validate = !;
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

crate::model_macro::protocol_model! {
    /// OpenAI-style error response body.
    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    pub struct ErrorBody {
        required "error" [] {
            /// Error detail.
            pub error: ErrorDetail,
        }
        extension "extra" [] {
            /// Fields without a model, preserved as-is.
            pub extra: Map<String, Value>,
        }
    }
    validate = !;
}

crate::model_macro::protocol_model! {
    /// Error detail. All four fields are optional because error bodies come from many
    /// upstreams and gateways; a partial body still decodes.
    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    pub struct ErrorDetail {
        optional "message" [] {
            /// Human-readable error description.
            pub message: Option<String>,
        }
        optional "type" [] {
            /// Error category.
            pub kind: Option<String>,
        }
        optional "param" [] {
            /// Related parameter name.
            pub param: Option<String>,
        }
        optional "code" [] {
            /// Machine-readable error code.
            pub code: Option<String>,
        }
        extension "extra" [] {
            /// Fields without a model, preserved as-is.
            pub extra: Map<String, Value>,
        }
    }
    validate = !;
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
