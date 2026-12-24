//! OpenAI Chat Completions codec.
//!
//! Endpoint `POST /chat/completions`: JSON request, JSON response, SSE event stream, and
//! error body. Fields follow the `openai-python` types generated from the OpenAPI
//! specification, read on 2026-11-26: `chat/completion_create_params.py`,
//! `chat/chat_completion.py`, `chat/chat_completion_message.py`,
//! `chat/chat_completion_chunk.py`, `completion_usage.py`, and the related content-part
//! and tool subtypes.
//!
//! `function_call` and `functions` are deprecated and pass through as `Value`. Parameters
//! the crate does not model keep their raw form in `extra`. `tools` covers function and
//! custom tools; `tool_choice` covers modes, named function and custom tools, and
//! `allowed_tools`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::error::{Error, Result};

mod error;
mod stream;
mod validate;

pub use error::{ErrorBody, ErrorDetail};
pub use stream::{
    Assembled, AssembledChoice, AssembledToolCall, Chunk, DONE_SENTINEL, Delta, DeltaAudio,
    DeltaFunction, DeltaFunctionCall, DeltaToolCall, StreamAccumulator, StreamChoice, StreamEvent,
};
pub use validate::validate;

/// Non-normative observation of Chat Completions JSON bodies.
///
/// Results retain source ranges and cannot enter protocol encoders.
///
/// ```rust
/// use wireproto::observe::{Captured, FieldState, Limits};
/// use wireproto::protocols::chat_completions::observation;
///
/// let bytes = br#"{"id":"chatcmpl","object":"chat.completion","created":1,"model":"gpt","choices":[]}"#;
/// let captured = Captured::borrowed(bytes);
/// let observed = observation::response(&captured, Limits::default());
/// assert_eq!(observed.field("model").unwrap().state(), FieldState::Decoded);
/// ```
pub mod observation {
    use crate::observe;

    /// Observes a request without making it encodable.
    pub fn request<'content>(
        captured: &crate::observe::Captured<'content>,
        limits: crate::observe::Limits,
    ) -> crate::observe::Observation<'content, super::Request> {
        observe::observe::<super::Request>(captured, limits)
    }

    /// Observes a non-streaming response without making it encodable.
    pub fn response<'content>(
        captured: &crate::observe::Captured<'content>,
        limits: crate::observe::Limits,
    ) -> crate::observe::Observation<'content, super::Response> {
        observe::observe::<super::Response>(captured, limits)
    }

    /// Observes the JSON body of one streamed chunk.
    pub fn chunk<'content>(
        captured: &crate::observe::Captured<'content>,
        limits: crate::observe::Limits,
    ) -> crate::observe::Observation<'content, super::Chunk> {
        observe::observe::<super::Chunk>(captured, limits)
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

/// `POST /chat/completions`
pub const COMPLETIONS_PATH: &str = "/chat/completions";
/// `object` value of a non-streaming response.
pub const OBJECT_COMPLETION: &str = "chat.completion";
/// `object` value of a streaming chunk.
pub const OBJECT_CHUNK: &str = "chat.completion.chunk";

/// `role`: developer.
pub const ROLE_DEVELOPER: &str = "developer";
/// `role`: system.
pub const ROLE_SYSTEM: &str = "system";
/// `role`: user.
pub const ROLE_USER: &str = "user";
/// `role`: assistant.
pub const ROLE_ASSISTANT: &str = "assistant";
/// `role`: tool.
pub const ROLE_TOOL: &str = "tool";
/// `role`: function; deprecated.
pub const ROLE_FUNCTION: &str = "function";

/// `finish_reason`: natural stop.
pub const FINISH_STOP: &str = "stop";
/// `finish_reason`: length limit reached.
pub const FINISH_LENGTH: &str = "length";
/// `finish_reason`: the model called a tool.
pub const FINISH_TOOL_CALLS: &str = "tool_calls";
/// `finish_reason`: content filtered.
pub const FINISH_CONTENT_FILTER: &str = "content_filter";
/// `finish_reason`: the model called a function; deprecated.
pub const FINISH_FUNCTION_CALL: &str = "function_call";

