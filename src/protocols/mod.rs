//! 协议模块集合。
//!
//! 每个协议一个子目录，子目录内自包含：类型、校验、fixture 与测试。
//! 协议之间禁止互相引用，`tests/module_isolation.rs` 会扫描
//! `src/protocols/*/`，发现 `protocols::<另一个协议>` 即失败。
//!
//! 共享层（`sse` / `frame` / `body`）只在出现第二个消费方时才引入，
//! 见 `docs/design/architecture.md`。

pub mod chat_completions;
pub mod openai_images;
pub mod responses;
