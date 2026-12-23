use serde_json::json;

use crate::observe::{Captured, FieldState, Limits, observe};

use super::super::{Response, StreamEvent};

fn with_field(name: &str, value: serde_json::Value) -> Vec<u8> {
    let mut body = json!({
        "id": "resp_1",
        "object": "response",
        "created_at": 1,
        "model": "gpt",
        "output": [],
        "parallel_tool_calls": false,
        "tool_choice": "auto",
        "tools": []
    });
    body[name] = value;
    serde_json::to_vec(&body).expect("test body encodes")
}

#[test]
fn incomplete_response_keeps_independent_fields_without_becoming_a_response() {
    let mut body = json!({
        "id": "resp_1",
        "metadata": ["upstream"],
        "temperature": 1.25
    });
    let bytes = serde_json::to_vec(&body).expect("test body encodes");
    let captured = Captured::borrowed(&bytes);
    let observed = observe::<Response>(&captured, Limits::default());

    body["output"] = json!([]);
    assert!(Response::from_slice(&bytes).is_err());
    assert_eq!(
        observed.field("id").expect("field").state(),
        FieldState::Decoded
    );
    assert_eq!(
        observed.field("metadata").expect("field").state(),
        FieldState::TypeMismatch
    );
    assert_eq!(
        observed
            .field("temperature")
            .expect("field")
            .value::<Option<f64>>(),
        Some(&Some(1.25))
    );
    assert_eq!(
        observed.field("output").expect("field").state(),
        FieldState::MissingRequired
    );
    assert_eq!(
        observed.report().constraint_status(),
        crate::observe::ConstraintStatus::NotApplicable
    );
}

#[test]
fn nested_response_structures_use_their_strict_field_deserializers() {
    let bytes = with_field(
        "output",
        json!([{
            "type": "message",
            "content": [{"type": "output_text", "text": "hello"}]
        }]),
    );
    let captured = Captured::borrowed(&bytes);
    let observed = observe::<Response>(&captured, Limits::default());

    assert_eq!(
        observed.field("output").expect("field").state(),
        FieldState::Decoded
    );
    assert!(
        observed
            .field("output")
            .expect("field")
            .value::<Vec<super::super::OutputItem>>()
            .is_some()
    );

    let invalid = with_field("output", json!([{"type": 7}]));
    let captured = Captured::borrowed(&invalid);
    let observed = observe::<Response>(&captured, Limits::default());
    assert_eq!(
        observed.field("output").expect("field").state(),
        FieldState::TypeMismatch
    );
    assert_eq!(
        observed.field("model").expect("field").state(),
        FieldState::Decoded
    );
}

#[test]
fn response_round_trip_bytes_still_come_from_serde() {
    let bytes = br#"{
        "id":"resp","object":"response","created_at":7,"model":"m",
        "output":[],"parallel_tool_calls":false,"tool_choice":"auto","tools":[],
        "unknown":{"kept":true}
    }"#;
    let response = Response::from_slice(bytes).expect("strict response");

    assert_eq!(
        response.to_vec().expect("strict encoding"),
        br#"{"id":"resp","object":"response","created_at":7,"model":"m","output":[],"parallel_tool_calls":false,"tool_choice":"auto","tools":[],"unknown":{"kept":true}}"#
    );
}

#[test]
fn event_body_exposes_a_partial_response_snapshot_without_a_stream_event() {
    let data = br#"{
        "type":"response.created",
        "sequence_number":1,
        "response":{"id":"resp","metadata":["upstream"]}
    }"#;
    let captured = Captured::borrowed(data);
    let event = observe::<StreamEvent>(&captured, Limits::default());

    assert!(StreamEvent::from_slice(data).is_err());
    assert_eq!(
        event.field("kind").expect("field").state(),
        FieldState::Decoded
    );
    let snapshot = event.field("response").expect("field");
    assert_eq!(snapshot.state(), FieldState::TypeMismatch);
    let range = snapshot.range().expect("snapshot range");
    let snapshot_bytes = &data[range.start..range.end];
    let captured = Captured::borrowed(snapshot_bytes);
    let response = observe::<Response>(&captured, Limits::default());

    assert_eq!(
        response.field("id").expect("field").state(),
        FieldState::Decoded
    );
    assert_eq!(
        response.field("model").expect("field").state(),
        FieldState::MissingRequired
    );
    assert_eq!(
        response.field("metadata").expect("field").state(),
        FieldState::TypeMismatch
    );
}
