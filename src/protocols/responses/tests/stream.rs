//! Event stream decoding.

use crate::protocols::responses::{
    EVENT_COMPLETED, EVENT_ERROR, EVENT_OUTPUT_TEXT_DELTA, EVENT_OUTPUT_TEXT_DONE, StreamEvent,
};
use crate::sse;

const TRANSCRIPT: &str = include_str!("fixtures/response_stream.synthetic.txt");

fn events() -> Vec<StreamEvent> {
    let mut decoder = sse::Decoder::new();
    let raw = decoder.push(TRANSCRIPT.as_bytes()).expect("stream decodes");
    raw.iter()
        .map(|event| StreamEvent::from_event(event).expect("event parses"))
        .collect()
}

#[test]
fn decodes_transcript_into_events() {
    let events = events();

    assert_eq!(events.len(), 4);
    assert_eq!(events[0].kind, "response.created");
    assert_eq!(events[1].kind, EVENT_OUTPUT_TEXT_DELTA);
    assert_eq!(events[1].delta.as_deref(), Some("It is"));
    assert_eq!(events[1].item_id.as_deref(), Some("msg_1"));
    assert_eq!(events[2].kind, EVENT_OUTPUT_TEXT_DONE);
    assert_eq!(events[2].text.as_deref(), Some("It is a cat."));
    assert_eq!(events[3].kind, EVENT_COMPLETED);
}

#[test]
fn marks_terminal_events() {
    let events = events();

    assert!(!events[0].is_terminal());
    assert!(!events[1].is_terminal());
    assert!(events[3].is_terminal());
}

#[test]
fn decodes_response_snapshot() {
    let events = events();
    let response = events[3].response.as_ref().expect("snapshot present");

    assert_eq!(response.id, "resp_1");
    assert_eq!(response.status.as_deref(), Some("completed"));
}

#[test]
fn keeps_unknown_event_fields() {
    let event = StreamEvent::from_data(
        r#"{"type":"response.custom","sequence_number":9,"opaque":{"a":1}}"#,
    )
    .expect("event decodes");

    assert_eq!(event.kind, "response.custom");
    assert!(event.extra.contains_key("opaque"));
}

#[test]
fn decodes_error_event_fields() {
    let event = StreamEvent::from_data(
        r#"{"type":"error","sequence_number":4,"code":"server_error","message":"boom","param":"input"}"#,
    )
    .expect("error event decodes");

    assert_eq!(event.kind, EVENT_ERROR);
    assert_eq!(event.sequence_number, Some(4));
    assert_eq!(event.code.as_deref(), Some("server_error"));
    assert_eq!(event.message.as_deref(), Some("boom"));
    assert_eq!(event.param.as_deref(), Some("input"));
}

#[test]
fn rejects_non_json_data() {
    assert!(StreamEvent::from_data("not json").is_err());
}
