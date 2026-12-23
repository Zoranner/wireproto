//! Chat Completions SSE event stream and accumulator.
//!
//! Each chunk has `object` set to `chat.completion.chunk`, with deltas under `choices[].delta`.
//! The stream ends with `data: [DONE]`, which the official SDK matches by prefix.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::error::{Error, Result};
use crate::sse;

use super::Usage;

/// Stream terminator.
pub const DONE_SENTINEL: &str = "[DONE]";

/// One stream event decoded from an SSE event.
#[derive(Debug, Clone, PartialEq)]
pub enum StreamEvent {
    /// An incremental chunk.
    Chunk(Box<Chunk>),
    /// Stream terminator marker.
    Done,
}

impl StreamEvent {
    /// Parses the `data` field. A value starting with `[DONE]` is the terminator.
    pub fn from_data(data: &str) -> Result<Self> {
        if data.starts_with(DONE_SENTINEL) {
            return Ok(Self::Done);
        }
        serde_json::from_str(data)
            .map(|chunk| Self::Chunk(Box::new(chunk)))
            .map_err(Error::Json)
    }

    /// Parses an SSE event.
    pub fn from_event(event: &sse::Event) -> Result<Self> {
        Self::from_data(&event.data)
    }
}

crate::model_macro::protocol_model! {
    /// One streamed chunk.
    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    pub struct Chunk {
        required "id" [] {
            /// Response id, stable within the stream.
            pub id: String,
        }
        required "object" [] {
            /// Object type, usually `chat.completion.chunk`.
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
            /// Incremental candidates.
            pub choices: Vec<StreamChoice>,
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
        optional "obfuscation" [] {
            /// Padding that normalizes chunk size.
            pub obfuscation: Option<String>,
        }
        extension "extra" [] {
            /// Fields without a model, preserved as-is.
            pub extra: Map<String, Value>,
        }
    }
    validate = !;
}

/// One incremental candidate.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StreamChoice {
    /// Candidate index.
    pub index: u32,
    /// Incremental content.
    pub delta: Delta,
    /// Stop reason, see `super::FINISH_*`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finish_reason: Option<String>,
    /// Log probability details, preserved as-is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logprobs: Option<Value>,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Incremental content. Every field is a fragment; treat none of them as a complete value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Delta {
    /// Text fragment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    /// Role, usually only on the first chunk.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    /// Refusal fragment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refusal: Option<String>,
    /// Tool-call fragments, merged by `index`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_calls: Option<Vec<DeltaToolCall>>,
    /// Deprecated function-call fragment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub function_call: Option<DeltaFunctionCall>,
    /// Audio output fragment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio: Option<DeltaAudio>,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Incremental tool-call fragment.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeltaToolCall {
    /// Call index, stable within the stream.
    pub index: u32,
    /// Call id, usually only in the first fragment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// Tool type, usually only in the first fragment.
    #[serde(default, rename = "type", skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// Function name and argument fragments.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub function: Option<DeltaFunction>,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Incremental function-call fragment.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeltaFunction {
    /// Function name fragment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Argument fragment; the caller joins the fragments before parsing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arguments: Option<String>,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Deprecated function-call fragment.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeltaFunctionCall {
    /// Function name fragment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Argument fragment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arguments: Option<String>,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Audio output fragment.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeltaAudio {
    /// Audio response id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// Base64 audio data.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<String>,
    /// Expiry time as a Unix timestamp in seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<i64>,
    /// Audio transcript.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transcript: Option<String>,
    /// Fields without a model, preserved as-is.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Chunk {
    /// Decodes one chunk from bytes.
    pub fn from_slice(bytes: &[u8]) -> Result<Self> {
        serde_json::from_slice(bytes).map_err(Error::Json)
    }

    /// Encodes to bytes.
    pub fn to_vec(&self) -> Result<Vec<u8>> {
        serde_json::to_vec(self).map_err(Error::Json)
    }
}

/// Assembles chunks into a complete result.
#[derive(Debug, Default)]
pub struct StreamAccumulator {
    id: Option<String>,
    object: Option<String>,
    created: Option<u64>,
    model: Option<String>,
    service_tier: Option<String>,
    system_fingerprint: Option<String>,
    usage: Option<Usage>,
    extra: Map<String, Value>,
    choices: BTreeMap<u32, ChoiceState>,
    done: bool,
}

#[derive(Debug, Default)]
struct ChoiceState {
    role: Option<String>,
    content: String,
    refusal: Option<String>,
    tool_calls: BTreeMap<u32, ToolCallState>,
    finish_reason: Option<String>,
}

#[derive(Debug, Default)]
struct ToolCallState {
    id: Option<String>,
    kind: Option<String>,
    name: Option<String>,
    arguments: String,
}

