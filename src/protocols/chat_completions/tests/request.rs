//! Request decoding, encoding, and validation.

use std::collections::BTreeMap;

use serde_json::{Map, Value};

use crate::Error;
use crate::protocols::chat_completions::{
    AudioParam, Content, FunctionDefinition, RESPONSE_FORMAT_JSON_SCHEMA, Request, ResponseFormat,
    Stop, StreamOptions, TOOL_CHOICE_AUTO, ToolChoice, validate,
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
    assert_eq!(
        tool_calls[0]
            .function
            .as_ref()
            .expect("function tool call")
            .name,
        "lookup"
    );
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

#[test]
fn validate_accepts_documented_ranges() {
    let mut request = minimal_request();
    request.messages.push(user_message("hi"));
    request.temperature = Some(0.0);
    request.presence_penalty = Some(-2.0);
    request.frequency_penalty = Some(2.0);

    validate(&request).expect("range boundaries are valid");

    request.temperature = Some(2.0);
    request.presence_penalty = Some(2.0);
    request.frequency_penalty = Some(-2.0);

    validate(&request).expect("upper and lower boundaries are valid");
}

#[test]
fn validate_rejects_temperature_above_range() {
    let mut request = minimal_request();
    request.messages.push(user_message("hi"));
    request.temperature = Some(2.1);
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
fn validate_rejects_presence_penalty_below_range() {
    let mut request = minimal_request();
    request.messages.push(user_message("hi"));
    request.presence_penalty = Some(-2.1);
    let error = validate(&request).expect_err("presence_penalty below -2 is invalid");

    assert!(matches!(
        error,
        Error::Validation {
            field: "presence_penalty",
            ..
        }
    ));
}

#[test]
fn validate_rejects_frequency_penalty_above_range() {
    let mut request = minimal_request();
    request.messages.push(user_message("hi"));
    request.frequency_penalty = Some(2.1);
    let error = validate(&request).expect_err("frequency_penalty above 2 is invalid");

    assert!(matches!(
        error,
        Error::Validation {
            field: "frequency_penalty",
            ..
        }
    ));
}

#[test]
fn decodes_custom_tool() {
    let request = Request::from_slice(
        br#"{
            "model": "gpt-5.4",
            "messages": [{"role": "user", "content": "hi"}],
            "tools": [{
                "type": "custom",
                "custom": {
                    "name": "shell",
                    "description": "Run a command",
                    "format": {
                        "type": "grammar",
                        "grammar": {"definition": "start: \"x\"", "syntax": "lark"}
                    }
                }
            }]
        }"#,
    )
    .expect("custom tool decodes");

    let tool = &request.tools.as_ref().expect("tools present")[0];
    assert_eq!(tool.kind, "custom");
    assert!(tool.function.is_none());
    let custom = tool.custom.as_ref().expect("custom tool");
    assert_eq!(custom.name, "shell");
    assert_eq!(
        custom
            .format
            .as_ref()
            .and_then(|format| format.grammar.as_ref())
            .map(|grammar| grammar.syntax.as_str()),
        Some("lark")
    );
    let encoded = request.to_vec().expect("request encodes");
    assert_eq!(
        Request::from_slice(&encoded).expect("encoded request decodes"),
        request
    );
}

#[test]
fn decodes_allowed_tools_choice() {
    let request = Request::from_slice(
        br#"{
            "model": "gpt-5.4",
            "messages": [{"role": "user", "content": "hi"}],
            "tool_choice": {
                "type": "allowed_tools",
                "allowed_tools": {
                    "mode": "required",
                    "tools": [{"type": "function", "function": {"name": "lookup"}}]
                }
            }
        }"#,
    )
    .expect("allowed_tools choice decodes");

    match request.tool_choice.as_ref().expect("tool choice") {
        ToolChoice::AllowedTools(choice) => {
            assert_eq!(choice.kind, "allowed_tools");
            assert_eq!(choice.allowed_tools.mode, "required");
            assert_eq!(choice.allowed_tools.tools.len(), 1);
            assert_eq!(
                choice.allowed_tools.tools[0]
                    .function
                    .as_ref()
                    .map(|function| function.name.as_str()),
                Some("lookup")
            );
        }
        _ => panic!("expected allowed_tools choice"),
    }
    let encoded = request.to_vec().expect("request encodes");
    assert_eq!(
        Request::from_slice(&encoded).expect("encoded request decodes"),
        request
    );
}

