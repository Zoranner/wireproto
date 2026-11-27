//! Decoding, encoding, and validation of the `/images/generations` request.

use serde_json::{Map, Value, json};

use crate::Error;
use crate::protocols::openai_images::{
    GENERATIONS_PATH, GenerationRequest, QUALITY_HIGH, RESPONSE_FORMAT_B64_JSON, SIZE_1024X1024,
    STYLE_VIVID, validate,
};

const FULL: &str = include_str!("fixtures/generation_request.synthetic.json");
const MINIMAL: &str = include_str!("fixtures/generation_request_minimal.synthetic.json");

fn minimal_request() -> GenerationRequest {
    GenerationRequest {
        prompt: "a cat".to_owned(),
        model: None,
        n: None,
        size: None,
        quality: None,
        style: None,
        response_format: None,
        user: None,
        stream: None,
        partial_images: None,
        background: None,
        complexity: None,
        frame_count: None,
        frame_duration_ms: None,
        moderation: None,
        output_compression: None,
        output_format: None,
        safety_identifier: None,
        svg: None,
        extra: Map::new(),
    }
}

fn encode_to_value(request: &GenerationRequest) -> Value {
    let encoded = request.to_vec().expect("request encodes");
    serde_json::from_slice(&encoded).expect("encoded request is valid json")
}

#[test]
fn path_constant_matches_documented_endpoint() {
    assert_eq!(GENERATIONS_PATH, "/images/generations");
}

#[test]
fn decodes_typed_fields() {
    let request = GenerationRequest::from_slice(FULL.as_bytes()).expect("fixture decodes");

    assert_eq!(
        request.prompt,
        "a red fox sleeping in fresh snow, watercolor"
    );
    assert_eq!(request.model.as_deref(), Some("gpt-image-2"));
    assert_eq!(request.n, Some(2));
    assert_eq!(request.size.as_deref(), Some(SIZE_1024X1024));
    assert_eq!(request.quality.as_deref(), Some(QUALITY_HIGH));
    assert_eq!(request.style.as_deref(), Some(STYLE_VIVID));
    assert_eq!(
        request.response_format.as_deref(),
        Some(RESPONSE_FORMAT_B64_JSON)
    );
    assert_eq!(request.user.as_deref(), Some("user-42"));
    assert_eq!(request.stream, Some(true));
    assert_eq!(request.partial_images, Some(1));
    assert_eq!(request.background.as_deref(), Some("opaque"));
    assert_eq!(request.complexity.as_deref(), Some("medium"));
    assert_eq!(request.output_compression, Some(80));
    assert_eq!(request.output_format.as_deref(), Some("png"));
    assert_eq!(request.safety_identifier.as_deref(), Some("user-hash"));
}

#[test]
fn keeps_unknown_fields() {
    let request = GenerationRequest::from_slice(FULL.as_bytes()).expect("fixture decodes");

    assert_eq!(
        request.extra.get("x_trace").and_then(Value::as_str),
        Some("fixture")
    );
}

#[test]
fn round_trip_preserves_request() {
    let request = GenerationRequest::from_slice(FULL.as_bytes()).expect("fixture decodes");
    let encoded = request.to_vec().expect("request encodes");
    let decoded = GenerationRequest::from_slice(&encoded).expect("encoded request decodes");
    let original = serde_json::from_str::<Value>(FULL).expect("fixture is valid json");
    let re_encoded =
        serde_json::from_slice::<Value>(&encoded).expect("encoded request is valid json");

    assert_eq!(decoded, request);
    assert_eq!(re_encoded, original);
}

#[test]
fn missing_prompt_is_json_error() {
    let error = GenerationRequest::from_slice(br#"{"model":"gpt-image-2"}"#)
        .expect_err("prompt is required");

    assert!(matches!(error, Error::Json(_)));
}

#[test]
fn non_object_body_is_json_error() {
    let error = GenerationRequest::from_slice(b"[]").expect_err("array is not a request");

    assert!(matches!(error, Error::Json(_)));
}

#[test]
fn invalid_utf8_is_json_error() {
    let error = GenerationRequest::from_slice(&[0xff, 0xfe]).expect_err("bytes are not utf-8");

    assert!(matches!(error, Error::Json(_)));
}

#[test]
fn absent_optional_fields_are_not_encoded() {
    let request = GenerationRequest::from_slice(MINIMAL.as_bytes()).expect("fixture decodes");

    assert_eq!(encode_to_value(&request), json!({"prompt": "a cat"}));
}

#[test]
fn explicit_null_collapses_to_absent() {
    let request = GenerationRequest::from_slice(br#"{"prompt":"a cat","model":null}"#)
        .expect("null decodes to none");

    assert_eq!(request.model, None);
    assert_eq!(encode_to_value(&request), json!({"prompt": "a cat"}));
}

#[test]
fn unknown_value_of_typed_field_survives() {
    let request = GenerationRequest::from_slice(br#"{"prompt":"a cat","quality":"ultra"}"#)
        .expect("unknown value decodes as string");

    assert_eq!(request.quality.as_deref(), Some("ultra"));
    assert_eq!(encode_to_value(&request)["quality"], json!("ultra"));
}

#[test]
fn validate_accepts_non_empty_prompt() {
    validate(&minimal_request()).expect("non-empty prompt is valid");
}

#[test]
fn validate_rejects_empty_prompt() {
    let mut request = minimal_request();
    request.prompt = String::new();
    let error = validate(&request).expect_err("empty prompt is invalid");

    assert!(matches!(
        error,
        Error::Validation {
            field: "prompt",
            ..
        }
    ));
}

#[test]
fn validate_rejects_whitespace_only_prompt() {
    let mut request = minimal_request();
    request.prompt = " \n\t ".to_owned();

    assert!(validate(&request).is_err());
}
