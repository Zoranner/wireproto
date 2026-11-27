//! Error body decoding and encoding.

use serde_json::Value;

use crate::Error;
use crate::protocols::responses::ErrorBody;

const FULL: &str = include_str!("fixtures/response_error_body.synthetic.json");

#[test]
fn decodes_all_four_fields() {
    let body = ErrorBody::from_slice(FULL.as_bytes()).expect("fixture decodes");

    assert_eq!(
        body.error.message.as_deref(),
        Some("Invalid value for 'input'")
    );
    assert_eq!(body.error.kind.as_deref(), Some("invalid_request_error"));
    assert_eq!(body.error.param.as_deref(), Some("input"));
    assert_eq!(body.error.code.as_deref(), Some("invalid_value"));
}

#[test]
fn round_trip_preserves_error_body() {
    let body = ErrorBody::from_slice(FULL.as_bytes()).expect("fixture decodes");
    let encoded = body.to_vec().expect("error body encodes");
    let original = serde_json::from_str::<Value>(FULL).expect("fixture is valid json");
    let re_encoded = serde_json::from_slice::<Value>(&encoded).expect("encoded body is valid json");

    assert_eq!(re_encoded, original);
}

#[test]
fn missing_error_envelope_is_json_error() {
    let error = ErrorBody::from_slice(b"{}").expect_err("error envelope is required");

    assert!(matches!(error, Error::Json(_)));
}