#[test]
fn decodes_custom_tool_choice() {
    let request = Request::from_slice(
        br#"{
            "model": "gpt-5.4",
            "messages": [{"role": "user", "content": "hi"}],
            "tool_choice": {"type": "custom", "custom": {"name": "shell"}}
        }"#,
    )
    .expect("custom tool choice decodes");

    match request.tool_choice.as_ref().expect("tool choice") {
        ToolChoice::Custom(choice) => {
            assert_eq!(choice.kind, "custom");
            assert_eq!(choice.custom.name, "shell");
        }
        _ => panic!("expected custom choice"),
    }
    let encoded = request.to_vec().expect("request encodes");
    assert_eq!(
        Request::from_slice(&encoded).expect("encoded request decodes"),
        request
    );
}

#[test]
fn rejects_non_numeric_logit_bias() {
    let error = Request::from_slice(
        br#"{"model":"gpt-5.4","messages":[{"role":"user","content":"hi"}],"logit_bias":{"123":"high"}}"#,
    )
    .expect_err("logit_bias values are numbers");

    assert!(matches!(error, Error::Json(_)));
}

#[test]
fn rejects_non_string_metadata() {
    let error = Request::from_slice(
        br#"{"model":"gpt-5.4","messages":[{"role":"user","content":"hi"}],"metadata":{"trace":1}}"#,
    )
    .expect_err("metadata values are strings");

    assert!(matches!(error, Error::Json(_)));
}

#[test]
fn validate_accepts_logit_bias_boundaries() {
    let request = Request::from_slice(
        br#"{"model":"gpt-5.4","messages":[{"role":"user","content":"hi"}],"logit_bias":{"1":-100,"2":100}}"#,
    )
    .expect("request decodes");

    validate(&request).expect("logit_bias boundaries are valid");
}

#[test]
fn validate_rejects_logit_bias_out_of_range() {
    let request = Request::from_slice(
        br#"{"model":"gpt-5.4","messages":[{"role":"user","content":"hi"}],"logit_bias":{"1":101}}"#,
    )
    .expect("request decodes");
    let error = validate(&request).expect_err("logit_bias above 100 is invalid");

    assert!(matches!(
        error,
        Error::Validation {
            field: "logit_bias",
            ..
        }
    ));
}

fn request_with_message() -> Request {
    let mut request = minimal_request();
    request.messages.push(user_message("hi"));
    request
}

#[test]
fn validate_accepts_new_boundaries() {
    let mut request = request_with_message();
    request.top_p = Some(1.0);
    request.n = Some(128);
    request.top_logprobs = Some(20);
    request.logprobs = Some(true);
    request.stop = Some(Stop::Many(vec!["x".to_owned(); 4]));
    request.stream = Some(true);
    request.stream_options = Some(StreamOptions {
        include_usage: Some(true),
        include_obfuscation: None,
        extra: Map::new(),
    });
    request.modalities = Some(vec!["audio".to_owned()]);
    request.audio = Some(AudioParam {
        format: "wav".to_owned(),
        voice: Value::String("alloy".to_owned()),
        extra: Map::new(),
    });
    request.response_format = Some(ResponseFormat {
        kind: RESPONSE_FORMAT_JSON_SCHEMA.to_owned(),
        json_schema: Some(Value::Object(Map::new())),
        extra: Map::new(),
    });
    request.safety_identifier = Some("a".repeat(128));
    request.metadata = Some(
        (0..16)
            .map(|index| (format!("{index:0>64}"), "v".repeat(512)))
            .collect(),
    );
    request.functions = Some(
        (0..128)
            .map(|index| FunctionDefinition {
                name: format!("f{index}"),
                description: None,
                parameters: None,
                strict: None,
                extra: Map::new(),
            })
            .collect(),
    );

    validate(&request).expect("new boundaries are valid");
}

#[test]
fn validate_rejects_top_p_above_range() {
    let mut request = request_with_message();
    request.top_p = Some(1.1);
    let error = validate(&request).expect_err("top_p above 1 is invalid");

    assert!(matches!(error, Error::Validation { field: "top_p", .. }));
}

