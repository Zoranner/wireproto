//! Chat Completions 的 SSE 事件流与累加器。
//!
//! 每个事件块的 `object` 是 `chat.completion.chunk`，增量放在 `choices[].delta`。
//! 流的最后一条是 `data: [DONE]`，官方 SDK 用前缀匹配判断。

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::error::{Error, Result};
use crate::sse;

use super::Usage;

/// 流终止标记。
pub const DONE_SENTINEL: &str = "[DONE]";

/// 从 SSE 事件里解出的一条流式事件。
#[derive(Debug, Clone, PartialEq)]
pub enum StreamEvent {
    /// 一个增量事件块。
    Chunk(Box<Chunk>),
    /// 流结束标记。
    Done,
}

impl StreamEvent {
    /// 从 `data` 字段解析。以 `[DONE]` 开头即为结束标记。
    pub fn from_data(data: &str) -> Result<Self> {
        if data.starts_with(DONE_SENTINEL) {
            return Ok(Self::Done);
        }
        serde_json::from_str(data)
            .map(|chunk| Self::Chunk(Box::new(chunk)))
            .map_err(Error::Json)
    }

    /// 从 SSE 事件解析。
    pub fn from_event(event: &sse::Event) -> Result<Self> {
        Self::from_data(&event.data)
    }
}

/// 一个流式事件块。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Chunk {
    /// 响应 id，同一流内保持不变。
    pub id: String,
    /// 对象类型，通常为 `chat.completion.chunk`。
    pub object: String,
    /// 创建时间的 Unix 时间戳（秒）。
    pub created: u64,
    /// 生成响应的模型。
    pub model: String,
    /// 增量候选。开启 `include_usage` 时最后一个事件块可以是空数组。
    pub choices: Vec<StreamChoice>,
    /// token 用量，通常只出现在最后一个事件块。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<Usage>,
    /// 服务档位。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub service_tier: Option<String>,
    /// 后端配置指纹。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system_fingerprint: Option<String>,
    /// 用于归一化事件块大小的填充串。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub obfuscation: Option<String>,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// 一个增量候选。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StreamChoice {
    /// 候选序号。
    pub index: u32,
    /// 增量内容。
    pub delta: Delta,
    /// 结束原因，取值见 `super::FINISH_*`。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finish_reason: Option<String>,
    /// logprob 明细，原样保留。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logprobs: Option<Value>,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// 增量内容。所有字段都是可选的分片，不能当成完整值使用。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Delta {
    /// 文本分片。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    /// 角色，通常只在第一个事件块出现。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    /// 拒答说明的分片。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refusal: Option<String>,
    /// 工具调用的分片，按 `index` 归并。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_calls: Option<Vec<DeltaToolCall>>,
    /// 已废弃的函数调用分片。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub function_call: Option<DeltaFunctionCall>,
    /// 音频输出分片。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio: Option<DeltaAudio>,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// 工具调用的增量分片。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeltaToolCall {
    /// 调用序号，同一流内稳定。
    pub index: u32,
    /// 调用 id，通常只在第一个分片出现。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// 工具类型，通常只在第一个分片出现。
    #[serde(default, rename = "type", skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// 函数名与参数分片。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub function: Option<DeltaFunction>,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// 函数调用的增量分片。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeltaFunction {
    /// 函数名分片。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// 参数分片，需要调用方拼接后再解析。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arguments: Option<String>,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// 已废弃的函数调用分片。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeltaFunctionCall {
    /// 函数名分片。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// 参数分片。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arguments: Option<String>,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// 音频输出分片。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeltaAudio {
    /// 音频响应 id。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// base64 音频数据。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<String>,
    /// 音频过期时间的 Unix 时间戳（秒）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<i64>,
    /// 音频转写文本。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transcript: Option<String>,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Chunk {
    /// 从字节解码一个事件块。
    pub fn from_slice(bytes: &[u8]) -> Result<Self> {
        serde_json::from_slice(bytes).map_err(Error::Json)
    }

    /// 编码成字节。
    pub fn to_vec(&self) -> Result<Vec<u8>> {
        serde_json::to_vec(self).map_err(Error::Json)
    }
}

/// 把增量事件块拼成完整结果。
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
    /// 创建累加器。
    pub fn new() -> Self {
        Self::default()
    }

    /// 累加一个事件。`Done` 只置位，不产生内容。
    pub fn push(&mut self, event: &StreamEvent) {
        match event {
            StreamEvent::Done => self.done = true,
            StreamEvent::Chunk(chunk) => self.push_chunk(chunk),
        }
    }

    /// 是否已经收到终止标记。
    pub fn is_done(&self) -> bool {
        self.done
    }

    /// 取出拼接结果。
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

/// 累加结果。
#[derive(Debug, Clone, PartialEq)]
pub struct Assembled {
    /// 响应 id。
    pub id: Option<String>,
    /// 对象类型。
    pub object: Option<String>,
    /// 创建时间。
    pub created: Option<u64>,
    /// 模型。
    pub model: Option<String>,
    /// 服务档位。
    pub service_tier: Option<String>,
    /// 后端配置指纹。
    pub system_fingerprint: Option<String>,
    /// token 用量。
    pub usage: Option<Usage>,
    /// 最后一个事件块携带的未建模字段。
    pub extra: Map<String, Value>,
    /// 按序号排列的候选结果。
    pub choices: Vec<AssembledChoice>,
}

/// 拼接后的一个候选结果。
#[derive(Debug, Clone, PartialEq)]
pub struct AssembledChoice {
    /// 候选序号。
    pub index: u32,
    /// 角色。
    pub role: Option<String>,
    /// 拼接后的文本。
    pub content: String,
    /// 拼接后的拒答说明。
    pub refusal: Option<String>,
    /// 结束原因。
    pub finish_reason: Option<String>,
    /// 按序号排列的完整工具调用。
    pub tool_calls: Vec<AssembledToolCall>,
}

/// 拼接后的一个工具调用。
#[derive(Debug, Clone, PartialEq)]
pub struct AssembledToolCall {
    /// 调用序号。
    pub index: u32,
    /// 调用 id。
    pub id: Option<String>,
    /// 工具类型。
    pub kind: Option<String>,
    /// 函数名。
    pub name: Option<String>,
    /// 拼接后的参数 JSON 文本。
    pub arguments: String,
}
