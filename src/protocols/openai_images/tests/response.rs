//! Decoding and encoding of the `/images/generations` response.

use serde_json::{Value, json};

use crate::Error;
use crate::protocols::openai_images::GenerationResponse;

const FULL: &str = include_str!("fixtures/generation_response.synthetic.json");

#[test]
fn decodes_data_items() {
    let response = GenerationResponse::from_slice(FULL.as_bytes()).expect("fixture decodes");
    let data = response.data.as_ref().expect("data is present");

    assert_eq!(response.created, 1_795_737_600);
    assert_eq!(data.len(), 2);
    assert_eq!(
        data[0].revised_prompt.as_deref(),
        Some("A red fox sleeping in fresh snow, watercolor illustration")
    );
    assert!(
        data[0]
            .b64_json
            .as_deref()
            .is_some_and(|value| !value.is_empty())
    );
    assert_eq!(data[0].url, None);
    assert_eq!(
        data[1].url.as_deref(),
        Some("https://example.invalid/generated/2.png")
    );
    assert_eq!(data[1].b64_json, None);
}

#[test]
fn keeps_unknown_fields_at_both_levels() {
    let response = GenerationResponse::from_slice(FULL.as_bytes()).expect("fixture decodes");
    let data = response.data.as_ref().expect("data is present");

    assert_eq!(
        response.usage.as_ref().map(|usage| usage.total_tokens),
        Some(4172)
    );
    assert_eq!(response.background.as_deref(), Some("opaque"));
    assert_eq!(
        data[0].extra.get("x_trace").and_then(Value::as_str),
        Some("fixture")
    );
}

#[test]
fn round_trip_preserves_response() {
    let response = GenerationResponse::from_slice(FULL.as_bytes()).expect("fixture decodes");
    let encoded = response.to_vec().expect("response encodes");
    let decoded = GenerationResponse::from_slice(&encoded).expect("encoded response decodes");
    let original = serde_json::from_str::<Value>(FULL).expect("fixture is valid json");
    let re_encoded =
        serde_json::from_slice::<Value>(&encoded).expect("encoded response is valid json");

    assert_eq!(decoded, response);
    assert_eq!(re_encoded, original);
}

#[test]
fn missing_created_is_json_error() {
    let error = GenerationResponse::from_slice(br#"{"data":[]}"#).expect_err("created is required");

    assert!(matches!(error, Error::Json(_)));
}

#[test]
fn data_may_be_absent() {
    let response = GenerationResponse::from_slice(br#"{"created":1}"#).expect("data is optional");
    let encoded = response.to_vec().expect("response encodes");

    assert_eq!(response.data, None);
    assert_eq!(
        serde_json::from_slice::<Value>(&encoded).expect("encoded response is valid json"),
        json!({"created": 1})
    );
}
