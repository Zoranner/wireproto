//! Request decoding, encoding, and validation.

use serde_json::{Map, Value};

use crate::Error;
use crate::protocols::chat_completions::{
    Content, RESPONSE_FORMAT_JSON_SCHEMA, Request, Stop, TOOL_CHOICE_AUTO, ToolChoice, validate,
};

const FULL: &str = include_str!("fixtures/completion_request.synthetic.json");

fn minimal_request() -> Request {
    Request {
        model: "gpt-5.4".to_owned(),
        messages: Vec::new(),
        stream: None,
        stream_options: None,
        temperature: None,
        top_p: None,
        n: None,
        stop: None,
        max_tokens: None,
        max_completion_tokens: None,
        presence_penalty: None,
        frequency_penalty: None,
        logit_bias: None,
        logprobs: None,
        top_logprobs: None,
        seed: None,
        response_format: None,
        tools: None,
        tool_choice: None,
        parallel_tool_calls: None,
        service_tier: None,
        store: None,
        metadata: None,
        modalities: None,
        reasoning_effort: None,
        verbosity: None,
        prompt_cache_key: None,
        safety_identifier: None,
        user: None,
        function_call: None,
        audio: None,
        functions: None,
        moderation: None,
        prediction: None,
        prompt_cache_options: None,
        prompt_cache_retention: None,
        web_search_options: None,
        extra: Map::new(),
    }
}

fn user_message(content: &str) -> crate::protocols::chat_completions::Message {
    crate::protocols::chat_completions::Message {
        role: "user".to_owned(),
        content: Some(Content::Text(content.to_owned())),
        name: None,
        tool_calls: None,
        tool_call_id: None,
        function_call: None,
        refusal: None,
        extra: Map::new(),
    }
}

#[test]
fn decodes_typed_fields() {
    let request = Request::from_slice(FULL.as_bytes()).expect("fixture decodes");

    assert_eq!(request.model, "gpt-5.4");
    assert_eq!(request.messages.len(), 4);
    assert_eq!(request.temperature, Some(0.2));
    assert_eq!(request.top_p, Some(0.9));
    assert_eq!(request.n, Some(1));
    assert_eq!(request.max_completion_tokens, Some(512));
    assert_eq!(request.seed, Some(7));
    assert_eq!(request.stream, Some(true));
    assert!(request.tool_choice.as_ref().is_some_and(|choice| matches!(
        choice,
        ToolChoice::Function(named) if named.function.name == "lookup"
    )));
    assert_eq!(
        request
            .response_format
            .as_ref()
            .map(|format| format.kind.as_str()),
        Some(RESPONSE_FORMAT_JSON_SCHEMA)
    );
    assert_eq!(
        request.audio.as_ref().map(|audio| audio.format.as_str()),
        Some("wav")
    );
    let functions = request.functions.as_ref().expect("functions present");
    assert_eq!(functions[0].name, "legacy_lookup");
    assert!(functions[0].parameters.is_some());
    assert_eq!(
        request
            .prediction
            .as_ref()
            .map(|prediction| &prediction.content),
        Some(&Content::Text("The quick brown fox".to_owned()))
    );
    assert_eq!(
        request
            .moderation
            .as_ref()
            .and_then(|moderation| moderation.policy.as_ref())
            .and_then(|policy| policy.output.as_ref())
            .map(|mode| mode.mode.as_str()),
        Some("block")
    );
    assert_eq!(
        request
            .prompt_cache_options
            .as_ref()
            .and_then(|options| options.mode.as_deref()),
        Some("explicit")
    );
    assert_eq!(request.prompt_cache_retention.as_deref(), Some("24h"));
    assert_eq!(
        request
            .web_search_options
            .as_ref()
            .and_then(|options| options.user_location.as_ref())
            .and_then(|location| location.approximate.as_ref())
            .and_then(|approximate| approximate.city.as_deref()),
        Some("San Francisco")
    );
}

#[test]
fn decodes_content_parts_and_tool_messages() {
    let request = Request::from_slice(FULL.as_bytes()).expect("fixture decodes");

    assert_eq!(
        request.messages[0].content,
        Some(Content::Text("You are terse.".to_owned()))
    );
    match request.messages[1].content.as_ref().expect("parts present") {
        Content::Parts(parts) => {
            assert_eq!(parts.len(), 2);
            assert_eq!(parts[0].text.as_deref(), Some("What is in this image?"));
            let image = parts[1].image_url.as_ref().expect("image part");
            assert_eq!(image.detail.as_deref(), Some("high"));
        }
        Content::Text(_) => panic!("expected parts"),
    }
    let tool_calls = request.messages[2]
        .tool_calls
        .as_ref()
        .expect("assistant tool calls");
    assert_eq!(tool_calls[0].function.name, "lookup");
    assert_eq!(request.messages[3].tool_call_id.as_deref(), Some("call_1"));
}

#[test]
fn keeps_unknown_fields_at_every_level() {
    let request = Request::from_slice(FULL.as_bytes()).expect("fixture decodes");

    assert_eq!(
        request
            .extra
            .get("reasoning_content")
            .and_then(Value::as_str),
        Some("vendor extension")
    );
    assert_eq!(
        request.messages[1]
            .extra
            .get("priority")
            .and_then(Value::as_u64),
        Some(1)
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
fn decodes_single_string_stop() {
    let request = Request::from_slice(
        br#"{"model":"gpt-5.4","messages":[{"role":"user","content":"hi"}],"stop":"END"}"#,
    )
    .expect("request decodes");

    assert_eq!(request.stop, Some(Stop::One("END".to_owned())));
}

#[test]
fn decodes_string_tool_choice() {
    let request = Request::from_slice(
        br#"{"model":"gpt-5.4","messages":[{"role":"user","content":"hi"}],"tool_choice":"auto"}"#,
    )
    .expect("request decodes");

    assert_eq!(
        request.tool_choice,
        Some(ToolChoice::Mode(TOOL_CHOICE_AUTO.to_owned()))
    );
}

#[test]
fn missing_model_is_json_error() {
    let error = Request::from_slice(br#"{"messages":[]}"#).expect_err("model is required");

    assert!(matches!(error, Error::Json(_)));
}

#[test]
fn missing_messages_is_json_error() {
    let error = Request::from_slice(br#"{"model":"gpt-5.4"}"#).expect_err("messages are required");

    assert!(matches!(error, Error::Json(_)));
}

#[test]
fn validate_accepts_well_formed_request() {
    let mut request = minimal_request();
    request.messages.push(user_message("hi"));

    validate(&request).expect("request is valid");
}

#[test]
fn validate_rejects_empty_model() {
    let mut request = minimal_request();
    request.model = "  ".to_owned();
    request.messages.push(user_message("hi"));
    let error = validate(&request).expect_err("empty model is invalid");

    assert!(matches!(error, Error::Validation { field: "model", .. }));
}

#[test]
fn validate_rejects_empty_messages() {
    let error = validate(&minimal_request()).expect_err("empty messages is invalid");

    assert!(matches!(
        error,
        Error::Validation {
            field: "messages",
            ..
        }
    ));
}
