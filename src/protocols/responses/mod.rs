//! OpenAI Responses codec.
//!
//! Endpoint `POST /responses`: JSON request, JSON response, SSE event stream, and error
//! body. Fields follow the `openai-python` types generated from the OpenAPI
//! specification, read on 2026-11-26: `responses/response.py`,
//! `response_create_params.py`, `response_output_item.py`, `response_output_message.py`,
//! `response_reasoning_item.py`, and `response_usage.py`, plus the
//! `developers.openai.com` API reference for `POST /responses`, read on 2026-11-30.
//!
//! `Reasoning`, `TextConfig`, `TextFormat`, `ResponseError`, and the function-call
//! output shape follow `response_create_params.py`, `response_text_config_param.py`,
//! `response_error.py`, `response_function_call_output_item.py`, and the input
//! content types, read on 2026-12-03.
//!
//! `ToolChoice` follows `tool_choice_options.py`, `tool_choice_allowed_param.py`,
//! `tool_choice_function_param.py`, `tool_choice_custom_param.py`,
//! `tool_choice_mcp_param.py`, `tool_choice_shell_param.py`,
//! `tool_choice_apply_patch_param.py`, and `tool_choice_types_param.py`, read on
//! 2026-12-03.
//!
//! The type surface is much wider than chat completions: the specification defines more
//! than forty events and more than twenty input and output items, including shell, MCP,
//! apply_patch, and image generation. This module models the stable core; other items
//! decode into tolerant structs and round-trip through `extra`.

use std::collections::BTreeMap;

use serde::de::{self, Deserializer};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::error::{Error, Result};

mod error;
mod stream;
mod validate;

pub use error::{ErrorBody, ErrorDetail};
pub use stream::{
    EVENT_COMPLETED, EVENT_CREATED, EVENT_ERROR, EVENT_FAILED, EVENT_INCOMPLETE,
    EVENT_OUTPUT_ITEM_ADDED, EVENT_OUTPUT_ITEM_DONE, EVENT_OUTPUT_TEXT_DELTA,
    EVENT_OUTPUT_TEXT_DONE, StreamEvent,
};
pub use validate::validate;

/// Non-normative observation of Responses payloads.
///
/// Results retain source ranges and have no protocol encoding entry. The functions
/// accept complete JSON bodies; stream events receive the bytes of their interpreted
/// `data` field.
///
/// ```rust
/// use wireproto::observe::{Captured, FieldState, Limits};
/// use wireproto::protocols::responses::observation;
///
/// let body = br#"{"id":"resp_1","metadata":["upstream"]}"#;
/// let captured = Captured::borrowed(body);
/// let observed = observation::response(&captured, Limits::default());
/// assert_eq!(observed.field("id").unwrap().state(), FieldState::Decoded);
/// assert_eq!(
///     observed.field("output").unwrap().state(),
///     FieldState::MissingRequired
/// );
/// ```
pub mod observation {
    use crate::observe;

