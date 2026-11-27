//! Fixture-driven tests for `openai_images`.
//!
//! Every `fixtures/*.synthetic.json` file is a **sample built from the official
//! documentation**, not captured traffic. Field sources are listed in the module
//! documentation of `crate::protocols::openai_images`. Replace each file once a real
//! response is available and drop the `.synthetic` suffix from the name.

mod error_body;
mod request;
mod response;
mod stream;
