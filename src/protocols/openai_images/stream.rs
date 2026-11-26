//! 图像生成的事件流。
//!
//! 开启 `stream` 后，官方只发两种事件：`image_generation.partial_image` 和
//! `image_generation.completed`，字段以 `openai-python` 的
//! `image_gen_partial_image_event.py`、`image_gen_completed_event.py` 为准
//! （2026-11-26 读取）。两者都不带 `[DONE]`，流结束即结束。

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::error::{Error, Result};
use crate::sse;

/// 事件：一张中间图可用。
pub const EVENT_PARTIAL_IMAGE: &str = "image_generation.partial_image";
/// 事件：最终图可用。
pub const EVENT_COMPLETED: &str = "image_generation.completed";

/// 一条图像生成事件。两种事件共用这个结构，字段按事件类型出现。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StreamEvent {
    /// 事件名，取值见 `EVENT_*`；新增事件类型也能解码。
    #[serde(rename = "type")]
    pub kind: String,
    /// base64 编码的图像数据。本库不解码。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub b64_json: Option<String>,
    /// 背景设置。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<String>,
    /// 事件创建时间的 Unix 时间戳（秒）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_at: Option<u64>,
    /// 输出格式。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_format: Option<String>,
    /// 中间图的 0 基序号，只有 partial_image 事件携带。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub partial_image_index: Option<u32>,
    /// 质量设置。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quality: Option<String>,
    /// 尺寸。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<String>,
    /// token 用量，completed 事件可能携带，结构按模型变化，原样保留。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<Value>,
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

    /// 是否是最终图事件。
    pub fn is_completed(&self) -> bool {
        self.kind == EVENT_COMPLETED
    }
}
