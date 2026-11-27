//! Decoding and encoding of the OpenAI error body.

use serde_json::{Value, json};

use crate::Error;
use crate::protocols::openai_images::ErrorBody;

const FULL: &str = include_str!("fixtures/generation_error_body.synthetic.json");

#[test]
fn decodes_all_four_fields() {
    let body = ErrorBody::from_slice(FULL.as_bytes()).expect("fixture decodes");

    assert_eq!(
        body.error.message.as_deref(),
        Some("Billing hard limit has been reached")
    );
    assert_eq!(body.error.kind.as_deref(), Some("insufficient_quota"));
    assert_eq!(body.error.param.as_deref(), Some("n"));
    assert_eq!(body.error.code.as_deref(), Some("insufficient_quota"));
}

#[test]
fn keeps_unknown_fields() {
    let body = ErrorBody::from_slice(FULL.as_bytes()).expect("fixture decodes");
    let misalignment = body
        .error
        .extra
        .get("misalignment")
        .and_then(Value::as_object)
        .expect("misalignment is preserved");

    assert_eq!(
        misalignment.get("error_type").and_then(Value::as_str),
        Some("potentially_unintended_data_transfer")
    );
}

#[test]
fn round_trip_preserves_error_body() {
    let body = ErrorBody::from_slice(FULL.as_bytes()).expect("fixture decodes");
    let encoded = body.to_vec().expect("error body encodes");
    let decoded = ErrorBody::from_slice(&encoded).expect("encoded error body decodes");
    let original = serde_json::from_str::<Value>(FULL).expect("fixture is valid json");
    let re_encoded =
        serde_json::from_slice::<Value>(&encoded).expect("encoded error body is valid json");

    assert_eq!(decoded, body);
    assert_eq!(re_encoded, original);
}

#[test]
fn tolerates_missing_fields() {
    let body = ErrorBody::from_slice(br#"{"error":{"message":"boom"}}"#)
        .expect("partial error body decodes");
    let encoded = body.to_vec().expect("error body encodes");

    assert_eq!(body.error.message.as_deref(), Some("boom"));
    assert_eq!(body.error.kind, None);
    assert_eq!(body.error.param, None);
    assert_eq!(body.error.code, None);
    assert_eq!(
        serde_json::from_slice::<Value>(&encoded).expect("encoded error body is valid json"),
        json!({"error": {"message": "boom"}})
    );
}

#[test]
fn missing_error_envelope_is_json_error() {
    let error = ErrorBody::from_slice(b"{}").expect_err("error envelope is required");

    assert!(matches!(error, Error::Json(_)));
}
