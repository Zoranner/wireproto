//! Image generation event stream decoding.

use crate::protocols::openai_images::{EVENT_COMPLETED, EVENT_PARTIAL_IMAGE, StreamEvent};
use crate::sse;

const TRANSCRIPT: &str = include_str!("fixtures/image_stream.synthetic.txt");

fn events() -> Vec<StreamEvent> {
    let mut decoder = sse::Decoder::new();
    let raw = decoder.push(TRANSCRIPT.as_bytes()).expect("stream decodes");
    raw.iter()
        .map(|event| StreamEvent::from_event(event).expect("event parses"))
        .collect()
}

#[test]
fn decodes_partial_and_completed_events() {
    let events = events();

    assert_eq!(events.len(), 2);
    assert_eq!(events[0].kind, EVENT_PARTIAL_IMAGE);
    assert_eq!(events[0].partial_image_index, Some(0));
    assert_eq!(events[0].output_format.as_deref(), Some("png"));
    assert!(
        events[0]
            .b64_json
            .as_deref()
            .is_some_and(|data| !data.is_empty())
    );
    assert!(!events[0].is_completed());

    assert_eq!(events[1].kind, EVENT_COMPLETED);
    assert!(events[1].is_completed());
    assert!(events[1].usage.is_some());
}

#[test]
fn keeps_unknown_fields() {
    let event = StreamEvent::from_data(
        r#"{"type":"image_generation.completed","b64_json":"aGVsbG8=","revised_prompt":"x"}"#,
    )
    .expect("event decodes");

    assert_eq!(
        event
            .extra
            .get("revised_prompt")
            .and_then(|value| value.as_str()),
        Some("x")
    );
}

#[test]
fn tolerates_unknown_event_type() {
    let event = StreamEvent::from_data(r#"{"type":"image_generation.queued"}"#)
        .expect("unknown event decodes");

    assert_eq!(event.kind, "image_generation.queued");
    assert!(!event.is_completed());
}

#[test]
fn rejects_non_json_data() {
    assert!(StreamEvent::from_data("not json").is_err());
}