impl StreamAccumulator {
    /// Creates an accumulator.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds one event. `Done` only sets the flag.
    pub fn push(&mut self, event: &StreamEvent) {
        match event {
            StreamEvent::Done => self.done = true,
            StreamEvent::Chunk(chunk) => self.push_chunk(chunk),
        }
    }

    /// Whether the terminator has arrived.
    pub fn is_done(&self) -> bool {
        self.done
    }

    /// Returns the assembled result.
    pub fn finish(self) -> Assembled {
        Assembled {
            id: self.id,
            object: self.object,
            created: self.created,
            model: self.model,
            service_tier: self.service_tier,
            system_fingerprint: self.system_fingerprint,
            usage: self.usage,
            extra: self.extra,
            choices: self
                .choices
                .into_iter()
                .map(|(index, state)| AssembledChoice {
                    index,
                    role: state.role,
                    content: state.content,
                    refusal: state.refusal,
                    finish_reason: state.finish_reason,
                    tool_calls: state
                        .tool_calls
                        .into_iter()
                        .map(|(index, call)| AssembledToolCall {
                            index,
                            id: call.id,
                            kind: call.kind,
                            name: call.name,
                            arguments: call.arguments,
                        })
                        .collect(),
                })
                .collect(),
        }
    }

    fn push_chunk(&mut self, chunk: &Chunk) {
        if self.id.is_none() {
            self.id = Some(chunk.id.clone());
        }
        if self.object.is_none() {
            self.object = Some(chunk.object.clone());
        }
        if self.created.is_none() {
            self.created = Some(chunk.created);
        }
        if self.model.is_none() {
            self.model = Some(chunk.model.clone());
        }
        if chunk.service_tier.is_some() {
            self.service_tier = chunk.service_tier.clone();
        }
        if chunk.system_fingerprint.is_some() {
            self.system_fingerprint = chunk.system_fingerprint.clone();
        }
        if chunk.usage.is_some() {
            self.usage = chunk.usage.clone();
        }
        if !chunk.extra.is_empty() {
            self.extra = chunk.extra.clone();
        }

        for choice in &chunk.choices {
            let state = self.choices.entry(choice.index).or_default();
            if let Some(role) = &choice.delta.role {
                state.role = Some(role.clone());
            }
            if let Some(content) = &choice.delta.content {
                state.content.push_str(content);
            }
            if let Some(refusal) = &choice.delta.refusal {
                state
                    .refusal
                    .get_or_insert_with(String::new)
                    .push_str(refusal);
            }
            if let Some(finish_reason) = &choice.finish_reason {
                state.finish_reason = Some(finish_reason.clone());
            }
            if let Some(tool_calls) = &choice.delta.tool_calls {
                for call in tool_calls {
                    state.push_tool_call(call);
                }
            }
        }
    }
}

impl ChoiceState {
    fn push_tool_call(&mut self, call: &DeltaToolCall) {
        let state = self.tool_calls.entry(call.index).or_default();
        if let Some(id) = &call.id {
            state.id = Some(id.clone());
        }
        if let Some(kind) = &call.kind {
            state.kind = Some(kind.clone());
        }
        if let Some(function) = &call.function {
            if let Some(name) = &function.name {
                state.name = Some(name.clone());
            }
            if let Some(arguments) = &function.arguments {
                state.arguments.push_str(arguments);
            }
        }
    }
}

/// Assembled result.
#[derive(Debug, Clone, PartialEq)]
pub struct Assembled {
    /// Response id.
    pub id: Option<String>,
    /// Object type.
    pub object: Option<String>,
    /// Creation time.
    pub created: Option<u64>,
    /// Model.
    pub model: Option<String>,
    /// Service tier.
    pub service_tier: Option<String>,
    /// Backend configuration fingerprint.
    pub system_fingerprint: Option<String>,
    /// Token usage.
    pub usage: Option<Usage>,
    /// Fields without a model from the last chunk.
    pub extra: Map<String, Value>,
    /// Candidates ordered by index.
    pub choices: Vec<AssembledChoice>,
}

/// One assembled candidate.
#[derive(Debug, Clone, PartialEq)]
pub struct AssembledChoice {
    /// Candidate index.
    pub index: u32,
    /// Role.
    pub role: Option<String>,
    /// Assembled text.
    pub content: String,
    /// Assembled refusal.
    pub refusal: Option<String>,
    /// Stop reason.
    pub finish_reason: Option<String>,
    /// Complete tool calls ordered by index.
    pub tool_calls: Vec<AssembledToolCall>,
}

/// One assembled tool call.
#[derive(Debug, Clone, PartialEq)]
pub struct AssembledToolCall {
    /// Call index.
    pub index: u32,
    /// Call id.
    pub id: Option<String>,
    /// Tool type.
    pub kind: Option<String>,
    /// Function name.
    pub name: Option<String>,
    /// Joined argument text.
    pub arguments: String,
}
