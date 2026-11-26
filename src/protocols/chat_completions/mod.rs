//! OpenAI Chat Completions 线协议编解码。
//!
//! 端点 `POST /chat/completions`：JSON 请求、JSON 响应、SSE 事件流与错误体。
//! 字段以官方 OpenAPI spec 生成的 `openai-python` 类型为准（2026-11-26 读取：
//! `chat/completion_create_params.py`、`chat/chat_completion.py`、
//! `chat/chat_completion_message.py`、`chat/chat_completion_chunk.py`、
//! `completion_usage.py` 以及对应的 content part 与 tool 子类型）。
//!
//! `function_call`、`functions` 已废弃，按 `Value` 直通；推理模型、提示缓存、
//! 审核等新增参数不建模，靠 `extra` 双向保留。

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

/// `POST /chat/completions`
pub const COMPLETIONS_PATH: &str = "/chat/completions";
/// 非流式响应的 `object` 取值。
pub const OBJECT_COMPLETION: &str = "chat.completion";
/// 流式事件块的 `object` 取值。
pub const OBJECT_CHUNK: &str = "chat.completion.chunk";

/// `role`：developer。
pub const ROLE_DEVELOPER: &str = "developer";
/// `role`：system。
pub const ROLE_SYSTEM: &str = "system";
/// `role`：user。
pub const ROLE_USER: &str = "user";
/// `role`：assistant。
pub const ROLE_ASSISTANT: &str = "assistant";
/// `role`：tool。
pub const ROLE_TOOL: &str = "tool";
/// `role`：function。官方标记为 deprecated。
pub const ROLE_FUNCTION: &str = "function";

/// `finish_reason`：正常结束。
pub const FINISH_STOP: &str = "stop";
/// `finish_reason`：达到长度上限。
pub const FINISH_LENGTH: &str = "length";
/// `finish_reason`：模型发起工具调用。
pub const FINISH_TOOL_CALLS: &str = "tool_calls";
/// `finish_reason`：内容被过滤。
pub const FINISH_CONTENT_FILTER: &str = "content_filter";
/// `finish_reason`：模型发起函数调用。官方标记为 deprecated。
pub const FINISH_FUNCTION_CALL: &str = "function_call";

/// 内容片段 `type`：文本。
pub const CONTENT_PART_TEXT: &str = "text";
/// 内容片段 `type`：图像。
pub const CONTENT_PART_IMAGE_URL: &str = "image_url";
/// 内容片段 `type`：音频输入。
pub const CONTENT_PART_INPUT_AUDIO: &str = "input_audio";
/// 内容片段 `type`：文件。
pub const CONTENT_PART_FILE: &str = "file";

/// 工具 `type`：函数。
pub const TOOL_TYPE_FUNCTION: &str = "function";

/// `tool_choice`：不调用工具。
pub const TOOL_CHOICE_NONE: &str = "none";
/// `tool_choice`：由模型决定。
pub const TOOL_CHOICE_AUTO: &str = "auto";
/// `tool_choice`：必须调用至少一个工具。
pub const TOOL_CHOICE_REQUIRED: &str = "required";

/// `response_format.type`：纯文本。
pub const RESPONSE_FORMAT_TEXT: &str = "text";
/// `response_format.type`：JSON 对象。
pub const RESPONSE_FORMAT_JSON_OBJECT: &str = "json_object";
/// `response_format.type`：结构化输出。
pub const RESPONSE_FORMAT_JSON_SCHEMA: &str = "json_schema";

