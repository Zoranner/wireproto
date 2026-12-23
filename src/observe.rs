//! Non-normative observation of wire bytes.
//!
//! Observation preserves bytes and reports what can be read without requiring the
//! whole message to decode as a protocol type. Strict codecs remain the only path
//! that produces values accepted by encoders.

mod capture;
mod diagnostic;
mod json;
pub(crate) mod model;

pub use capture::Captured;
pub use diagnostic::{
    Actual, Category, Completeness, ConstraintStatus, Diagnostic, Expected, LimitKind, Limits,
    Path, Position, Range, Report,
};
pub use json::{Field, FieldState, Observation};
pub(crate) use json::{observe, observe_chunks};