/// Content-part `type`: text.
pub const CONTENT_PART_TEXT: &str = "text";
/// Content-part `type`: image.
pub const CONTENT_PART_IMAGE_URL: &str = "image_url";
/// Content-part `type`: audio input.
pub const CONTENT_PART_INPUT_AUDIO: &str = "input_audio";
/// Content-part `type`: file.
pub const CONTENT_PART_FILE: &str = "file";

/// `modalities`: text output.
pub const MODALITY_TEXT: &str = "text";
/// `modalities`: audio output.
pub const MODALITY_AUDIO: &str = "audio";

/// Tool `type`: function.
pub const TOOL_TYPE_FUNCTION: &str = "function";
/// Tool `type`: custom.
pub const TOOL_TYPE_CUSTOM: &str = "custom";

/// `tool_choice`: no tool.
pub const TOOL_CHOICE_NONE: &str = "none";
/// `tool_choice`: the model decides.
pub const TOOL_CHOICE_AUTO: &str = "auto";
/// `tool_choice`: at least one tool call.
pub const TOOL_CHOICE_REQUIRED: &str = "required";
/// `tool_choice.type`: constrain the tools available to a pre-defined set.
pub const TOOL_CHOICE_ALLOWED_TOOLS: &str = "allowed_tools";

/// Custom tool format: unconstrained text.
pub const CUSTOM_TOOL_FORMAT_TEXT: &str = "text";
/// Custom tool format: grammar.
pub const CUSTOM_TOOL_FORMAT_GRAMMAR: &str = "grammar";
/// Grammar syntax: Lark.
pub const GRAMMAR_SYNTAX_LARK: &str = "lark";
/// Grammar syntax: regular expression.
pub const GRAMMAR_SYNTAX_REGEX: &str = "regex";

/// `response_format.type`: plain text.
pub const RESPONSE_FORMAT_TEXT: &str = "text";
/// `response_format.type`: JSON object.
pub const RESPONSE_FORMAT_JSON_OBJECT: &str = "json_object";
/// `response_format.type`: structured output.
pub const RESPONSE_FORMAT_JSON_SCHEMA: &str = "json_schema";

