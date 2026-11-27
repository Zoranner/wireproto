//! Fixture-driven tests for `chat_completions`.
//!
//! Every `fixtures/*.synthetic.*` file is a **sample built from the official
//! documentation**, not captured traffic. Field sources are listed in the module
//! documentation of `crate::protocols::chat_completions`.

mod error_body;
mod request;
mod response;
mod stream;