#[test]
fn validate_rejects_n_out_of_range() {
    let mut request = request_with_message();

    for n in [0, 129] {
        request.n = Some(n);
        let error = validate(&request).expect_err("n must be between 1 and 128");
        assert!(matches!(error, Error::Validation { field: "n", .. }));
    }
}

#[test]
fn validate_rejects_top_logprobs_above_range() {
    let mut request = request_with_message();
    request.top_logprobs = Some(21);
    request.logprobs = Some(true);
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
fn validate_rejects_top_logprobs_without_logprobs() {
    let mut request = request_with_message();
    request.top_logprobs = Some(3);
    let error = validate(&request).expect_err("top_logprobs requires logprobs");

    assert!(matches!(
        error,
        Error::Validation {
            field: "top_logprobs",
            ..
        }
    ));
}

#[test]
fn validate_rejects_stop_out_of_range() {
    let mut request = request_with_message();

    for count in [0, 5] {
        request.stop = Some(Stop::Many(vec!["x".to_owned(); count]));
        let error = validate(&request).expect_err("stop needs 1..=4 sequences");
        assert!(matches!(error, Error::Validation { field: "stop", .. }));
    }
}

#[test]
fn validate_rejects_stream_options_without_stream() {
    let mut request = request_with_message();
    request.stream_options = Some(StreamOptions {
        include_usage: Some(true),
        include_obfuscation: None,
        extra: Map::new(),
    });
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
fn validate_rejects_stream_options_when_stream_is_false() {
    let mut request = request_with_message();
    request.stream = Some(false);
    request.stream_options = Some(StreamOptions {
        include_usage: Some(true),
        include_obfuscation: None,
        extra: Map::new(),
    });
    let error = validate(&request).expect_err("stream_options requires stream true");

    assert!(matches!(
        error,
        Error::Validation {
            field: "stream_options",
            ..
        }
    ));
}

#[test]
fn validate_rejects_audio_modality_without_audio() {
    let mut request = request_with_message();
    request.modalities = Some(vec!["audio".to_owned()]);
    let error = validate(&request).expect_err("audio is required for audio modality");

    assert!(matches!(error, Error::Validation { field: "audio", .. }));
}

#[test]
fn validate_rejects_json_schema_without_schema() {
    let mut request = request_with_message();
    request.response_format = Some(ResponseFormat {
        kind: RESPONSE_FORMAT_JSON_SCHEMA.to_owned(),
        json_schema: None,
        extra: Map::new(),
    });
    let error = validate(&request).expect_err("json_schema requires a schema");

    assert!(matches!(
        error,
        Error::Validation {
            field: "response_format",
            ..
        }
    ));
}

#[test]
fn validate_rejects_long_safety_identifier() {
    let mut request = request_with_message();
    request.safety_identifier = Some("a".repeat(129));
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
fn validate_rejects_metadata_limits() {
    let mut request = request_with_message();

    request.metadata = Some(
        (0..17)
            .map(|index| (format!("k{index}"), "v".to_owned()))
            .collect(),
    );
    let error = validate(&request).expect_err("metadata has too many entries");
    assert!(matches!(
        error,
        Error::Validation {
            field: "metadata",
            ..
        }
    ));

    request.metadata = Some(BTreeMap::from([("k".repeat(65), "v".to_owned())]));
    let error = validate(&request).expect_err("metadata key is too long");
    assert!(matches!(
        error,
        Error::Validation {
            field: "metadata",
            ..
        }
    ));

    request.metadata = Some(BTreeMap::from([("k".to_owned(), "v".repeat(513))]));
    let error = validate(&request).expect_err("metadata value is too long");
    assert!(matches!(
        error,
        Error::Validation {
            field: "metadata",
            ..
        }
    ));
}

#[test]
fn validate_rejects_too_many_functions() {
    let mut request = request_with_message();
    request.functions = Some(
        (0..129)
            .map(|index| FunctionDefinition {
                name: format!("f{index}"),
                description: None,
                parameters: None,
                strict: None,
                extra: Map::new(),
            })
            .collect(),
    );
    let error = validate(&request).expect_err("functions are limited to 128");

    assert!(matches!(
        error,
        Error::Validation {
            field: "functions",
            ..
        }
    ));
}
