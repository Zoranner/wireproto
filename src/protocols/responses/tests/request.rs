//! Request decoding, encoding, and validation.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::Error;
use crate::protocols::responses::{
    Conversation, FunctionCallOutput, Input, InputContent, Request, ToolChoice, ToolChoiceObject,
    validate,
};

const FULL: &str = include_str!("fixtures/response_request.synthetic.json");

#[test]
fn decodes_typed_fields() {
    let request = Request::from_slice(FULL.as_bytes()).expect("fixture decodes");

    assert_eq!(request.model.as_deref(), Some("gpt-5.4"));
    assert_eq!(request.instructions.as_deref(), Some("be terse"));
    assert_eq!(request.max_output_tokens, Some(256));
    assert_eq!(request.temperature, Some(0.3));
    assert_eq!(request.top_logprobs, Some(3));
    assert_eq!(request.stream, Some(true));
    assert_eq!(
        request
            .stream_options
            .as_ref()
            .and_then(|options| options.include_obfuscation),
        Some(false)
    );
    assert_eq!(request.previous_response_id.as_deref(), Some("resp_0"));
    assert_eq!(request.truncation.as_deref(), Some("auto"));
    assert_eq!(request.background, Some(false));
    assert_eq!(request.safety_identifier.as_deref(), Some("user-hash"));
    let tools = request.tools.as_ref().expect("tools present");
    assert_eq!(tools.len(), 1);
    assert_eq!(tools[0].kind, "function");
    assert_eq!(tools[0].name.as_deref(), Some("lookup"));
    assert!(tools[0].parameters.is_some());

    let reasoning = request.reasoning.as_ref().expect("reasoning present");
    assert_eq!(reasoning.effort.as_deref(), Some("low"));

    let text = request.text.as_ref().expect("text present");
    assert_eq!(
        text.format.as_ref().map(|format| format.kind.as_str()),
        Some("text")
    );
    assert_eq!(
        request.tool_choice,
        Some(ToolChoice::Mode("auto".to_owned()))
    );
}