    /// Observes a complete request without requiring it to become a [`super::Request`].
    pub fn request<'content>(
        captured: &crate::observe::Captured<'content>,
        limits: crate::observe::Limits,
    ) -> crate::observe::Observation<'content, super::Request> {
        observe::observe::<super::Request>(captured, limits)
    }

    /// Observes a complete request assembled from client-owned byte chunks.
    ///
    /// Chunks are copied into one observation buffer up to the byte limit. Callers
    /// forwarding unchanged bytes do not need this operation.
    pub fn request_chunks<I, B>(
        chunks: I,
        limits: crate::observe::Limits,
    ) -> crate::observe::Observation<'static, super::Request>
    where
        I: IntoIterator<Item = B>,
        B: AsRef<[u8]>,
    {
        observe::observe_chunks::<super::Request, _, _>(chunks, limits)
    }

    /// Observes a complete response without making it an encodable protocol value.
    ///
    /// Field values use each field type's Serde implementation. A missing field or a
    /// type mismatch does not prevent independent fields from being read.
    pub fn response<'content>(
        captured: &crate::observe::Captured<'content>,
        limits: crate::observe::Limits,
    ) -> crate::observe::Observation<'content, super::Response> {
        observe::observe::<super::Response>(captured, limits)
    }

    /// Observes the complete JSON body of one Responses stream event.
    ///
    /// SSE framing belongs to the stream layer. The supplied bytes contain the
    /// interpreted event data, without `data` fields or their line framing.
    pub fn event<'content>(
        captured: &crate::observe::Captured<'content>,
        limits: crate::observe::Limits,
    ) -> crate::observe::Observation<'content, super::StreamEvent> {
        let mut observed = observe::observe::<super::StreamEvent>(captured, limits);
        if let Some(kind) = observed
            .field("kind")
            .and_then(|field| field.value::<String>().cloned())
        {
            let known = matches!(
                kind.as_str(),
                super::EVENT_CREATED
                    | super::EVENT_OUTPUT_ITEM_ADDED
                    | super::EVENT_OUTPUT_ITEM_DONE
                    | super::EVENT_OUTPUT_TEXT_DELTA
                    | super::EVENT_OUTPUT_TEXT_DONE
                    | super::EVENT_COMPLETED
                    | super::EVENT_FAILED
                    | super::EVENT_INCOMPLETE
                    | super::EVENT_ERROR
            );
            if !known {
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

/// `POST /responses`
pub const RESPONSES_PATH: &str = "/responses";
/// `object` value of a response.
pub const OBJECT_RESPONSE: &str = "response";

/// Item type: message.
pub const ITEM_MESSAGE: &str = "message";
/// Item type: function call.
pub const ITEM_FUNCTION_CALL: &str = "function_call";
/// Item type: function call output.
pub const ITEM_FUNCTION_CALL_OUTPUT: &str = "function_call_output";
/// Item type: reasoning.
pub const ITEM_REASONING: &str = "reasoning";

/// Content type: output text.
pub const CONTENT_OUTPUT_TEXT: &str = "output_text";
/// Content type: input text.
pub const CONTENT_INPUT_TEXT: &str = "input_text";
/// Content type: input image.
pub const CONTENT_INPUT_IMAGE: &str = "input_image";
/// Content type: input file.
pub const CONTENT_INPUT_FILE: &str = "input_file";
/// Content type: refusal.
pub const CONTENT_REFUSAL: &str = "refusal";

crate::model_macro::protocol_model_with_constraints! {
    /// `/responses` request body.
    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    pub struct Request {
        optional "model" [] {
            /// Model ID. Optional in the API reference; the crate keeps no model catalog.
            pub model: Option<String>,
        }
        optional "input" [] {
            /// Input: a single text block or an array of items. Optional in the API reference.
            pub input: Option<Input>,
        }
        optional "instructions" [] {
            /// System-level instructions.
            pub instructions: Option<String>,
        }
        optional "max_output_tokens" [] {
            /// Output token limit.
            pub max_output_tokens: Option<u32>,
        }
        optional "temperature" [] {
            /// Sampling temperature.
            pub temperature: Option<f64>,
        }
        optional "top_p" [] {
            /// Nucleus sampling threshold.
            pub top_p: Option<f64>,
        }
        optional "top_logprobs" [] {
            /// Number of most likely tokens to return at each token position.
            pub top_logprobs: Option<u32>,
        }
        optional "stream" [] {
            /// Return an event stream.
            pub stream: Option<bool>,
        }
        optional "stream_options" [] {
            /// Options for streaming responses.
            pub stream_options: Option<StreamOptions>,
        }
        optional "store" [] {
            /// Allow storing this result.
            pub store: Option<bool>,
        }
        optional "previous_response_id" [] {
            /// Previous response to continue from.
            pub previous_response_id: Option<String>,
        }
        optional "tools" [] {
            /// Available tools.
            pub tools: Option<Vec<Tool>>,
        }
        optional "tool_choice" [] {
            /// Tool selection.
            pub tool_choice: Option<ToolChoice>,
        }
        optional "parallel_tool_calls" [] {
            /// Allow parallel tool calls.
            pub parallel_tool_calls: Option<bool>,
        }
        optional "reasoning" [] {
            /// Reasoning configuration.
            pub reasoning: Option<Reasoning>,
        }
        optional "text" [] {
            /// Output text configuration.
            pub text: Option<TextConfig>,
        }
        optional "truncation" [] {
            /// Truncation strategy.
            pub truncation: Option<String>,
        }
        optional "include" [] {
            /// Additional fields to return.
            pub include: Option<Vec<String>>,
        }
        optional "service_tier" [] {
            /// Service tier.
            pub service_tier: Option<String>,
        }
        optional "safety_identifier" [] {
            /// Stable identifier for safety monitoring.
            pub safety_identifier: Option<String>,
        }
        optional "conversation" [] {
            /// Conversation this response belongs to.
            pub conversation: Option<Conversation>,
        }
        optional "user" [] {
            /// End-user identifier.
            pub user: Option<String>,
        }
        optional "metadata" [] {
            /// Attached string metadata.
            pub metadata: Option<BTreeMap<String, String>>,
        }
        optional "background" [] {
            /// Run in the background.
            pub background: Option<bool>,
        }
        extension "extra" [] {
            /// Fields without a model, preserved as-is.
            pub extra: Map<String, Value>,
        }
    }
    constraints {
        model => validate::constraint_model,
        temperature => validate::constraint_temperature,
        top_p => validate::constraint_top_p,
        top_logprobs => validate::constraint_top_logprobs,
        max_output_tokens => validate::constraint_max_output_tokens,
        safety_identifier => validate::constraint_safety_identifier,
        metadata => validate::constraint_metadata,
        text => validate::constraint_text,
        tool_choice => validate::constraint_tool_choice,
    }
    validate = validate::check_constraints;
}

/// Options for streaming responses.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StreamOptions {
    /// Add padding to streaming deltas.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub include_obfuscation: Option<bool>,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Reasoning configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Reasoning {
    /// Which reasoning items are rendered back to the model on later turns.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context: Option<String>,
    /// Reasoning effort.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    /// Deprecated reasoning summary setting.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generate_summary: Option<String>,
    /// Reasoning execution mode.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    /// Reasoning summary setting.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Configuration for a text response.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TextConfig {
    /// Output format.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<TextFormat>,
    /// Response verbosity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verbosity: Option<String>,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Output format for a text response.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TextFormat {
    /// Format type, for example `text`, `json_object`, or `json_schema`.
    #[serde(rename = "type")]
    pub kind: String,
    /// Format name, used by `json_schema`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// JSON Schema, used by `json_schema`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schema: Option<Value>,
    /// Format description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Whether to enforce the schema strictly.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strict: Option<bool>,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Error returned when a response fails. Fields are optional so a partial error
/// object still decodes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResponseError {
    /// Error code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// Human-readable error description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// Related request parameter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub param: Option<String>,
    /// Original upstream error type.
    #[serde(default, rename = "type", skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Tool selection: a mode string or a tagged tool object. Deserialization checks
/// the required fields of known tool types; unknown types stay in `ToolChoiceObject`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum ToolChoice {
    /// `none`, `auto`, or `required`.
    Mode(String),
    /// A tagged tool object.
    Object(ToolChoiceObject),
}

/// Tagged tool selection. The fields of all variants form a union; absent fields are
/// `None`, and unknown fields round-trip. Use `ToolChoice` when decoding bytes so the
/// variant required fields are checked.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolChoiceObject {
    /// Tool type, for example `function`, `custom`, `mcp`, or `allowed_tools`.
    #[serde(rename = "type")]
    pub kind: String,
    /// Selection mode for `allowed_tools`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    /// Tool name for `function`, `custom`, or `mcp`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// MCP server label.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server_label: Option<String>,
    /// Allowed tool definitions for `allowed_tools`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tools: Option<Vec<Tool>>,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl<'de> Deserialize<'de> for ToolChoice {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum RawToolChoice {
            Mode(String),
            Object(ToolChoiceObject),
        }

        match RawToolChoice::deserialize(deserializer)? {
            RawToolChoice::Mode(mode) => {
                if mode.trim().is_empty() {
                    return Err(de::Error::custom("tool_choice must not be empty"));
                }
                Ok(Self::Mode(mode))
            }
            RawToolChoice::Object(object) => {
                if let Some((field, message)) = tool_choice_object_error(&object) {
                    return Err(de::Error::custom(format!("{field}: {message}")));
                }
                Ok(Self::Object(object))
            }
        }
    }
}

