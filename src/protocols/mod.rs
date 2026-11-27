//! Protocol modules.
//!
//! Each protocol owns one directory and is self-contained inside it: types, validation,
//! fixtures, and tests. Protocol modules do not reference each other;
//! `tests/module_isolation.rs` scans `src/protocols/*/` and fails on
//! `protocols::<another protocol>`.
//!
//! The shared layer (`sse` / `frame` / `body`) is introduced once a second consumer
//! needs it; see `docs/design/architecture.md`.

pub mod chat_completions;
pub mod openai_images;
pub mod responses;
