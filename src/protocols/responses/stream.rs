//! Responses 的 SSE 事件流。
//!
//! 官方事件面很宽，本模块用一个宽容结构体承载全部事件：`type` 保留事件名，
//! 常用字段单独建模，其余进 `extra`。事件流以 `response.completed`、
//! `response.failed` 或 `response.incomplete` 结束，没有 `[DONE]` 标记。

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::error::{Error, Result};
use crate::sse;

/// 事件：响应已创建。
pub const EVENT_CREATED: &str = "response.created";
/// 事件：输出条目已加入。
pub const EVENT_OUTPUT_ITEM_ADDED: &str = "response.output_item.added";
/// 事件：输出条目已完成。
pub const EVENT_OUTPUT_ITEM_DONE: &str = "response.output_item.done";
/// 事件：文本增量。
pub const EVENT_OUTPUT_TEXT_DELTA: &str = "response.output_text.delta";
/// 事件：文本完成。
pub const EVENT_OUTPUT_TEXT_DONE: &str = "response.output_text.done";
/// 事件：响应完成。
pub const EVENT_COMPLETED: &str = "response.completed";
/// 事件：响应失败。
pub const EVENT_FAILED: &str = "response.failed";
/// 事件：响应未完成。
pub const EVENT_INCOMPLETE: &str = "response.incomplete";
/// 事件：流内错误。
pub const EVENT_ERROR: &str = "error";

/// 一条流式事件。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StreamEvent {
    /// 事件名，取值见 `EVENT_*`；未知事件也能解码。
    #[serde(rename = "type")]
    pub kind: String,
    /// 事件序号。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sequence_number: Option<u64>,
    /// 完整响应快照，`response.*` 事件携带。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub response: Option<super::Response>,
    /// 相关条目，`response.output_item.*` 事件携带。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<super::OutputItem>,
    /// 条目 id。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item_id: Option<String>,
    /// 输出条目在数组里的序号。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_index: Option<u32>,
    /// 内容片段在数组里的序号。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_index: Option<u32>,
    /// 文本增量。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delta: Option<String>,
    /// 完整文本。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// 错误详情。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<Value>,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl StreamEvent {
    /// 从 `data` 字段解析。
    pub fn from_data(data: &str) -> Result<Self> {
        serde_json::from_str(data).map_err(Error::Json)
    }

    /// 从 SSE 事件解析。
    pub fn from_event(event: &sse::Event) -> Result<Self> {
        Self::from_data(&event.data)
    }

    /// 是否是终止事件。
    pub fn is_terminal(&self) -> bool {
        matches!(
            self.kind.as_str(),
            EVENT_COMPLETED | EVENT_FAILED | EVENT_INCOMPLETE
        )
    }
}

impl StreamEvent {
    /// 从字节解码。
    pub fn from_slice(bytes: &[u8]) -> Result<Self> {
        serde_json::from_slice(bytes).map_err(Error::Json)
    }

    /// 编码成字节。
    pub fn to_vec(&self) -> Result<Vec<u8>> {
        serde_json::to_vec(self).map_err(Error::Json)
    }
}