fn tool_choice_object_error(object: &ToolChoiceObject) -> Option<(&'static str, &'static str)> {
    if object.kind.trim().is_empty() {
        return Some(("tool_choice.type", "must not be empty"));
    }

    match object.kind.as_str() {
        "function" | "custom" => {
            if object
                .name
                .as_deref()
                .is_none_or(|name| name.trim().is_empty())
            {
                return Some(("tool_choice.name", "is required for this tool type"));
            }
        }
        "mcp" => {
            if object
                .server_label
                .as_deref()
                .is_none_or(|label| label.trim().is_empty())
            {
                return Some(("tool_choice.server_label", "is required for mcp"));
            }
        }
        "allowed_tools" => {
            if object
                .mode
                .as_deref()
                .is_none_or(|mode| mode.trim().is_empty())
            {
                return Some(("tool_choice.mode", "is required for allowed_tools"));
            }
            if object.tools.is_none() {
                return Some(("tool_choice.tools", "is required for allowed_tools"));
            }
        }
        _ => {}
    }

    None
}

/// Conversation reference: an id string or an object carrying the id.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Conversation {
    /// Conversation id.
    Id(String),
    /// Conversation object.
    Object(ConversationParam),
}

/// Conversation object.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConversationParam {
    /// Conversation id.
    pub id: String,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Request input.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Input {
    /// A single text block.
    Text(String),
    /// An array of items.
    Items(Vec<InputItem>),
}

