//! Request decoding, encoding, and validation.

use serde_json::Value;

use crate::Error;
use crate::protocols::responses::{Input, InputContent, Request, validate};

const FULL: &str = include_str!("fixtures/response_request.synthetic.json");

#[test]
fn decodes_typed_fields() {
    let request = Request::from_slice(FULL.as_bytes()).expect("fixture decodes");

    assert_eq!(request.model, "gpt-5.4");
    assert_eq!(request.instructions.as_deref(), Some("be terse"));
    assert_eq!(request.max_output_tokens, Some(256));
    assert_eq!(request.temperature, Some(0.3));
    assert_eq!(request.stream, Some(true));
    assert_eq!(request.previous_response_id.as_deref(), Some("resp_0"));
    assert_eq!(request.truncation.as_deref(), Some("auto"));
    assert_eq!(request.background, Some(false));
    let tools = request.tools.as_ref().expect("tools present");
    assert_eq!(tools.len(), 1);
    assert_eq!(tools[0].kind, "function");
    assert_eq!(tools[0].name.as_deref(), Some("lookup"));
    assert!(tools[0].parameters.is_some());
}

#[test]
fn decodes_input_items_and_parts() {
    let request = Request::from_slice(FULL.as_bytes()).expect("fixture decodes");
    let items = match &request.input {
        Input::Items(items) => items,
        Input::Text(_) => panic!("expected items"),
    };

    assert_eq!(items.len(), 2);
    match items[0].content.as_ref().expect("content present") {
        InputContent::Parts(parts) => {
            assert_eq!(parts[0].kind, "input_text");
            assert_eq!(parts[0].text.as_deref(), Some("hello"));
        }
        InputContent::Text(_) => panic!("expected parts"),
    }
    assert_eq!(items[1].kind.as_deref(), Some("function_call_output"));
    assert_eq!(items[1].call_id.as_deref(), Some("call_1"));
}

#[test]
fn decodes_plain_text_input() {
    let request =
        Request::from_slice(br#"{"model":"gpt-5.4","input":"hello"}"#).expect("request decodes");

    assert_eq!(request.input, Input::Text("hello".to_owned()));
}

#[test]
fn keeps_unknown_fields() {
    let request = Request::from_slice(FULL.as_bytes()).expect("fixture decodes");

    assert_eq!(
        request
            .extra
            .get("prompt_cache_key")
            .and_then(Value::as_str),
        Some("cache-1")
    );
}

#[test]
fn round_trip_preserves_request() {
    let request = Request::from_slice(FULL.as_bytes()).expect("fixture decodes");
    let encoded = request.to_vec().expect("request encodes");
    let decoded = Request::from_slice(&encoded).expect("encoded request decodes");
    let original = serde_json::from_str::<Value>(FULL).expect("fixture is valid json");
    let re_encoded =
        serde_json::from_slice::<Value>(&encoded).expect("encoded request is valid json");

    assert_eq!(decoded, request);
    assert_eq!(re_encoded, original);
}

#[test]
fn missing_input_is_json_error() {
    let error = Request::from_slice(br#"{"model":"gpt-5.4"}"#).expect_err("input is required");

    assert!(matches!(error, Error::Json(_)));
}

#[test]
fn validate_rejects_empty_input() {
    let request =
        Request::from_slice(br#"{"model":"gpt-5.4","input":[]}"#).expect("request decodes");
    let error = validate(&request).expect_err("empty input is invalid");

    assert!(matches!(error, Error::Validation { field: "input", .. }));
}

#[test]
fn validate_rejects_empty_model() {
    let request = Request::from_slice(br#"{"model":" ","input":"hi"}"#).expect("request decodes");
    let error = validate(&request).expect_err("empty model is invalid");

    assert!(matches!(error, Error::Validation { field: "model", .. }));
}
