//! OpenAI Images 线协议编解码。
//!
//! M0 只覆盖 `POST /images/generations` 的 JSON 请求与 JSON 响应，外加错误体。
//! `/images/edits`、multipart、流式部分图不在这里。
//!
//! 字段以官方 OpenAPI spec 生成的 `openai-python` 类型为准（2026-11-26 读取：
//! `types/image_generate_params.py`、`types/image.py`、`types/images_response.py`、
//! `types/shared/error_object.py`）。`style`、`response_format`、`user` 在官方
//! 定义里已标记为 legacy 或 deprecated，仍然接受，所以保留为字段。
//!
//! # 示例
//!
//! ```
//! use wireproto::protocols::openai_images::{GenerationRequest, validate};
//!
//! let bytes = br#"{"prompt":"a cat sleeping on a keyboard"}"#;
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

/// `size`：由模型自动决定。
pub const SIZE_AUTO: &str = "auto";
/// `size`：1024×1024。
pub const SIZE_1024X1024: &str = "1024x1024";
/// `size`：1536×1024。
pub const SIZE_1536X1024: &str = "1536x1024";
/// `size`：1024×1536。
pub const SIZE_1024X1536: &str = "1024x1536";

/// `quality`：由模型自动决定。
pub const QUALITY_AUTO: &str = "auto";
/// `quality`：low。
pub const QUALITY_LOW: &str = "low";
/// `quality`：medium。
pub const QUALITY_MEDIUM: &str = "medium";
/// `quality`：high。
pub const QUALITY_HIGH: &str = "high";
/// `quality`：xhigh，只有部分 GPT Image 模型支持。
pub const QUALITY_XHIGH: &str = "xhigh";
/// `quality`：max，只有部分 GPT Image 模型支持。
pub const QUALITY_MAX: &str = "max";

/// `style`：vivid。官方标记为 legacy，只有已退役的 DALL·E 使用。
pub const STYLE_VIVID: &str = "vivid";
/// `style`：natural。官方标记为 legacy，只有已退役的 DALL·E 使用。
pub const STYLE_NATURAL: &str = "natural";

/// `response_format`：url。官方标记为 legacy，GPT Image 模型忽略。
pub const RESPONSE_FORMAT_URL: &str = "url";
/// `response_format`：b64_json。官方标记为 legacy，GPT Image 模型始终返回 base64。
pub const RESPONSE_FORMAT_B64_JSON: &str = "b64_json";

/// `/images/generations` 的请求体。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GenerationRequest {
    /// 期望图像的文字描述，官方上限 32000 字符（M0 不校验长度）。
    pub prompt: String,
    /// 模型名。本库不维护模型目录，调用方自行决定。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// 生成张数。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub n: Option<u32>,
    /// 尺寸，取值见 `SIZE_*`；新模型也接受 `宽x高` 形式，所以保持字符串。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<String>,
    /// 质量，取值见 `QUALITY_*`。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quality: Option<String>,
    /// 风格，取值见 `STYLE_*`。官方标记为 legacy。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<String>,
    /// 返回形式，取值见 `RESPONSE_FORMAT_*`。官方标记为 legacy。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub response_format: Option<String>,
    /// 终端用户标识。官方标记为 deprecated，被 `safety_identifier` 取代。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,
    /// 是否返回事件流。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stream: Option<bool>,
    /// 流式返回的中间图数量，官方取值 0..=3。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub partial_images: Option<u32>,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// `/images/generations` 的响应体。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GenerationResponse {
    /// 生成时间的 Unix 时间戳（秒）。
    pub created: u64,
    /// 生成的图像。官方定义为可选，缺省时本库不拒绝整条报文。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<Vec<ImageData>>,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// 单张生成结果。`url` 与 `b64_json` 按模型和 `response_format` 二选一。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImageData {
    /// 图像地址。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// base64 编码的图像数据。本库不解码。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub b64_json: Option<String>,
    /// 模型改写后的提示词。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revised_prompt: Option<String>,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// OpenAI 风格的错误响应体。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ErrorBody {
    /// 错误详情。
    pub error: ErrorDetail,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// 错误详情。四个字段都用 `Option`：错误体来自各类上游和网关，
/// 缺字段时先收下，由调用方判断怎么处理。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ErrorDetail {
    /// 人读的错误描述。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// 错误类别。
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// 相关参数名。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub param: Option<String>,
    /// 机器可读的错误码。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// 未建模的字段，原样保留。
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

macro_rules! codec_methods {
    ($type:ty) => {
        impl $type {
            /// 从字节解码。只保证结构正确，规范约束交给 `validate()`。
            pub fn from_slice(bytes: &[u8]) -> Result<Self> {
                serde_json::from_slice(bytes).map_err(Error::Json)
            }

            /// 编码成字节。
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
