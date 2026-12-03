//! Structural consistency across the three OpenAI error bodies.

use serde_json::json;
use wireproto::protocols::{chat_completions, openai_images, responses};

#[test]
fn openai_error_bodies_keep_the_same_shape() {
    let body = json!({
        "error": {
            "message": "invalid input",
            "type": "invalid_request_error",
            "param": "input",
            "code": "invalid_value",
            "x_trace": "fixture"
        },
        "x_request": "request-1"
    });
    let bytes = serde_json::to_vec(&body).expect("error body encodes");

    let chat = chat_completions::ErrorBody::from_slice(&bytes).expect("chat error body decodes");
    let responses = responses::ErrorBody::from_slice(&bytes).expect("responses error body decodes");
    let images = openai_images::ErrorBody::from_slice(&bytes).expect("image error body decodes");

    let chat = serde_json::to_value(&chat).expect("chat error body encodes");
    let responses = serde_json::to_value(&responses).expect("responses error body encodes");
    let images = serde_json::to_value(&images).expect("image error body encodes");

    assert_eq!(chat, body);
    assert_eq!(responses, body);
    assert_eq!(images, body);
}
