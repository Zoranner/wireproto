//! codec 级错误。
//!
//! 只覆盖结构与规范两层：JSON 编解码失败、规范约束未通过。
//! 传输错误（连接、超时、HTTP 状态）不在这里，那属于调用方的网络层。

use std::fmt;

/// codec 级错误。
#[derive(Debug)]
pub enum Error {
    /// JSON 解码或编码失败，包括缺字段、类型不符和非 UTF-8 字节。
    Json(serde_json::Error),
    /// 规范约束未通过，由协议模块的 `validate()` 返回。
    Validation {
        /// 未通过检查的字段名。
        field: &'static str,
        /// 具体的约束说明。
        message: &'static str,
    },
    /// 流式文本不是合法 UTF-8。
    Utf8(std::str::Utf8Error),
}

/// 本 crate 的 `Result` 别名。
pub type Result<T> = core::result::Result<T, Error>;

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(error) => write!(formatter, "json codec error: {error}"),
            Self::Validation { field, message } => {
                write!(formatter, "validation failed for `{field}`: {message}")
            }
            Self::Utf8(error) => write!(formatter, "utf-8 decoding error: {error}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Json(error) => Some(error),
            Self::Validation { .. } | Self::Utf8(_) => None,
        }
    }
}

impl From<serde_json::Error> for Error {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}
