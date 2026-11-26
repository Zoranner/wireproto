//! OpenAI Responses 线协议编解码。
//!
//! 端点 `POST /responses`：JSON 请求、JSON 响应、SSE 事件流与错误体。
//! 字段以官方 OpenAPI spec 生成的 `openai-python` 类型为准（2026-11-26 读取：
//! `responses/response.py`、`response_create_params.py`、`response_output_item.py`、
//! `response_output_message.py`、`response_reasoning_item.py`、`response_usage.py`）。
//!
//! 这个协议的类型面比 chat completions 宽得多：官方目前有 shell、mcp、apply_patch、
//! 图像生成等四十多种事件和二十多种输入输出条目。本模块只建模其中的稳定核心，
//! 其余条目按宽容结构体解码并靠 `extra` 双向保留，不为未消费的类型造枚举。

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

/// `POST /responses`
pub const RESPONSES_PATH: &str = "/responses";
/// 响应的 `object` 取值。
pub const OBJECT_RESPONSE: &str = "response";

/// 条目类型：消息。
pub const ITEM_MESSAGE: &str = "message";
/// 条目类型：函数调用。
pub const ITEM_FUNCTION_CALL: &str = "function_call";
/// 条目类型：函数调用结果。
pub const ITEM_FUNCTION_CALL_OUTPUT: &str = "function_call_output";
/// 条目类型：推理项。
pub const ITEM_REASONING: &str = "reasoning";

/// 内容类型：输出文本。
pub const CONTENT_OUTPUT_TEXT: &str = "output_text";
/// 内容类型：输入文本。
pub const CONTENT_INPUT_TEXT: &str = "input_text";
/// 内容类型：输入图像。
pub const CONTENT_INPUT_IMAGE: &str = "input_image";
/// 内容类型：输入文件。
pub const CONTENT_INPUT_FILE: &str = "input_file";
/// 内容类型：拒答。
pub const CONTENT_REFUSAL: &str = "refusal";

/// `/responses` 的请求体。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Request {
    /// 模型 ID。本库不维护模型目录。
    pub model: String,
    /// 输入：整段文本，或条目数组。
    pub input: Input,
    /// 系统级指令。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instructions: Option<String>,
    /// 输出 token 上限。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_output_tokens: Option<u32>,
    /// 采样温度。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f64>,
    /// 核采样阈值。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top_p: Option<f64>,
    /// 是否返回事件流。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stream: Option<bool>,
    /// 是否允许存储本次结果。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub store: Option<bool>,
    /// 续接的上一次响应 id。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous_response_id: Option<String>,
    /// 可用工具。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tools: Option<Vec<Tool>>,
    /// 工具选择策略。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_choice: Option<Value>,
    /// 是否允许并行工具调用。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parallel_tool_calls: Option<bool>,
    /// 推理配置。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning: Option<Value>,
    /// 输出文本配置。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<Value>,
    /// 截断策略。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub truncation: Option<String>,
    /// 需要额外返回的字段。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub include: Option<Vec<String>>,
    /// 服务档位。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub service_tier: Option<String>,
    /// 终端用户标识。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,
    /// 附加元数据。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metadata: Option<Map<String, Value>>,
    /// 是否后台执行。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<bool>,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// 请求输入。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Input {
    /// 整段文本。
    Text(String),
    /// 条目数组。
    Items(Vec<InputItem>),
}

/// 一个输入条目。不同 `type` 的字段是并集，缺省为 `None`，
/// 未建模条目也能原样保留。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InputItem {
    /// 条目类型，取值见 `ITEM_*`。
    #[serde(default, rename = "type", skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// 条目 id。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// 角色，消息条目使用。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    /// 消息内容。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<InputContent>,
    /// 函数调用的 id。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub call_id: Option<String>,
    /// 函数名。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// 函数参数字符串。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arguments: Option<String>,
    /// 函数调用结果。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<Value>,
    /// 推理摘要。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<Vec<SummaryText>>,
    /// 加密的推理内容。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub encrypted_content: Option<String>,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// 输入内容。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum InputContent {
    /// 纯文本。
    Text(String),
    /// 内容片段数组。
    Parts(Vec<InputPart>),
}

/// 一个输入片段。用宽容结构体而不是按 `type` 分派的枚举。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InputPart {
    /// 片段类型，取值见 `CONTENT_INPUT_*`。
    #[serde(rename = "type")]
    pub kind: String,
    /// 文本内容。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// 图像地址。官方不同版本先后用过字符串和对象，这里按原样保留。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_url: Option<Value>,
    /// 图像细节级别。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// 已上传文件的 id。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_id: Option<String>,
    /// 内联文件数据。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_data: Option<String>,
    /// 文件名。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filename: Option<String>,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// 一个工具定义。官方工具有 function、custom、web_search、mcp、shell 等十几种，