crate::model_macro::protocol_model_with_constraints! {
    /// `/chat/completions` request body.
    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    pub struct Request {
        required "model" [] { pub model: String, }
        required "messages" [] { pub messages: Vec<Message>, }
        optional "stream" [] { pub stream: Option<bool>, }
        optional "stream_options" [] { pub stream_options: Option<StreamOptions>, }
        optional "temperature" [] { pub temperature: Option<f64>, }
        optional "top_p" [] { pub top_p: Option<f64>, }
        optional "n" [] { pub n: Option<u32>, }
        optional "stop" [] { pub stop: Option<Stop>, }
        optional "max_tokens" [] { pub max_tokens: Option<u32>, }
        optional "max_completion_tokens" [] { pub max_completion_tokens: Option<u32>, }
        optional "presence_penalty" [] { pub presence_penalty: Option<f64>, }
        optional "frequency_penalty" [] { pub frequency_penalty: Option<f64>, }
        optional "logit_bias" [] { pub logit_bias: Option<BTreeMap<String, i32>>, }
        optional "logprobs" [] { pub logprobs: Option<bool>, }
        optional "top_logprobs" [] { pub top_logprobs: Option<u32>, }
        optional "seed" [] { pub seed: Option<i64>, }
        optional "response_format" [] { pub response_format: Option<ResponseFormat>, }
        optional "tools" [] { pub tools: Option<Vec<Tool>>, }
        optional "tool_choice" [] { pub tool_choice: Option<ToolChoice>, }
        optional "parallel_tool_calls" [] { pub parallel_tool_calls: Option<bool>, }
        optional "service_tier" [] { pub service_tier: Option<String>, }
        optional "store" [] { pub store: Option<bool>, }
        optional "metadata" [] { pub metadata: Option<BTreeMap<String, String>>, }
        optional "modalities" [] { pub modalities: Option<Vec<String>>, }
        optional "reasoning_effort" [] { pub reasoning_effort: Option<String>, }
        optional "verbosity" [] { pub verbosity: Option<String>, }
        optional "prompt_cache_key" [] { pub prompt_cache_key: Option<String>, }
        optional "safety_identifier" [] { pub safety_identifier: Option<String>, }
        optional "user" [] { pub user: Option<String>, }
        optional "function_call" [] { pub function_call: Option<Value>, }
        optional "audio" [] { pub audio: Option<AudioParam>, }
        optional "functions" [] { pub functions: Option<Vec<FunctionDefinition>>, }
        optional "moderation" [] { pub moderation: Option<ModerationConfig>, }
        optional "prediction" [] { pub prediction: Option<Prediction>, }
        optional "prompt_cache_options" [] { pub prompt_cache_options: Option<PromptCacheOptions>, }
        optional "prompt_cache_retention" [] { pub prompt_cache_retention: Option<String>, }
        optional "web_search_options" [] { pub web_search_options: Option<WebSearchOptions>, }
        extension "extra" [] { pub extra: Map<String, Value>, }
    }
    constraints {
        model => validate::constraint_model,
        messages => validate::constraint_messages,
        temperature => validate::constraint_temperature,
        presence_penalty => validate::constraint_presence_penalty,
        frequency_penalty => validate::constraint_frequency_penalty,
        logit_bias => validate::constraint_logit_bias,
        top_p => validate::constraint_top_p,
        n => validate::constraint_n,
        stop => validate::constraint_stop,
        safety_identifier => validate::constraint_safety_identifier,
        metadata => validate::constraint_metadata,
        functions => validate::constraint_functions,
    }
    validate = validate;
}

