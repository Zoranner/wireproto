//! Event stream decoding and the accumulator.

use crate::protocols::chat_completions::{StreamAccumulator, StreamEvent};
use crate::sse;

const TRANSCRIPT: &str = include_str!("fixtures/completion_stream.synthetic.txt");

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

    assert_eq!(events.len(), 7);
    match &events[0] {
        StreamEvent::Chunk(chunk) => {
            assert_eq!(chunk.object, "chat.completion.chunk");
            assert_eq!(chunk.choices[0].delta.role.as_deref(), Some("assistant"));
        }
        StreamEvent::Done => panic!("first event is a chunk"),
    }
    assert_eq!(events[6], StreamEvent::Done);
}

#[test]
fn accumulates_content_usage_and_done() {
    let mut accumulator = StreamAccumulator::new();
    for event in events() {
        accumulator.push(&event);
    }
    let done = accumulator.is_done();
    let assembled = accumulator.finish();

    assert!(done);
    assert_eq!(assembled.id.as_deref(), Some("chatcmpl-1"));
    assert_eq!(assembled.model.as_deref(), Some("gpt-5.4"));
    assert_eq!(assembled.choices.len(), 1);
    assert_eq!(assembled.choices[0].content, "Hello");
    assert_eq!(
        assembled.choices[0].finish_reason.as_deref(),
        Some("tool_calls")
    );
    assert_eq!(
        assembled.usage.as_ref().map(|usage| usage.total_tokens),
        Some(15)
    );
}

#[test]
fn accumulates_tool_call_fragments() {
    let mut accumulator = StreamAccumulator::new();
    for event in events() {
        accumulator.push(&event);
    }
    let assembled = accumulator.finish();
    let calls = &assembled.choices[0].tool_calls;

    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].id.as_deref(), Some("call_1"));
    assert_eq!(calls[0].name.as_deref(), Some("lookup"));
    assert_eq!(calls[0].arguments, "{\"q\":\"cat\"}");
}

#[test]
fn ignores_chunk_without_choices() {
    let mut accumulator = StreamAccumulator::new();
    for event in events() {
        accumulator.push(&event);
    }
    let assembled = accumulator.finish();

    assert_eq!(assembled.choices.len(), 1);
}

#[test]
fn done_event_only_sets_flag() {
    let mut accumulator = StreamAccumulator::new();
    accumulator.push(&StreamEvent::Done);
    let assembled = accumulator.finish();

    assert!(assembled.choices.is_empty());
    assert!(assembled.id.is_none());
}
