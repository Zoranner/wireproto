//! `chat_completions` 的 fixture 驱动测试。
//!
//! `fixtures/*.synthetic.*` 全部是**按官方文档构造的样例**，不是真实抓包。
//! 字段来源见 `crate::protocols::chat_completions` 的模块文档。

mod error_body;
mod request;
mod response;
mod stream;