/// Audio output parameters.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioParam {
    /// Output format: `wav`, `aac`, `mp3`, `flac`, `opus`, or `pcm16`.
    pub format: String,
    /// Voice: a built-in name, or a custom voice object such as `{ "id": "voice_xxx" }`.
    pub voice: Value,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Static predicted output content.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Prediction {
    /// Content type, currently only `content`.
    #[serde(rename = "type")]
    pub kind: String,
    /// Predicted content: a string or an array of text parts.
    pub content: Content,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Prompt cache options.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PromptCacheOptions {
    /// `implicit` or `explicit`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    /// Minimum lifetime of a cache breakpoint, currently only `30m`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ttl: Option<String>,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Content moderation configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModerationConfig {
    /// Moderation model.
    pub model: String,
    /// Policies for input and output.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub policy: Option<ModerationPolicy>,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Moderation policy.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModerationPolicy {
    /// Policy for input content.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input: Option<ModerationMode>,
    /// Policy for output content.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<ModerationMode>,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Mode for one side of the moderation policy.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModerationMode {
    /// `score` or `block`.
    pub mode: String,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Web search options.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WebSearchOptions {
    /// Context budget for the search: `low`, `medium`, or `high`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub search_context_size: Option<String>,
    /// Approximate user location.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_location: Option<WebSearchUserLocation>,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// User location for search.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WebSearchUserLocation {
    /// Location type, currently only `approximate`.
    #[serde(default, rename = "type", skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// Approximate location.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approximate: Option<WebSearchApproximate>,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Approximate location.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WebSearchApproximate {
    /// City.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub city: Option<String>,
    /// Two-letter ISO country code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub country: Option<String>,
    /// Region.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
    /// IANA time zone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timezone: Option<String>,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Streaming options.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StreamOptions {
    /// Append a final chunk that carries only `usage`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub include_usage: Option<bool>,
    /// Add padding to chunks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub include_obfuscation: Option<bool>,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Stop sequences.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Stop {
    /// One stop sequence.
    One(String),
    /// Several stop sequences.
    Many(Vec<String>),
}

/// Output format constraint.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResponseFormat {
    /// `text`, `json_object`, or `json_schema`.
    #[serde(rename = "type")]
    pub kind: String,
    /// Schema definition for structured output.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub json_schema: Option<Value>,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// One conversation message. The fields of all roles form a union; absent fields are `None`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Message {
    /// Role, see `ROLE_*`; a role added by the specification still decodes.
    pub role: String,
    /// Message content, a string or an array of parts; an assistant message may have none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<Content>,
    /// Participant name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Tool calls made by the assistant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_calls: Option<Vec<ToolCall>>,
    /// Call id this tool message answers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
    /// Deprecated function call, preserved as-is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub function_call: Option<Value>,
    /// Model refusal note.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refusal: Option<String>,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Message content.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Content {
    /// Plain text.
    Text(String),
    /// Array of content parts.
    Parts(Vec<ContentPart>),
}

/// One content part. The struct is tolerant, so a part type added by the specification still decodes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ContentPart {
    /// Part type, see `CONTENT_PART_*`.
    #[serde(rename = "type")]
    pub kind: String,
    /// Text content.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Image part.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_url: Option<ImageUrl>,
    /// Audio input part.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_audio: Option<InputAudio>,
    /// File part.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<FileData>,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Image address and detail level.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImageUrl {
    /// Image URL or base64 data URL.
    pub url: String,
    /// Detail level: `auto`, `low`, `high`, or `original`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Audio input part. Base64 data stays a string.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InputAudio {
    /// Base64-encoded audio data.
    pub data: String,
    /// `wav` or `mp3`.
    pub format: String,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// File part.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FileData {
    /// Uploaded file id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_id: Option<String>,
    /// Inline file data.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_data: Option<String>,
    /// File name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filename: Option<String>,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// One tool definition. Function and custom tools are alternatives.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tool {
    /// Tool type, see `TOOL_TYPE_*`.
    #[serde(rename = "type")]
    pub kind: String,
    /// Function definition, used by function tools.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub function: Option<FunctionDefinition>,
    /// Custom tool definition, used by custom tools.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom: Option<CustomTool>,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Function definition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FunctionDefinition {
    /// Function name.
    pub name: String,
    /// Function description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Parameters as a JSON Schema.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parameters: Option<Value>,
    /// Require output to follow the schema.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strict: Option<bool>,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Custom tool definition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CustomTool {
    /// Custom tool name.
    pub name: String,
    /// Custom tool description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Input format; unconstrained text when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<CustomToolFormat>,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Input format for a custom tool.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CustomToolFormat {
    /// Format type, see `CUSTOM_TOOL_FORMAT_*`.
    #[serde(rename = "type")]
    pub kind: String,
    /// Grammar definition, used when the type is `grammar`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grammar: Option<GrammarDefinition>,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Grammar definition for a custom tool.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GrammarDefinition {
    /// Grammar definition text.
    pub definition: String,
    /// Grammar syntax, see `GRAMMAR_SYNTAX_*`.
    pub syntax: String,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Tool selection.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ToolChoice {
    /// `none`, `auto`, or `required`.
    Mode(String),
    /// A named function.
    Function(NamedToolChoice),
    /// A named custom tool.
    Custom(NamedCustomToolChoice),
    /// A pre-defined set of tools.
    AllowedTools(AllowedToolsChoice),
    /// A shape added by the specification that this crate does not model.
    Other(Value),
}

/// Tool selection that names a function.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NamedToolChoice {
    /// Tool type, currently only `function`.
    #[serde(rename = "type")]
    pub kind: String,
    /// Target function.
    pub function: ToolChoiceFunction,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Function referenced by a tool selection.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolChoiceFunction {
    /// Function name.
    pub name: String,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Tool selection that names a custom tool.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NamedCustomToolChoice {
    /// Tool type, see `TOOL_TYPE_CUSTOM`.
    #[serde(rename = "type")]
    pub kind: String,
    /// Target custom tool.
    pub custom: ToolChoiceCustom,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Custom tool referenced by a tool selection.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolChoiceCustom {
    /// Custom tool name.
    pub name: String,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Tool selection that constrains the available tools.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AllowedToolsChoice {
    /// Tool type, see `TOOL_CHOICE_ALLOWED_TOOLS`.
    #[serde(rename = "type")]
    pub kind: String,
    /// Allowed tool configuration.
    pub allowed_tools: AllowedTools,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Allowed tools and their selection mode.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AllowedTools {
    /// Selection mode, see `TOOL_CHOICE_*`.
    pub mode: String,
    /// Allowed tool definitions.
    pub tools: Vec<Tool>,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// One tool call made by the assistant.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolCall {
    /// Call id.
    pub id: String,
    /// Tool type, see `TOOL_TYPE_*`.
    #[serde(rename = "type")]
    pub kind: String,
    /// Called function, used by function tool calls.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub function: Option<CalledFunction>,
    /// Called custom tool, used by custom tool calls.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom: Option<CustomToolCall>,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Called function and its arguments.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CalledFunction {
    /// Function name.
    pub name: String,
    /// Arguments as a JSON string. The model may emit invalid JSON; the crate does not parse it.
    pub arguments: String,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Called custom tool and its input.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CustomToolCall {
    /// Custom tool name.
    pub name: String,
    /// Input for the custom tool.
    pub input: String,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

crate::model_macro::protocol_model! {
    /// `/chat/completions` non-streaming response body.
    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    pub struct Response {
        required "id" [] {
            /// Response id.
            pub id: String,
        }
        required "object" [] {
            /// Object type, usually `chat.completion`.
            pub object: String,
        }
        required "created" [] {
            /// Creation time as a Unix timestamp in seconds.
            pub created: u64,
        }
        required "model" [] {
            /// Model that produced the response.
            pub model: String,
        }
        required "choices" [] {
            /// Candidate results.
            pub choices: Vec<Choice>,
        }
        optional "usage" [] {
            /// Token usage.
            pub usage: Option<Usage>,
        }
        optional "service_tier" [] {
            /// Service tier.
            pub service_tier: Option<String>,
        }
        optional "system_fingerprint" [] {
            /// Backend configuration fingerprint.
            pub system_fingerprint: Option<String>,
        }
        extension "extra" [] {
            /// Fields without a model, preserved as-is.
            pub extra: Map<String, Value>,
        }
    }
    validate = !;
}

/// One candidate result.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Choice {
    /// Candidate index.
    pub index: u32,
    /// Generated message.
    pub message: Message,
    /// Stop reason, see `FINISH_*`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finish_reason: Option<String>,
    /// Log probability details; the shape varies by model and stays raw.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logprobs: Option<Value>,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Token usage.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Usage {
    /// Prompt token count.
    pub prompt_tokens: u32,
    /// Completion token count.
    pub completion_tokens: u32,
    /// Total token count.
    pub total_tokens: u32,
    /// Prompt token details.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt_tokens_details: Option<PromptTokensDetails>,
    /// Completion token details.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completion_tokens_details: Option<CompletionTokensDetails>,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Prompt token details.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PromptTokensDetails {
    /// Tokens read from cache.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cached_tokens: Option<u32>,
    /// Tokens written to cache.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_write_tokens: Option<u32>,
    /// Audio tokens.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio_tokens: Option<u32>,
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

/// Completion token details.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompletionTokensDetails {
    /// Reasoning tokens.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning_tokens: Option<u32>,
    /// Audio tokens.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio_tokens: Option<u32>,
    /// Text tokens.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_tokens: Option<u32>,
    /// Predicted tokens that appeared in the output.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accepted_prediction_tokens: Option<u32>,
    /// Predicted tokens that did not appear in the output.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rejected_prediction_tokens: Option<u32>,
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
