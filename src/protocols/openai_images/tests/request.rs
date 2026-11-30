//! Decoding, encoding, and validation of the `/images/generations` request.

use serde_json::{Map, Value, json};

use crate::Error;
use crate::protocols::openai_images::{
    GENERATIONS_PATH, GenerationRequest, OUTPUT_FORMAT_WEBP, QUALITY_HIGH,
    RESPONSE_FORMAT_B64_JSON, SIZE_1024X1024, STYLE_VIVID, validate,
};

const FULL: &str = include_str!("fixtures/generation_request.synthetic.json");
const MINIMAL: &str = include_str!("fixtures/generation_request_minimal.synthetic.json");

fn minimal_request() -> GenerationRequest {
    GenerationRequest {
        prompt: "a cat".to_owned(),
        model: "gpt-image-2".to_owned(),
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
    assert_eq!(request.model, "gpt-image-2");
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

    assert_eq!(
        encode_to_value(&request),
        json!({"model": "gpt-image-2", "prompt": "a cat"})
    );
}

#[test]
fn unknown_value_of_typed_field_survives() {
    let request = GenerationRequest::from_slice(
        br#"{"model":"gpt-image-2","prompt":"a cat","quality":"ultra"}"#,
    )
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

#[test]
fn validate_accepts_documented_limits() {
    let mut request = minimal_request();
    request.prompt = "a".repeat(32_000);
    request.n = Some(10);
    request.partial_images = Some(3);
    request.output_compression = Some(100);
    request.output_format = Some(OUTPUT_FORMAT_WEBP.to_owned());

    validate(&request).expect("upper boundaries are valid");

    request.n = Some(1);
    request.partial_images = Some(0);
    request.output_compression = Some(0);

    validate(&request).expect("lower boundaries are valid");
}

#[test]
fn validate_rejects_prompt_over_limit() {
    let mut request = minimal_request();
    request.prompt = "a".repeat(32_001);
    let error = validate(&request).expect_err("prompt over 32000 characters is invalid");

    assert!(matches!(
        error,
        Error::Validation {
            field: "prompt",
            ..
        }
    ));
}

#[test]
fn validate_rejects_partial_images_above_limit() {
    let mut request = minimal_request();
    request.partial_images = Some(4);
    let error = validate(&request).expect_err("partial_images above 3 is invalid");

    assert!(matches!(
        error,
        Error::Validation {
            field: "partial_images",
            ..
        }
    ));
}

#[test]
fn validate_rejects_frame_count_below_limit() {
    let mut request = minimal_request();
    request.frame_count = Some(1);
    let error = validate(&request).expect_err("frame_count below 2 is invalid");

    assert!(matches!(
        error,
        Error::Validation {
            field: "frame_count",
            ..
        }
    ));
}

#[test]
fn validate_rejects_frame_count_above_limit() {
    let mut request = minimal_request();
    request.frame_count = Some(17);
    let error = validate(&request).expect_err("frame_count above 16 is invalid");

    assert!(matches!(
        error,
        Error::Validation {
            field: "frame_count",
            ..
        }
    ));
}

#[test]
fn validate_rejects_output_compression_above_limit() {
    let mut request = minimal_request();
    request.output_compression = Some(101);
    let error = validate(&request).expect_err("output_compression above 100 is invalid");

    assert!(matches!(
        error,
        Error::Validation {
            field: "output_compression",
            ..
        }
    ));
}

#[test]
fn missing_model_is_json_error() {
    let error =
        GenerationRequest::from_slice(br#"{"prompt":"a cat"}"#).expect_err("model is required");

    assert!(matches!(error, Error::Json(_)));
}

#[test]
fn null_model_is_json_error() {
    let error = GenerationRequest::from_slice(br#"{"prompt":"a cat","model":null}"#)
        .expect_err("model is not nullable");

    assert!(matches!(error, Error::Json(_)));
}

#[test]
fn validate_rejects_empty_model() {
    let request = GenerationRequest::from_slice(br#"{"model":" ","prompt":"a cat"}"#)
        .expect("request decodes");
    let error = validate(&request).expect_err("empty model is invalid");

    assert!(matches!(error, Error::Validation { field: "model", .. }));
}

#[test]
fn validate_accepts_gif_boundaries() {
    let upper = GenerationRequest::from_slice(
        br#"{"model":"gpt-image-2","prompt":"a cat","n":10,"output_format":"gif","frame_count":16,"frame_duration_ms":20,"safety_identifier":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}"#,
    )
    .expect("request decodes");
    validate(&upper).expect("GIF upper boundaries are valid");

    let lower = GenerationRequest::from_slice(
        br#"{"model":"gpt-image-2","prompt":"a cat","n":1,"output_format":"gif","frame_count":2,"frame_duration_ms":20}"#,
    )
    .expect("request decodes");
    validate(&lower).expect("GIF lower boundaries are valid");
}

#[test]
fn validate_accepts_svg_boundaries() {
    let request = GenerationRequest::from_slice(
        br#"{"model":"gpt-image-2","prompt":"a cat","n":1,"output_format":"svg","svg":{"model":"gpt-5.4"},"stream":false,"partial_images":0}"#,
    )
    .expect("request decodes");

    validate(&request).expect("SVG boundaries are valid");
}

#[test]
fn validate_accepts_svg_output_without_svg_config() {
    let request = GenerationRequest::from_slice(
        br#"{"model":"gpt-image-2","prompt":"a cat","output_format":"svg"}"#,
    )
    .expect("request decodes");

    validate(&request).expect("SVG output may omit model selection");
}

#[test]
fn validate_accepts_transparent_png() {
    let request = GenerationRequest::from_slice(
        br#"{"model":"gpt-image-2","prompt":"a cat","background":"transparent","output_format":"png"}"#,
    )
    .expect("request decodes");

    validate(&request).expect("transparent PNG is valid");
}

#[test]
fn validate_rejects_n_out_of_range() {
    for n in [0, 11] {
        let body = format!(r#"{{"model":"gpt-image-2","prompt":"a cat","n":{n}}}"#);
        let request = GenerationRequest::from_slice(body.as_bytes()).expect("request decodes");
        let error = validate(&request).expect_err("n must be between 1 and 10");

        assert!(matches!(error, Error::Validation { field: "n", .. }));
    }
}

#[test]
fn validate_rejects_frame_duration_below_minimum() {
    let request = GenerationRequest::from_slice(
        br#"{"model":"gpt-image-2","prompt":"a cat","output_format":"gif","frame_duration_ms":19}"#,
    )
    .expect("request decodes");
    let error = validate(&request).expect_err("frame_duration_ms below 20 is invalid");

    assert!(matches!(
        error,
        Error::Validation {
            field: "frame_duration_ms",
            ..
        }
    ));
}

#[test]
fn validate_rejects_long_safety_identifier() {
    let body = serde_json::to_vec(&json!({
        "model": "gpt-image-2",
        "prompt": "a cat",
        "safety_identifier": "a".repeat(129)
    }))
    .expect("request encodes");
    let request = GenerationRequest::from_slice(&body).expect("request decodes");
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
fn validate_rejects_svg_without_svg_output() {
    let request = GenerationRequest::from_slice(
        br#"{"model":"gpt-image-2","prompt":"a cat","svg":{"model":"gpt-5.4"}}"#,
    )
    .expect("request decodes");
    let error = validate(&request).expect_err("SVG options require SVG output");

    assert!(matches!(error, Error::Validation { field: "svg", .. }));
}

#[test]
fn validate_rejects_blank_svg_model() {
    let request = GenerationRequest::from_slice(
        br#"{"model":"gpt-image-2","prompt":"a cat","output_format":"svg","svg":{"model":" "}}"#,
    )
    .expect("request decodes");
    let error = validate(&request).expect_err("SVG model must not be empty");

    assert!(matches!(error, Error::Validation { field: "svg", .. }));
}

#[test]
fn validate_rejects_svg_streaming() {
    let request = GenerationRequest::from_slice(
        br#"{"model":"gpt-image-2","prompt":"a cat","output_format":"svg","svg":{"model":"gpt-5.4"},"stream":true}"#,
    )
    .expect("request decodes");
    let error = validate(&request).expect_err("SVG does not support streaming");

    assert!(matches!(error, Error::Validation { field: "svg", .. }));
}

#[test]
fn validate_rejects_svg_partial_images() {
    let request = GenerationRequest::from_slice(
        br#"{"model":"gpt-image-2","prompt":"a cat","output_format":"svg","svg":{"model":"gpt-5.4"},"partial_images":1}"#,
    )
    .expect("request decodes");
    let error = validate(&request).expect_err("SVG does not support partial images");

    assert!(matches!(error, Error::Validation { field: "svg", .. }));
}

#[test]
fn validate_rejects_svg_output_compression() {
    let request = GenerationRequest::from_slice(
        br#"{"model":"gpt-image-2","prompt":"a cat","output_format":"svg","svg":{"model":"gpt-5.4"},"output_compression":100}"#,
    )
    .expect("request decodes");
    let error = validate(&request).expect_err("SVG does not support output compression");

    assert!(matches!(error, Error::Validation { field: "svg", .. }));
}

#[test]
fn validate_rejects_svg_output_constraints_without_svg_config() {
    for body in [
        br#"{"model":"gpt-image-2","prompt":"a cat","output_format":"svg","n":2}"#.as_slice(),
        br#"{"model":"gpt-image-2","prompt":"a cat","output_format":"svg","stream":true}"#,
        br#"{"model":"gpt-image-2","prompt":"a cat","output_format":"svg","partial_images":1}"#,
        br#"{"model":"gpt-image-2","prompt":"a cat","output_format":"svg","output_compression":100}"#,
    ] {
        let request = GenerationRequest::from_slice(body).expect("request decodes");
        assert!(
            validate(&request).is_err(),
            "SVG output constraints apply without svg config"
        );
    }
}

#[test]
fn validate_rejects_gif_streaming() {
    let request = GenerationRequest::from_slice(
        br#"{"model":"gpt-image-2","prompt":"a cat","output_format":"gif","stream":true}"#,
    )
    .expect("request decodes");
    let error = validate(&request).expect_err("GIF does not support streaming");

    assert!(matches!(
        error,
        Error::Validation {
            field: "stream",
            ..
        }
    ));
}

#[test]
fn validate_rejects_gif_partial_images() {
    let request = GenerationRequest::from_slice(
        br#"{"model":"gpt-image-2","prompt":"a cat","output_format":"gif","partial_images":1}"#,
    )
    .expect("request decodes");
    let error = validate(&request).expect_err("GIF does not support partial images");

    assert!(matches!(
        error,
        Error::Validation {
            field: "partial_images",
            ..
        }
    ));
}

#[test]
fn validate_rejects_gif_output_compression() {
    let request = GenerationRequest::from_slice(
        br#"{"model":"gpt-image-2","prompt":"a cat","output_format":"gif","output_compression":100}"#,
    )
    .expect("request decodes");
    let error = validate(&request).expect_err("GIF does not support output compression");

    assert!(matches!(
        error,
        Error::Validation {
            field: "output_compression",
            ..
        }
    ));
}

#[test]
fn validate_rejects_output_compression_with_png() {
    let request = GenerationRequest::from_slice(
        br#"{"model":"gpt-image-2","prompt":"a cat","output_format":"png","output_compression":100}"#,
    )
    .expect("request decodes");
    let error = validate(&request).expect_err("PNG does not support output compression");

    assert!(matches!(
        error,
        Error::Validation {
            field: "output_compression",
            ..
        }
    ));
}

#[test]
fn validate_accepts_webp_output_compression() {
    let request = GenerationRequest::from_slice(
        br#"{"model":"gpt-image-2","prompt":"a cat","output_format":"webp","output_compression":100}"#,
    )
    .expect("request decodes");

    validate(&request).expect("WebP supports output compression");
}

#[test]
fn validate_rejects_frame_count_without_gif() {
    let request = GenerationRequest::from_slice(
        br#"{"model":"gpt-image-2","prompt":"a cat","frame_count":2}"#,
    )
    .expect("request decodes");
    let error = validate(&request).expect_err("frame_count requires GIF output");

    assert!(matches!(
        error,
        Error::Validation {
            field: "frame_count",
            ..
        }
    ));
}

#[test]
fn validate_rejects_frame_duration_without_gif() {
    let request = GenerationRequest::from_slice(
        br#"{"model":"gpt-image-2","prompt":"a cat","frame_duration_ms":20}"#,
    )
    .expect("request decodes");
    let error = validate(&request).expect_err("frame_duration_ms requires GIF output");

    assert!(matches!(
        error,
        Error::Validation {
            field: "frame_duration_ms",
            ..
        }
    ));
}

#[test]
fn validate_rejects_transparent_background_with_jpeg() {
    let request = GenerationRequest::from_slice(
        br#"{"model":"gpt-image-2","prompt":"a cat","background":"transparent","output_format":"jpeg"}"#,
    )
    .expect("request decodes");
    let error = validate(&request).expect_err("transparent background requires PNG or WebP");

    assert!(matches!(
        error,
        Error::Validation {
            field: "background",
            ..
        }
    ));
}
