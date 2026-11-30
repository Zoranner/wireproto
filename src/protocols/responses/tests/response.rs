//! Response decoding and encoding.

use serde_json::{Value, json};

use crate::Error;
use crate::protocols::responses::{
    ITEM_FUNCTION_CALL, ITEM_MESSAGE, ITEM_REASONING, Instructions, Response,
};

const FULL: &str = include_str!("fixtures/response_body.synthetic.json");

#[test]
fn decodes_output_items() {
    let response = Response::from_slice(FULL.as_bytes()).expect("fixture decodes");

    assert_eq!(response.id, "resp_1");
    assert_eq!(response.status.as_deref(), Some("completed"));
    assert_eq!(response.output.len(), 3);
    assert_eq!(response.output[0].kind, ITEM_REASONING);
    assert_eq!(
        response.output[0]
            .summary
            .as_ref()
            .and_then(|summary| summary.first())
            .map(|text| text.text.as_str()),
        Some("Need a lookup.")
    );
    assert_eq!(response.output[1].kind, ITEM_MESSAGE);
    assert_eq!(
        response.output[1]
            .content
            .as_ref()
            .and_then(|content| content.first())
            .and_then(|part| part.text.as_deref()),
        Some("It is a cat.")
    );
    assert_eq!(response.output[2].kind, ITEM_FUNCTION_CALL);
    assert_eq!(
        response.output[2].arguments.as_deref(),
        Some("{\"q\":\"cat\"}")
    );
}

#[test]
fn decodes_text_instructions() {
    let response = Response::from_slice(FULL.as_bytes()).expect("fixture decodes");

    assert_eq!(
        response.instructions,
        Some(Instructions::Text("be terse".to_owned()))
    );
}

#[test]
fn decodes_item_instructions() {
    let mut value: Value = serde_json::from_str(FULL).expect("fixture is valid json");
    value["instructions"] = json!([{"role": "user", "content": "hi"}]);
    let bytes = serde_json::to_vec(&value).expect("response encodes");
    let response = Response::from_slice(&bytes).expect("response decodes");

    match response.instructions {
        Some(Instructions::Items(items)) => {
            assert_eq!(items.len(), 1);
            assert_eq!(items[0].role.as_deref(), Some("user"));
        }
        other => panic!("expected item instructions, got {other:?}"),
    }
}

#[test]
fn decodes_usage_details() {
    let response = Response::from_slice(FULL.as_bytes()).expect("fixture decodes");
    let usage = response.usage.as_ref().expect("usage present");

    assert_eq!(usage.total_tokens, Some(30));
    assert_eq!(
        usage
            .input_tokens_details
            .as_ref()
            .and_then(|details| details.cached_tokens),
        Some(5)
    );
    assert_eq!(
        usage
            .output_tokens_details
            .as_ref()
            .and_then(|details| details.reasoning_tokens),
        Some(3)
    );
}

#[test]
fn keeps_unknown_fields() {
    let response = Response::from_slice(FULL.as_bytes()).expect("fixture decodes");

    assert_eq!(
        response.extra.get("x_trace").and_then(Value::as_str),
        Some("fixture")
    );
    assert_eq!(response.store, Some(false));
}

#[test]
fn round_trip_preserves_response() {
    let response = Response::from_slice(FULL.as_bytes()).expect("fixture decodes");
    let encoded = response.to_vec().expect("response encodes");
    let decoded = Response::from_slice(&encoded).expect("encoded response decodes");
    let original = serde_json::from_str::<Value>(FULL).expect("fixture is valid json");
    let re_encoded =
        serde_json::from_slice::<Value>(&encoded).expect("encoded response is valid json");

    assert_eq!(decoded, response);
    assert_eq!(re_encoded, original);
}

#[test]
fn missing_output_is_json_error() {
    let error = Response::from_slice(
        br#"{"id":"resp","object":"response","created_at":1,"status":"completed","model":"m","parallel_tool_calls":false,"tool_choice":"auto","tools":[]}"#,
    )
    .expect_err("output is required");

    assert!(matches!(error, Error::Json(_)));
}

#[test]
fn status_may_be_absent() {
    let response = Response::from_slice(
        br#"{"id":"resp","object":"response","created_at":1,"model":"m","parallel_tool_calls":false,"tool_choice":"auto","tools":[],"output":[]}"#,
    )
    .expect("status is optional");

    assert!(response.status.is_none());
}

#[test]
fn rejects_missing_response_tool_fields() {
    for field in ["parallel_tool_calls", "tool_choice", "tools"] {
        let mut value: Value = serde_json::from_str(FULL).expect("fixture is valid json");
        value
            .as_object_mut()
            .expect("fixture is an object")
            .remove(field);
        let bytes = serde_json::to_vec(&value).expect("response encodes");
        let error = Response::from_slice(&bytes).expect_err("required response field is enforced");

        assert!(
            matches!(error, Error::Json(_)),
            "missing {field} is a JSON error"
        );
    }
}