#[test]
fn decodes_input_items_and_parts() {
    let request = Request::from_slice(FULL.as_bytes()).expect("fixture decodes");
    let items = match request.input.as_ref().expect("input present") {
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
    assert_eq!(
        items[1].output,
        Some(FunctionCallOutput::Text("{\"ok\":true}".to_owned()))
    );
}

#[test]
fn decodes_function_call_output_items() {
    let request = Request::from_slice(
        br#"{"input":[{"type":"function_call_output","call_id":"call_1","output":[{"type":"input_text","text":"ok"},{"type":"input_image","image_url":"https://example.invalid/cat.png","detail":"high"},{"type":"input_file","file_url":"https://example.invalid/a.pdf","filename":"a.pdf"}]}]}"#,
    )
    .expect("request decodes");
    let items = match request.input.as_ref().expect("input present") {
        Input::Items(items) => items,
        Input::Text(_) => panic!("expected items"),
    };

    match items[0].output.as_ref().expect("output present") {
        FunctionCallOutput::Items(parts) => {
            assert_eq!(parts.len(), 3);
            assert_eq!(parts[0].kind, "input_text");
            assert_eq!(parts[0].text.as_deref(), Some("ok"));
            assert_eq!(parts[1].kind, "input_image");
            assert_eq!(parts[1].detail.as_deref(), Some("high"));
            assert_eq!(parts[2].kind, "input_file");
            assert_eq!(
                parts[2].file_url.as_deref(),
                Some("https://example.invalid/a.pdf")
            );
        }
        FunctionCallOutput::Text(_) => panic!("expected content parts"),
    }
}

#[test]
fn decodes_plain_text_input() {
    let request =
        Request::from_slice(br#"{"model":"gpt-5.4","input":"hello"}"#).expect("request decodes");

    assert_eq!(
        request.input.as_ref(),
        Some(&Input::Text("hello".to_owned()))
    );
}

#[test]
fn decodes_tagged_tool_choice() {
    let function = Request::from_slice(
        br#"{"input":"hi","tool_choice":{"type":"function","name":"lookup","x_trace":"fixture"}}"#,
    )
    .expect("function tool choice decodes");
    match function.tool_choice {
        Some(ToolChoice::Object(object)) => {
            assert_eq!(object.kind, "function");
            assert_eq!(object.name.as_deref(), Some("lookup"));
            assert_eq!(
                object.extra.get("x_trace").and_then(Value::as_str),
                Some("fixture")
            );
        }
        other => panic!("expected tagged tool choice, got {other:?}"),
    }

    let allowed = Request::from_slice(
        br#"{"input":"hi","tool_choice":{"type":"allowed_tools","mode":"required","tools":[{"type":"function","name":"lookup"}]}}"#,
    )
    .expect("allowed tool choice decodes");
    match allowed.tool_choice {
        Some(ToolChoice::Object(object)) => {
            assert_eq!(object.kind, "allowed_tools");
            assert_eq!(object.mode.as_deref(), Some("required"));
            assert_eq!(object.tools.as_ref().map(Vec::len), Some(1));
        }
        other => panic!("expected allowed tool choice, got {other:?}"),
    }

    let mcp = Request::from_slice(
        br#"{"input":"hi","tool_choice":{"type":"mcp","server_label":"deepwiki","name":"lookup"}}"#,
    )
    .expect("mcp tool choice decodes");
    match mcp.tool_choice {
        Some(ToolChoice::Object(object)) => {
            assert_eq!(object.kind, "mcp");
            assert_eq!(object.server_label.as_deref(), Some("deepwiki"));
            assert_eq!(object.name.as_deref(), Some("lookup"));
        }
        other => panic!("expected mcp tool choice, got {other:?}"),
    }
}

#[test]
fn decodes_extended_reasoning_and_text_fields() {
    let request = Request::from_slice(
        br#"{"input":"hi","reasoning":{"context":"all_turns","effort":"high","generate_summary":"concise","mode":"pro","summary":"detailed"},"text":{"format":{"type":"json_schema","name":"answer","schema":{"type":"object"},"description":"answer shape","strict":true},"verbosity":"high"}}"#,
    )
    .expect("request decodes");
    let reasoning = request.reasoning.as_ref().expect("reasoning present");
    assert_eq!(reasoning.context.as_deref(), Some("all_turns"));
    assert_eq!(reasoning.effort.as_deref(), Some("high"));
    assert_eq!(reasoning.generate_summary.as_deref(), Some("concise"));
    assert_eq!(reasoning.mode.as_deref(), Some("pro"));
    assert_eq!(reasoning.summary.as_deref(), Some("detailed"));

    let text = request.text.as_ref().expect("text present");
    assert_eq!(text.verbosity.as_deref(), Some("high"));
    let format = text.format.as_ref().expect("format present");
    assert_eq!(format.kind, "json_schema");
    assert_eq!(format.description.as_deref(), Some("answer shape"));
    assert_eq!(format.strict, Some(true));

    validate(&request).expect("extended reasoning and text are valid");
}

#[test]
fn rejects_incomplete_tagged_tool_choice_at_decode() {
    let bodies: &[&[u8]] = &[
        br#"{"input":"hi","tool_choice":{"type":"function"}}"#,
        br#"{"input":"hi","tool_choice":{"type":"mcp"}}"#,
        br#"{"input":"hi","tool_choice":{"type":"allowed_tools"}}"#,
        br#"{"input":"hi","tool_choice":""}"#,
    ];

    for body in bodies {
        let error = Request::from_slice(body).expect_err("incomplete tool choice is rejected");
        assert!(matches!(error, Error::Json(_)));
    }
}

#[test]
fn validate_rejects_manually_built_incomplete_tool_choice() {
    let mut request =
        Request::from_slice(br#"{"input":"hi","tool_choice":"auto"}"#).expect("request decodes");
    request.tool_choice = Some(ToolChoice::Object(ToolChoiceObject {
        kind: "function".to_owned(),
        mode: None,
        name: None,
        server_label: None,
        tools: None,
        extra: Default::default(),
    }));

    let error = validate(&request).expect_err("function name is required");
    assert!(matches!(
        error,
        Error::Validation {
            field: "tool_choice.name",
            ..
        }
    ));
}

#[test]
fn decodes_conversation_id_and_object() {
    let id = Request::from_slice(br#"{"input":"hi","conversation":"conv_1"}"#)
        .expect("conversation id decodes");
    assert_eq!(id.conversation, Some(Conversation::Id("conv_1".to_owned())));

    let object = Request::from_slice(
        br#"{"input":"hi","conversation":{"id":"conv_2","x_trace":"fixture"}}"#,
    )
    .expect("conversation object decodes");
    match object.conversation {
        Some(Conversation::Object(conversation)) => {
            assert_eq!(conversation.id, "conv_2");
            assert_eq!(
                conversation.extra.get("x_trace").and_then(Value::as_str),
                Some("fixture")
            );
        }
        other => panic!("expected conversation object, got {other:?}"),
    }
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
fn validate_rejects_empty_input() {
    let request =
        Request::from_slice(br#"{"model":"gpt-5.4","input":[]}"#).expect("request decodes");
    let error = validate(&request).expect_err("empty input is invalid");

    assert!(matches!(error, Error::Validation { field: "input", .. }));
}

#[test]
fn validate_accepts_non_empty_input() {
    let request =
        Request::from_slice(br#"{"model":"gpt-5.4","input":"hi"}"#).expect("request decodes");

    validate(&request).expect("non-empty input is valid");
}

#[test]
fn validate_rejects_whitespace_input_text() {
    let request =
        Request::from_slice(br#"{"model":"gpt-5.4","input":"  "}"#).expect("request decodes");
    let error = validate(&request).expect_err("whitespace input is invalid");

    assert!(matches!(error, Error::Validation { field: "input", .. }));
}

#[test]
fn validate_rejects_empty_model() {
    let request = Request::from_slice(br#"{"model":" ","input":"hi"}"#).expect("request decodes");
    let error = validate(&request).expect_err("empty model is invalid");

    assert!(matches!(error, Error::Validation { field: "model", .. }));
}

#[test]
fn decodes_missing_input() {
    let request = Request::from_slice(br#"{"model":"gpt-5.4"}"#).expect("input is optional");

    assert!(request.input.is_none());
}

#[test]
fn decodes_missing_model() {
    let request = Request::from_slice(br#"{"input":"hi"}"#).expect("model is optional");

    assert!(request.model.is_none());
}

#[test]
fn validate_accepts_missing_input() {
    let request = Request::from_slice(br#"{"model":"gpt-5.4"}"#).expect("request decodes");

    validate(&request).expect("missing input is valid");
}

#[test]
fn validate_accepts_missing_model() {
    let request = Request::from_slice(br#"{"input":"hi"}"#).expect("request decodes");

    validate(&request).expect("missing model is valid");
}

#[test]
fn validate_accepts_boundaries() {
    let upper =
        Request::from_slice(br#"{"input":"hi","temperature":2,"top_p":1,"max_output_tokens":16}"#)
            .expect("request decodes");
    validate(&upper).expect("upper boundaries are valid");

    let lower =
        Request::from_slice(br#"{"input":"hi","temperature":0,"top_p":0,"max_output_tokens":16}"#)
            .expect("request decodes");
    validate(&lower).expect("lower boundaries are valid");

    let metadata = (0..16)
        .map(|index| (format!("{index:0>64}"), "v".repeat(512)))
        .collect::<BTreeMap<_, _>>();
    let body = serde_json::to_vec(&json!({"input": "hi", "metadata": metadata}))
        .expect("metadata encodes");
    let request = Request::from_slice(&body).expect("request decodes");
    validate(&request).expect("metadata boundaries are valid");
}

#[test]
fn validate_accepts_new_boundaries() {
    let request = Request::from_slice(
        br#"{"input":"hi","stream":true,"stream_options":{"include_obfuscation":false},"top_logprobs":20,"safety_identifier":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","conversation":"conv_1"}"#,
    )
    .expect("request decodes");

    validate(&request).expect("new boundaries are valid");
}

#[test]
fn validate_rejects_temperature_above_range() {
    let request =
        Request::from_slice(br#"{"input":"hi","temperature":2.1}"#).expect("request decodes");
    let error = validate(&request).expect_err("temperature above 2 is invalid");

    assert!(matches!(
        error,
        Error::Validation {
            field: "temperature",
            ..
        }
    ));
}

#[test]
fn validate_rejects_top_p_above_range() {
    let request = Request::from_slice(br#"{"input":"hi","top_p":1.1}"#).expect("request decodes");
    let error = validate(&request).expect_err("top_p above 1 is invalid");

    assert!(matches!(error, Error::Validation { field: "top_p", .. }));
}

#[test]
fn validate_rejects_top_logprobs_above_range() {
    let request =
        Request::from_slice(br#"{"input":"hi","top_logprobs":21}"#).expect("request decodes");
    let error = validate(&request).expect_err("top_logprobs above 20 is invalid");

    assert!(matches!(
        error,
        Error::Validation {
            field: "top_logprobs",
            ..
        }
    ));
}

#[test]
fn validate_rejects_max_output_tokens_below_minimum() {
    let request =
        Request::from_slice(br#"{"input":"hi","max_output_tokens":15}"#).expect("request decodes");
    let error = validate(&request).expect_err("max_output_tokens below 16 is invalid");

    assert!(matches!(
        error,
        Error::Validation {
            field: "max_output_tokens",
            ..
        }
    ));
}

#[test]
fn validate_rejects_stream_options_without_stream() {
    let request = Request::from_slice(
        br#"{"input":"hi","stream":false,"stream_options":{"include_obfuscation":false}}"#,
    )
    .expect("request decodes");
    let error = validate(&request).expect_err("stream_options requires stream");

    assert!(matches!(
        error,
        Error::Validation {
            field: "stream_options",
            ..
        }
    ));
}

#[test]
fn validate_rejects_long_safety_identifier() {
    let body = serde_json::to_vec(&json!({
        "input": "hi",
        "safety_identifier": "a".repeat(129)
    }))
    .expect("request encodes");
    let request = Request::from_slice(&body).expect("request decodes");
    let error = validate(&request).expect_err("safety_identifier is too long");

    assert!(matches!(
        error,
        Error::Validation {
            field: "safety_identifier",
            ..
        }
    ));
}

#[test]
fn validate_rejects_conversation_with_previous_response() {
    let request = Request::from_slice(
        br#"{"input":"hi","conversation":"conv_1","previous_response_id":"resp_0"}"#,
    )
    .expect("request decodes");
    let error = validate(&request).expect_err("conversation and previous response conflict");

    assert!(matches!(
        error,
        Error::Validation {
            field: "conversation",
            ..
        }
    ));
}

#[test]
fn validate_rejects_metadata_limits() {
    let cases = [
        (0..17)
            .map(|index| (format!("k{index}"), "v".to_owned()))
            .collect::<BTreeMap<_, _>>(),
        BTreeMap::from([("k".repeat(65), "v".to_owned())]),
        BTreeMap::from([("k".to_owned(), "v".repeat(513))]),
    ];

    for metadata in cases {
        let body = serde_json::to_vec(&json!({"input": "hi", "metadata": metadata}))
            .expect("metadata encodes");
        let request = Request::from_slice(&body).expect("request decodes");
        let error = validate(&request).expect_err("metadata limits are enforced");

        assert!(matches!(
            error,
            Error::Validation {
                field: "metadata",
                ..
            }
        ));
    }
}

#[test]
fn validate_rejects_incomplete_json_schema() {
    let no_name =
        Request::from_slice(br#"{"input":"hi","text":{"format":{"type":"json_schema"}}}"#)
            .expect("request decodes");
    let error = validate(&no_name).expect_err("json_schema name is required");
    assert!(matches!(
        error,
        Error::Validation {
            field: "text.format.name",
            ..
        }
    ));

    let no_schema = Request::from_slice(
        br#"{"input":"hi","text":{"format":{"type":"json_schema","name":"answer"}}}"#,
    )
    .expect("request decodes");
    let error = validate(&no_schema).expect_err("json_schema schema is required");
    assert!(matches!(
        error,
        Error::Validation {
            field: "text.format.schema",
            ..
        }
    ));

    let not_object = Request::from_slice(
        br#"{"input":"hi","text":{"format":{"type":"json_schema","name":"answer","schema":[]}}}"#,
    )
    .expect("request decodes");
    let error = validate(&not_object).expect_err("json_schema schema must be an object");
    assert!(matches!(
        error,
        Error::Validation {
            field: "text.format.schema",
            ..
        }
    ));
}

#[test]
fn validate_accepts_complete_json_schema() {
    let request = Request::from_slice(
        br#"{"input":"hi","text":{"format":{"type":"json_schema","name":"answer","schema":{"type":"object"}}}}"#,
    )
    .expect("request decodes");

    validate(&request).expect("complete json_schema is valid");
}
