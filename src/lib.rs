#![forbid(unsafe_code)]
#![deny(missing_docs)]

//! Wire-protocol codecs for LLM APIs: bytes in, typed messages out.
//!
//! The crate decodes and encodes the wire formats of AI model APIs with one set of
//! protocol-native types shared by clients and servers. Each protocol keeps its own
//! types and semantics inside its own module.
//!
//! The byte layer is the whole crate. Transport, routing, retries, metering, and
//! session state belong to the caller; canonical models and cross-protocol conversion
//! live in the consumer.
//!
//! Strict protocol types define conformance. [`observe`] is a separate path for retaining
//! bytes and reading modeled fields when a complete message cannot decode. Its results do
//! not enter protocol encoders.
//!
//! Dependencies flow one way: protocol modules use the crate-level error type, and
//! protocol modules stay independent of each other.

pub mod error;
pub mod frame;
mod model_macro;
pub mod observe;
pub mod protocols;
pub mod sse;

pub use crate::error::{Error, Result};