/// `/chat/completions` 的请求体。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Request {
    /// 模型 ID。本库不维护模型目录。
    pub model: String,
    /// 会话消息，至少一条。
    pub messages: Vec<Message>,
    /// 是否返回事件流。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stream: Option<bool>,
    /// 流式选项，仅在 `stream: true` 时有效。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stream_options: Option<StreamOptions>,
    /// 采样温度，官方范围 0..=2。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f64>,
    /// 核采样阈值。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top_p: Option<f64>,
    /// 生成多少个候选。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub n: Option<u32>,
    /// 停止序列，字符串或字符串数组两种形态。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stop: Option<Stop>,
    /// 生成 token 上限。官方已建议改用 `max_completion_tokens`。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_tokens: Option<u32>,
    /// 生成 token 上限，含推理 token。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_completion_tokens: Option<u32>,
    /// 频率惩罚，官方范围 -2..=2。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub presence_penalty: Option<f64>,
    /// 存在惩罚，官方范围 -2..=2。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frequency_penalty: Option<f64>,
    /// token 级别的偏置，键是 token id。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logit_bias: Option<Map<String, Value>>,
    /// 是否返回 logprobs。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logprobs: Option<bool>,
    /// 每个位置返回多少个候选 token 的 logprob。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top_logprobs: Option<u32>,
    /// 随机种子。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<i64>,
    /// 输出格式约束。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub response_format: Option<ResponseFormat>,
    /// 可用工具。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tools: Option<Vec<Tool>>,
    /// 工具选择策略，字符串或指定函数的对象两种形态。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_choice: Option<ToolChoice>,
    /// 是否允许并行工具调用。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parallel_tool_calls: Option<bool>,
    /// 服务档位。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub service_tier: Option<String>,
    /// 是否允许存储本次输出。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub store: Option<bool>,
    /// 附加元数据。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metadata: Option<Map<String, Value>>,
    /// 输出模态，例如 `["text", "audio"]`。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modalities: Option<Vec<String>>,
    /// 推理强度。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning_effort: Option<String>,
    /// 输出详略程度。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verbosity: Option<String>,
    /// 提示缓存键。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt_cache_key: Option<String>,
    /// 安全标识。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub safety_identifier: Option<String>,
    /// 终端用户标识。官方已标记为 deprecated。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,
    /// 已废弃的函数调用选择，原样保留。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub function_call: Option<Value>,
    /// 音频输出参数，`modalities` 含 `audio` 时必填。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio: Option<AudioParam>,
    /// 已废弃的函数列表。官方建议改用 `tools`。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub functions: Option<Vec<FunctionDefinition>>,
    /// 内容审核配置。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moderation: Option<ModerationConfig>,
    /// 预测输出的静态内容。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prediction: Option<Prediction>,
    /// 提示缓存选项。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt_cache_options: Option<PromptCacheOptions>,
    /// 提示缓存保留策略。官方标记为 deprecated，改用 `prompt_cache_options.ttl`。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt_cache_retention: Option<String>,
    /// 联网搜索选项。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub web_search_options: Option<WebSearchOptions>,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// 音频输出参数。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioParam {
    /// 输出格式：`wav`、`aac`、`mp3`、`flac`、`opus` 或 `pcm16`。
    pub format: String,
    /// 音色：内置名称字符串，或 `{ "id": "voice_xxx" }` 形式的自定义音色对象。
    pub voice: Value,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// 预测输出的静态内容。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Prediction {
    /// 内容类型，当前只有 `content`。
    #[serde(rename = "type")]
    pub kind: String,
    /// 预测内容：字符串或文本片段数组。
    pub content: Content,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// 提示缓存选项。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PromptCacheOptions {
    /// `implicit` 或 `explicit`。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    /// 缓存断点的最短存活时间，当前只有 `30m`。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ttl: Option<String>,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// 内容审核配置。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModerationConfig {
    /// 审核模型。
    pub model: String,
    /// 输入与输出分别使用的策略。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub policy: Option<ModerationPolicy>,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// 审核策略。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModerationPolicy {
    /// 输入内容的策略。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input: Option<ModerationMode>,
    /// 输出内容的策略。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<ModerationMode>,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// 单侧审核策略的模式。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModerationMode {
    /// `score` 或 `block`。
    pub mode: String,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// 联网搜索选项。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WebSearchOptions {
    /// 搜索占用的上下文规模：`low`、`medium` 或 `high`。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub search_context_size: Option<String>,
    /// 用户的大致位置。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_location: Option<WebSearchUserLocation>,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// 搜索用的用户位置。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WebSearchUserLocation {
    /// 位置类型，当前只有 `approximate`。
    #[serde(default, rename = "type", skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// 近似位置。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approximate: Option<WebSearchApproximate>,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// 近似位置。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WebSearchApproximate {
    /// 城市。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub city: Option<String>,
    /// 两位 ISO 国家码。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub country: Option<String>,
    /// 地区。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
    /// IANA 时区。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timezone: Option<String>,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// 流式选项。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StreamOptions {
    /// 最后追加一个只带 `usage` 的事件块。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub include_usage: Option<bool>,
    /// 是否在事件块里加入随机填充。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub include_obfuscation: Option<bool>,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// 停止序列。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Stop {
    /// 单个停止序列。
    One(String),
    /// 多个停止序列。
    Many(Vec<String>),
}

/// 输出格式约束。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResponseFormat {
    /// `text`、`json_object` 或 `json_schema`。
    #[serde(rename = "type")]
    pub kind: String,
    /// 结构化输出的 schema 定义。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub json_schema: Option<Value>,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// 一条会话消息。各角色的字段是并集，缺省字段为 `None`。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Message {
    /// 角色，取值见 `ROLE_*`；规范新增角色不会导致解码失败。
    pub role: String,
    /// 消息内容。字符串与片段数组两种形态，assistant 可以没有内容。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<Content>,
    /// 参与者的名字。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// assistant 发起的工具调用。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_calls: Option<Vec<ToolCall>>,
    /// tool 消息对应的调用 id。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
    /// 已废弃的函数调用，原样保留。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub function_call: Option<Value>,
    /// 模型拒答的说明。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refusal: Option<String>,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// 消息内容。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Content {
    /// 纯文本。
    Text(String),
    /// 内容片段数组。
    Parts(Vec<ContentPart>),
}

