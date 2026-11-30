//! Non-streaming response decoding and encoding.

use serde_json::{Value, json};

use crate::Error;
use crate::protocols::chat_completions::Response;

const FULL: &str = include_str!("fixtures/completion_response.synthetic.json");

#[test]
fn decodes_choice_and_usage() {
    let response = Response::from_slice(FULL.as_bytes()).expect("fixture decodes");

    assert_eq!(response.id, "chatcmpl-1");
    assert_eq!(response.choices.len(), 1);
    let choice = &response.choices[0];
    assert_eq!(
        choice
            .message
            .content
            .as_ref()
            .and_then(|content| match content {
                crate::protocols::chat_completions::Content::Text(text) => Some(text.as_str()),
                crate::protocols::chat_completions::Content::Parts(_) => None,
            }),
        Some("The image shows a cat.")
    );
    assert_eq!(choice.finish_reason.as_deref(), Some("tool_calls"));
    let usage = response.usage.as_ref().expect("usage present");
    assert_eq!(usage.total_tokens, 42);
    assert_eq!(
        usage
            .prompt_tokens_details
            .as_ref()
            .and_then(|details| details.cached_tokens),
        Some(10)
    );
}

#[test]
fn keeps_unknown_fields() {
    let response = Response::from_slice(FULL.as_bytes()).expect("fixture decodes");
    let message = &response.choices[0].message;

    assert!(
        message
            .extra
            .get("annotations")
            .and_then(Value::as_array)
            .is_some_and(|annotations| !annotations.is_empty())
    );
    assert!(response.choices[0].logprobs.is_some());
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
fn unknown_finish_reason_survives() {
    let json = r#"{
        "id": "chatcmpl-2",
        "object": "chat.completion",
        "created": 1,
        "model": "gpt-5.4",
        "choices": [
            {
                "index": 0,
                "message": {"role": "assistant", "content": "done"},
                "finish_reason": "eos"
            }
        ]
    }"#;
    let response = Response::from_slice(json.as_bytes()).expect("response decodes");
    let encoded = serde_json::from_slice::<Value>(&response.to_vec().expect("response encodes"))
        .expect("encoded response is valid json");

    assert_eq!(response.choices[0].finish_reason.as_deref(), Some("eos"));
    assert_eq!(encoded["choices"][0]["finish_reason"], json!("eos"));
}

#[test]
fn missing_created_is_json_error() {
    let error =
        Response::from_slice(br#"{"id":"x","object":"chat.completion","model":"m","choices":[]}"#)
            .expect_err("created is required");

    assert!(matches!(error, Error::Json(_)));
}

#[test]
fn decodes_custom_tool_call() {
    let response = Response::from_slice(
        br#"{
            "id": "chatcmpl-custom",
            "object": "chat.completion",
            "created": 1,
            "model": "gpt-5.4",
            "choices": [{
                "index": 0,
                "message": {
                    "role": "assistant",
                    "content": null,
                    "tool_calls": [{
                        "id": "call_1",
                        "type": "custom",
                        "custom": {"name": "shell", "input": "ls"}
                    }]
                },
                "finish_reason": "tool_calls"
            }]
        }"#,
    )
    .expect("custom tool call decodes");
    let tool_calls = response.choices[0]
        .message
        .tool_calls
        .as_ref()
        .expect("tool calls present");

    assert_eq!(tool_calls[0].kind, "custom");
    assert!(tool_calls[0].function.is_none());
    let custom = tool_calls[0].custom.as_ref().expect("custom tool call");
    assert_eq!(custom.name, "shell");
    assert_eq!(custom.input, "ls");
    let encoded = response.to_vec().expect("response encodes");
    assert_eq!(
        Response::from_slice(&encoded).expect("encoded response decodes"),
        response
    );
}