/// One input item. The fields of all types form a union; absent fields are `None`, and
/// unmodelled items round-trip.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InputItem {
    /// Item type, see `ITEM_*`.
    #[serde(default, rename = "type", skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// Item id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// Role, used by message items.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    /// Message content.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<InputContent>,
    /// Function call id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub call_id: Option<String>,
    /// Function name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Function arguments as a string.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arguments: Option<String>,
    /// Function call output.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<FunctionCallOutput>,
    /// Reasoning summary.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<Vec<SummaryText>>,
    /// Encrypted reasoning content.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub encrypted_content: Option<String>,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Instructions echoed in a response: a text block or an array of input items.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Instructions {
    /// A single text block.
    Text(String),
    /// An array of input items.
    Items(Vec<InputItem>),
}

/// Input content.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum InputContent {
    /// Plain text.
    Text(String),
    /// Array of content parts.
    Parts(Vec<InputPart>),
}

/// One input part. A tolerant struct rather than a `type`-tagged enum.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InputPart {
    /// Part type, see `CONTENT_INPUT_*`.
    #[serde(rename = "type")]
    pub kind: String,
    /// Text content.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Image address. Specification versions have used both a string and an object; the value stays raw.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_url: Option<Value>,
    /// Image detail level.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// Uploaded file id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_id: Option<String>,
    /// Inline file data.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_data: Option<String>,
    /// File URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_url: Option<String>,
    /// File name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filename: Option<String>,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Output of a function call: plain text or input content parts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum FunctionCallOutput {
    /// Plain text output.
    Text(String),
    /// Input content parts.
    Items(Vec<InputPart>),
}

/// One tool definition. The specification defines more than ten tool types: function,
/// custom, web_search, MCP, shell, and others. Only the common function fields are
/// modelled here; other fields and tool types go to `extra`, so any tool object decodes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tool {
    /// Tool type, commonly `function`.
    #[serde(rename = "type")]
    pub kind: String,
    /// Function name, used by function tools.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Function description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Parameters as a JSON Schema.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parameters: Option<Value>,
    /// Validate strictly against the schema.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strict: Option<bool>,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

