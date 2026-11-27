//! Error body decoding and encoding.

use serde_json::{Value, json};

use crate::Error;
use crate::protocols::chat_completions::ErrorBody;

const FULL: &str = include_str!("fixtures/completion_error_body.synthetic.json");

#[test]
fn decodes_all_four_fields() {
    let body = ErrorBody::from_slice(FULL.as_bytes()).expect("fixture decodes");

    assert_eq!(
        body.error.message.as_deref(),
        Some("Rate limit reached for requests")
    );
    assert_eq!(body.error.kind.as_deref(), Some("requests"));
    assert_eq!(body.error.param.as_deref(), Some("model"));
    assert_eq!(body.error.code.as_deref(), Some("rate_limit_exceeded"));
}

#[test]
fn tolerates_missing_fields() {
    let body =
        ErrorBody::from_slice(br#"{"error":{"message":"boom"}}"#).expect("partial body decodes");
    let encoded = body.to_vec().expect("error body encodes");

    assert_eq!(body.error.kind, None);
    assert_eq!(
        serde_json::from_slice::<Value>(&encoded).expect("encoded body is valid json"),
        json!({"error": {"message": "boom"}})
    );
}

#[test]
fn round_trip_preserves_error_body() {
    let body = ErrorBody::from_slice(FULL.as_bytes()).expect("fixture decodes");
    let encoded = body.to_vec().expect("error body encodes");
    let decoded = ErrorBody::from_slice(&encoded).expect("encoded body decodes");
    let original = serde_json::from_str::<Value>(FULL).expect("fixture is valid json");
    let re_encoded = serde_json::from_slice::<Value>(&encoded).expect("encoded body is valid json");

    assert_eq!(decoded, body);
    assert_eq!(re_encoded, original);
}

#[test]
fn missing_error_envelope_is_json_error() {
    let error = ErrorBody::from_slice(b"{}").expect_err("error envelope is required");

    assert!(matches!(error, Error::Json(_)));
}
