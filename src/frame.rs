//! 帧抽象。
//!
//! SSE 只产出文本帧，WebSocket 将来同时需要文本帧和二进制帧，两者共用这个类型。
//! 本模块不解析协议语义，也不做缓冲和分片。

/// 传输层的一帧。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Frame {
    /// 文本帧。
    Text(String),
    /// 二进制帧。
    Binary(Vec<u8>),
}

impl Frame {
    /// 文本内容。二进制帧返回 `None`。
    pub fn as_text(&self) -> Option<&str> {
        match self {
            Self::Text(text) => Some(text),
            Self::Binary(_) => None,
        }
    }
}