/// 这里只把 function 的常用字段单独建模，其余字段和其余工具类型都进 `extra`，
/// 所以任何工具对象都能原样解码，不会因为不认识某个工具类型而拒绝整条请求。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tool {
    /// 工具类型，常见取值 `function`。
    #[serde(rename = "type")]
    pub kind: String,
    /// 函数名，function 工具使用。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// 函数说明。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// JSON Schema 形式的参数定义。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parameters: Option<Value>,
    /// 是否严格按 schema 校验。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strict: Option<bool>,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// `/responses` 的响应体。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Response {
    /// 响应 id。
    pub id: String,
    /// 对象类型，通常为 `response`。
    pub object: String,
    /// 创建时间的 Unix 时间戳（秒）。
    pub created_at: u64,
    /// 状态，例如 `completed`、`in_progress`、`incomplete`、`failed`。
    pub status: String,
    /// 生成响应的模型。
    pub model: String,
    /// 输出条目。
    pub output: Vec<OutputItem>,
    /// 错误详情。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<Value>,
    /// 未完成原因。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub incomplete_details: Option<IncompleteDetails>,
    /// 请求里的系统级指令回显。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instructions: Option<String>,
    /// 输出 token 上限回显。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_output_tokens: Option<u32>,
    /// 是否允许并行工具调用。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parallel_tool_calls: Option<bool>,
    /// 续接的上一次响应 id。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous_response_id: Option<String>,
    /// 推理配置回显。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning: Option<Value>,
    /// 是否允许存储。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub store: Option<bool>,
    /// 采样温度回显。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f64>,
    /// 输出文本配置回显。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<Value>,
    /// 工具选择回显。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_choice: Option<Value>,
    /// 工具列表回显。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tools: Option<Vec<Tool>>,
    /// 核采样阈值回显。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top_p: Option<f64>,
    /// 截断策略回显。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub truncation: Option<String>,
    /// token 用量。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<Usage>,
    /// 终端用户标识回显。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,
    /// 附加元数据回显。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metadata: Option<Map<String, Value>>,
    /// 服务档位。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub service_tier: Option<String>,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// 未完成原因。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IncompleteDetails {
    /// `max_output_tokens`、`max_messages`、`content_filter` 或 `steered`。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// 一个输出条目。消息、函数调用、推理项共用这个宽容结构，
/// 其他条目按未建模字段保留。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OutputItem {
    /// 条目类型，取值见 `ITEM_*`。
    #[serde(rename = "type")]
    pub kind: String,
    /// 条目 id。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// 状态。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    /// 角色，消息条目使用。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    /// 消息内容。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<Vec<OutputPart>>,
    /// 函数调用 id。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub call_id: Option<String>,
    /// 函数名。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// 函数参数字符串。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arguments: Option<String>,
    /// 推理摘要。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<Vec<SummaryText>>,
    /// 加密的推理内容。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub encrypted_content: Option<String>,
    /// 消息阶段，例如 `commentary` 或 `final_answer`。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase: Option<String>,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// 一个输出片段。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OutputPart {
    /// 片段类型，取值见 `CONTENT_OUTPUT_TEXT`、`CONTENT_REFUSAL`。
    #[serde(rename = "type")]
    pub kind: String,
    /// 文本内容。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// 拒答说明。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refusal: Option<String>,
    /// 引用标注等附加信息，原样保留。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub annotations: Option<Vec<Value>>,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// 推理摘要的一段。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SummaryText {
    /// 文本。
    pub text: String,
    /// 类型，通常为 `summary_text`。
    #[serde(rename = "type")]
    pub kind: String,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// token 用量。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Usage {
    /// 输入 token 数。
    pub input_tokens: u32,
    /// 输出 token 数。
    pub output_tokens: u32,
    /// 总 token 数。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total_tokens: Option<u32>,
    /// 输入 token 明细。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_tokens_details: Option<InputTokensDetails>,
    /// 输出 token 明细。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_tokens_details: Option<OutputTokensDetails>,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// 输入 token 明细。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InputTokensDetails {
    /// 命中缓存的 token 数。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cached_tokens: Option<u32>,
    /// 写入缓存的 token 数。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_write_tokens: Option<u32>,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// 输出 token 明细。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OutputTokensDetails {
    /// 推理 token 数。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning_tokens: Option<u32>,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Request {
    /// 从字节解码。只保证结构正确，规范约束交给 `validate()`。
    pub fn from_slice(bytes: &[u8]) -> Result<Self> {
        serde_json::from_slice(bytes).map_err(Error::Json)
    }

    /// 编码成字节。
    pub fn to_vec(&self) -> Result<Vec<u8>> {
        serde_json::to_vec(self).map_err(Error::Json)
    }
}

impl Response {
    /// 从字节解码。
    pub fn from_slice(bytes: &[u8]) -> Result<Self> {
        serde_json::from_slice(bytes).map_err(Error::Json)
    }

    /// 编码成字节。
    pub fn to_vec(&self) -> Result<Vec<u8>> {
        serde_json::to_vec(self).map_err(Error::Json)
    }
}

#[cfg(test)]
mod tests;