crate::model_macro::protocol_model! {
    /// `/responses` response body.
    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    pub struct Response {
        required "id" [] {
            /// Response id.
            pub id: String,
        }
        required "object" [] {
            /// Object type, usually `response`.
            pub object: String,
        }
        required "created_at" [] {
            /// Creation time as a Unix timestamp in seconds.
            pub created_at: u64,
        }
        optional "status" [] {
            /// Status, for example `completed`, `in_progress`, `incomplete`, or `failed`.
            pub status: Option<String>,
        }
        required "model" [] {
            /// Model that produced the response.
            pub model: String,
        }
        required "output" [] {
            /// Output items.
            pub output: Vec<OutputItem>,
        }
        optional "error" [] {
            /// Error detail.
            pub error: Option<ResponseError>,
        }
        optional "incomplete_details" [] {
            /// Reason the response is incomplete.
            pub incomplete_details: Option<IncompleteDetails>,
        }
        optional "instructions" [] {
            /// System-level instructions echoed from the request.
            pub instructions: Option<Instructions>,
        }
        optional "max_output_tokens" [] {
            /// Output token limit echoed from the request.
            pub max_output_tokens: Option<u32>,
        }
        required "parallel_tool_calls" [] {
            /// Allow parallel tool calls.
            pub parallel_tool_calls: bool,
        }
        optional "previous_response_id" [] {
            /// Previous response this one continues from.
            pub previous_response_id: Option<String>,
        }
        optional "reasoning" [] {
            /// Reasoning configuration echoed from the request.
            pub reasoning: Option<Reasoning>,
        }
        optional "store" [] {
            /// Whether storing was allowed.
            pub store: Option<bool>,
        }
        optional "temperature" [] {
            /// Sampling temperature echoed from the request.
            pub temperature: Option<f64>,
        }
        optional "text" [] {
            /// Output text configuration echoed from the request.
            pub text: Option<TextConfig>,
        }
        required "tool_choice" [] {
            /// Tool selection echoed from the request.
            pub tool_choice: ToolChoice,
        }
        required "tools" [] {
            /// Tool list echoed from the request.
            pub tools: Vec<Tool>,
        }
        optional "top_p" [] {
            /// Nucleus sampling threshold echoed from the request.
            pub top_p: Option<f64>,
        }
        optional "truncation" [] {
            /// Truncation strategy echoed from the request.
            pub truncation: Option<String>,
        }
        optional "usage" [] {
            /// Token usage.
            pub usage: Option<Usage>,
        }
        optional "user" [] {
            /// End-user identifier echoed from the request.
            pub user: Option<String>,
        }
        optional "metadata" [] {
            /// Attached string metadata echoed from the request.
            pub metadata: Option<BTreeMap<String, String>>,
        }
        optional "service_tier" [] {
            /// Service tier.
            pub service_tier: Option<String>,
        }
        extension "extra" [] {
            /// Fields without a model, preserved as-is.
            pub extra: Map<String, Value>,
        }
    }
    validate = !;
}

/// Reason the response is incomplete.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IncompleteDetails {
    /// `max_output_tokens`, `max_messages`, `content_filter`, or `steered`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// One output item. Messages, function calls, and reasoning items share this tolerant
/// struct; other items stay in the unmodelled fields.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OutputItem {
    /// Item type, see `ITEM_*`.
    #[serde(rename = "type")]
    pub kind: String,
    /// Item id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// Status.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    /// Role, used by message items.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    /// Message content.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<Vec<OutputPart>>,
    /// Function call id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub call_id: Option<String>,
    /// Function name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Function arguments as a string.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arguments: Option<String>,
    /// Reasoning summary.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<Vec<SummaryText>>,
    /// Encrypted reasoning content.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub encrypted_content: Option<String>,
    /// Message phase, for example `commentary` or `final_answer`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase: Option<String>,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// One output part.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OutputPart {
    /// Part type, see `CONTENT_OUTPUT_TEXT` and `CONTENT_REFUSAL`.
    #[serde(rename = "type")]
    pub kind: String,
    /// Text content.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Refusal note.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refusal: Option<String>,
    /// Citations and other extra information, preserved as-is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub annotations: Option<Vec<Value>>,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// One segment of a reasoning summary.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SummaryText {
    /// Text.
    pub text: String,
    /// Type, usually `summary_text`.
    #[serde(rename = "type")]
    pub kind: String,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Token usage.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Usage {
    /// Input token count.
    pub input_tokens: u32,
    /// Output token count.
    pub output_tokens: u32,
    /// Total token count.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total_tokens: Option<u32>,
    /// Input token details.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_tokens_details: Option<InputTokensDetails>,
    /// Output token details.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_tokens_details: Option<OutputTokensDetails>,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Input token details.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InputTokensDetails {
    /// Tokens read from cache.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cached_tokens: Option<u32>,
    /// Tokens written to cache.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_write_tokens: Option<u32>,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Output token details.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OutputTokensDetails {
    /// Reasoning tokens.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning_tokens: Option<u32>,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Request {
    /// Decodes from bytes. Structure only; specification constraints go to `validate()`.
    pub fn from_slice(bytes: &[u8]) -> Result<Self> {
        serde_json::from_slice(bytes).map_err(Error::Json)
    }

    /// Encodes to bytes.
    pub fn to_vec(&self) -> Result<Vec<u8>> {
        serde_json::to_vec(self).map_err(Error::Json)
    }
}

impl Response {
    /// Decodes from bytes.
    pub fn from_slice(bytes: &[u8]) -> Result<Self> {
        serde_json::from_slice(bytes).map_err(Error::Json)
    }

    /// Encodes to bytes.
    pub fn to_vec(&self) -> Result<Vec<u8>> {
        serde_json::to_vec(self).map_err(Error::Json)
    }
}

#[cfg(test)]
mod tests;
