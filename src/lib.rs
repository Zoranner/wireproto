//! LLM wire protocol codecs — client and server, no I/O.
//!
//! 面向 AI 模型 API 的线协议编解码库：吃字节、吐字节，不做网络层。
//! 客户端与服务端共用同一套协议原生类型，协议差异留在各自模块里。
//!
//! 它不是 SDK（不发请求、没有默认 `base_url`、不维护厂商能力矩阵），
//! 不是统一抽象层（没有 canonical request/event，不做跨协议转换），
//! 也不是网关（不做路由、重试、计量、会话管理）。
//!
//! 依赖方向只有一条：协议模块依赖 crate 级错误类型，协议模块之间互不引用。

pub mod error;
pub mod frame;
pub mod protocols;
pub mod sse;

pub use crate::error::{Error, Result};