/// 一个内容片段。用宽容结构体而不是按 `type` 分派的枚举，
/// 规范新增片段类型时不会因为 tag 不认识而拒绝整条报文。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ContentPart {
    /// 片段类型，取值见 `CONTENT_PART_*`。
    #[serde(rename = "type")]
    pub kind: String,
    /// 文本片段的内容。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// 图像片段。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_url: Option<ImageUrl>,
    /// 音频输入片段。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_audio: Option<InputAudio>,
    /// 文件片段。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<FileData>,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// 图像片段的地址与细节级别。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImageUrl {
    /// 图像 URL 或 base64 data URL。
    pub url: String,
    /// 细节级别：`auto`、`low`、`high` 或 `original`。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// 音频输入片段。base64 数据保持字符串，库不解码。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InputAudio {
    /// base64 编码的音频数据。
    pub data: String,
    /// `wav` 或 `mp3`。
    pub format: String,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// 文件片段。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FileData {
    /// 已上传文件的 id。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_id: Option<String>,
    /// 内联的文件数据。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_data: Option<String>,
    /// 文件名。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filename: Option<String>,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// 一个工具定义。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tool {
    /// 工具类型，当前只有 `function`。
    #[serde(rename = "type")]
    pub kind: String,
    /// 函数定义。
    pub function: FunctionDefinition,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// 函数定义。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FunctionDefinition {
    /// 函数名。
    pub name: String,
    /// 函数说明。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// JSON Schema 形式的参数定义。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parameters: Option<Value>,
    /// 是否要求严格按 schema 输出。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strict: Option<bool>,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// 工具选择策略。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ToolChoice {
    /// `none`、`auto` 或 `required`。
    Mode(String),
    /// 指定某个函数。
    Function(NamedToolChoice),
}

/// 指定函数的工具选择。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NamedToolChoice {
    /// 工具类型，当前只有 `function`。
    #[serde(rename = "type")]
    pub kind: String,
    /// 目标函数。
    pub function: ToolChoiceFunction,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// 工具选择里引用的函数。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolChoiceFunction {
    /// 函数名。
    pub name: String,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// assistant 发起的一次工具调用。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolCall {
    /// 调用 id。
    pub id: String,
    /// 工具类型，当前只有 `function`。
    #[serde(rename = "type")]
    pub kind: String,
    /// 被调用的函数。
    pub function: CalledFunction,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// 被调用的函数及其参数。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CalledFunction {
    /// 函数名。
    pub name: String,
    /// JSON 字符串形式的参数。模型可能生成非法 JSON，库不解析。
    pub arguments: String,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// `/chat/completions` 的非流式响应体。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Response {
    /// 响应 id。
    pub id: String,
    /// 对象类型，通常为 `chat.completion`。
    pub object: String,
    /// 创建时间的 Unix 时间戳（秒）。
    pub created: u64,
    /// 生成响应的模型。
    pub model: String,
    /// 候选结果。
    pub choices: Vec<Choice>,
    /// token 用量。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<Usage>,
    /// 服务档位。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub service_tier: Option<String>,
    /// 后端配置指纹。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system_fingerprint: Option<String>,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// 一个候选结果。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Choice {
    /// 候选序号。
    pub index: u32,
    /// 生成的消息。
    pub message: Message,
    /// 结束原因，取值见 `FINISH_*`。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finish_reason: Option<String>,
    /// logprob 明细，形状复杂且按模型变化，原样保留。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logprobs: Option<Value>,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// token 用量。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Usage {
    /// 提示 token 数。
    pub prompt_tokens: u32,
    /// 生成 token 数。
    pub completion_tokens: u32,
    /// 总 token 数。
    pub total_tokens: u32,
    /// 提示 token 明细。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt_tokens_details: Option<PromptTokensDetails>,
    /// 生成 token 明细。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completion_tokens_details: Option<CompletionTokensDetails>,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// 提示 token 明细。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PromptTokensDetails {
    /// 命中缓存的 token 数。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cached_tokens: Option<u32>,
    /// 写入缓存的 token 数。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_write_tokens: Option<u32>,
    /// 音频 token 数。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio_tokens: Option<u32>,
    /// 图像 token 数。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_tokens: Option<u32>,
    /// 文本 token 数。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_tokens: Option<u32>,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// 生成 token 明细。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompletionTokensDetails {
    /// 推理 token 数。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning_tokens: Option<u32>,
    /// 音频 token 数。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio_tokens: Option<u32>,
    /// 文本 token 数。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_tokens: Option<u32>,
    /// 预测输出中被采用的 token 数。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accepted_prediction_tokens: Option<u32>,
    /// 预测输出中未被采用的 token 数。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rejected_prediction_tokens: Option<u32>,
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
