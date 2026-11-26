//! Incremental SSE (`text/event-stream`) framing.
//!
//! The rules follow WHATWG HTML Standard 9.2.5 "Parsing an event stream" and 9.2.6
//! "Interpreting an event stream", read on 2026-11-26:
//!
//! - one leading BOM is stripped; a line ends with CRLF, CR, or LF
//! - a line starting with a colon is a comment; the field name and value split at the
//!   first colon, and one leading space is removed from the value
//! - each `data` line appends its value plus one LF; a blank line dispatches the event;
//!   an event without `data` is not dispatched
//! - an `id` containing NUL is ignored; `retry` accepts ASCII digits only; unknown
//!   fields are ignored
//! - an event not closed by a blank line at end of stream is not dispatched
//!
//! The module knows no protocol semantics; terminators such as `[DONE]` belong to the
//! protocol module.

use std::str;

use crate::error::{Error, Result};
use crate::frame::Frame;

const BOM: [u8; 3] = [0xEF, 0xBB, 0xBF];

/// A dispatched SSE event.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Event {
    /// The `event` field. When absent the specification treats it as `message`; it stays `None` here.
    pub event: Option<String>,
    /// The `data` field. Multiple lines are joined with LF, without the trailing LF.
    pub data: String,
    /// The most recent `id` value, kept across events.
    pub id: Option<String>,
    /// The most recent `retry` value. It is a stream-level setting carried with each event.
    pub retry: Option<u64>,
}

impl Event {
    /// Wraps the event payload in a text frame.
    pub fn into_frame(self) -> Frame {
        Frame::Text(self.data)
    }
}

/// Incremental SSE decoder.
#[derive(Debug, Default)]
pub struct Decoder {
    buffer: Vec<u8>,
    data: String,
    event: Option<String>,
    last_id: Option<String>,
    retry: Option<u64>,
    bom_checked: bool,
}

impl Decoder {
    /// Creates a decoder.
    pub fn new() -> Self {
        Self::default()
    }

    /// Feeds bytes and returns the events that can be dispatched now.
    ///
    /// Event boundaries need not align with the chunk; any slice boundary frames correctly.
    pub fn push(&mut self, chunk: &[u8]) -> Result<Vec<Event>> {
        self.buffer.extend_from_slice(chunk);
        self.strip_bom();

        let mut events = Vec::new();
        while let Some((end, next)) = self.next_boundary() {
            let line = self.buffer[..end].to_vec();
            self.buffer.drain(..next);
            self.process_line(&line, &mut events)?;
        }
        Ok(events)
    }

    /// Ends the stream. Events not closed by a blank line are discarded, as the specification requires.
    pub fn finish(&mut self) -> Result<Vec<Event>> {
        self.strip_bom();

        let mut events = Vec::new();
        if self.buffer.last() == Some(&b'\r') {
            let end = self.buffer.len() - 1;
            let line = self.buffer[..end].to_vec();
            self.buffer.clear();
            self.process_line(&line, &mut events)?;
        }

        self.buffer.clear();
        self.data.clear();
        self.event = None;
        Ok(events)
    }

    fn strip_bom(&mut self) {
        if self.bom_checked {
            return;
        }
        if self.buffer.len() >= BOM.len() {
            if self.buffer.starts_with(&BOM) {
                self.buffer.drain(..BOM.len());
            }
            self.bom_checked = true;
        } else if !BOM.starts_with(&self.buffer) {
            self.bom_checked = true;
        }
    }

    fn next_boundary(&self) -> Option<(usize, usize)> {
        for (index, byte) in self.buffer.iter().enumerate() {
            match byte {
                b'\n' => return Some((index, index + 1)),
                b'\r' => {
                    if index + 1 < self.buffer.len() {
                        let next = index + 1 + usize::from(self.buffer[index + 1] == b'\n');
                        return Some((index, next));
                    }
                    return None;
                }
                _ => {}
            }
        }
        None
    }

    fn process_line(&mut self, line: &[u8], events: &mut Vec<Event>) -> Result<()> {
        let line = str::from_utf8(line).map_err(Error::Utf8)?;

        if line.is_empty() {
            self.dispatch(events);
            return Ok(());
        }
        if line.starts_with(':') {
            return Ok(());
        }

        let (field, value) = match line.find(':') {
            Some(index) => {
                let value = &line[index + 1..];
                let value = value.strip_prefix(' ').unwrap_or(value);
                (&line[..index], value)
            }
            None => (line, ""),
        };

        match field {
            "data" => {
                self.data.push_str(value);
                self.data.push('\n');
            }
            "event" => self.event = Some(value.to_owned()),
            "id" => {
                if !value.contains('\0') {
                    self.last_id = Some(value.to_owned());
                }
            }
            "retry" if !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit()) => {
                self.retry = value.parse().ok();
            }
            _ => {}
        }

        Ok(())
    }

    fn dispatch(&mut self, events: &mut Vec<Event>) {
        if self.data.is_empty() {
            self.event = None;
            return;
        }

        let mut data = std::mem::take(&mut self.data);
        if data.ends_with('\n') {
            data.pop();
        }
        events.push(Event {
            event: self.event.take(),
            data,
            id: self.last_id.clone(),
            retry: self.retry,
        });
    }
}

/// Encodes an event as SSE text.
pub fn encode(event: &Event) -> String {
    let mut out = String::new();
    if let Some(name) = &event.event {
        out.push_str("event: ");
        out.push_str(name);
        out.push('\n');
    }
    for line in event.data.split('\n') {
        out.push_str("data: ");
        out.push_str(line);
        out.push('\n');
    }
    if let Some(id) = &event.id {
        out.push_str("id: ");
        out.push_str(id);
        out.push('\n');
    }
    if let Some(retry) = event.retry {
        out.push_str("retry: ");
        out.push_str(&retry.to_string());
        out.push('\n');
    }
    out.push('\n');
    out
}

#[cfg(test)]
mod tests {
    use super::{Decoder, Event, encode};

    const TRANSCRIPT: &str =
        "event: delta\ndata: {\"a\":1}\ndata: tail\nid: 7\nretry: 1500\n\ndata: [DONE]\n\n";

    fn decode_all(bytes: &[u8]) -> Vec<Event> {
        let mut decoder = Decoder::new();
        let mut events = decoder.push(bytes).expect("stream decodes");
        events.extend(decoder.finish().expect("stream finishes"));
        events
    }

    #[test]
    fn decodes_whole_stream() {
        let events = decode_all(TRANSCRIPT.as_bytes());

        assert_eq!(events.len(), 2);
        assert_eq!(events[0].event.as_deref(), Some("delta"));
        assert_eq!(events[0].data, "{\"a\":1}\ntail");
        assert_eq!(events[0].id.as_deref(), Some("7"));
        assert_eq!(events[0].retry, Some(1500));
        assert_eq!(events[1].data, "[DONE]");
        assert_eq!(events[1].id.as_deref(), Some("7"));
    }

    #[test]
    fn byte_by_byte_matches_whole_feed() {
        let expected = decode_all(TRANSCRIPT.as_bytes());
        let mut decoder = Decoder::new();
        let mut events = Vec::new();
        for byte in TRANSCRIPT.as_bytes() {
            events.extend(decoder.push(&[*byte]).expect("byte decodes"));
        }
        events.extend(decoder.finish().expect("stream finishes"));

        assert_eq!(events, expected);
    }

    #[test]
    fn accepts_all_line_endings() {
        let lf = decode_all(b"data: a\n\n");
        let crlf = decode_all(b"data: a\r\n\r\n");
        let cr = decode_all(b"data: a\r\r");

        assert_eq!(lf.len(), 1);
        assert_eq!(lf, crlf);
        assert_eq!(lf, cr);
    }

    #[test]
    fn ignores_comments_and_unknown_fields() {
        let events = decode_all(b": keep-alive\nfoo: bar\ndata: a\n\n");

        assert_eq!(events.len(), 1);
        assert_eq!(events[0].data, "a");
    }

    #[test]
    fn joins_multiple_data_lines_with_lf() {
        let events = decode_all(b"data: one\ndata: two\n\n");

        assert_eq!(events[0].data, "one\ntwo");
    }

    #[test]
    fn skips_events_without_data() {
        let events = decode_all(b"event: ping\n\ndata: a\n\n");

        assert_eq!(events.len(), 1);
        assert_eq!(events[0].data, "a");
    }

    #[test]
    fn strips_one_leading_bom() {
        let events = decode_all(b"\xEF\xBB\xBFdata: a\n\n");

        assert_eq!(events.len(), 1);
        assert_eq!(events[0].data, "a");
    }

    #[test]
    fn drops_incomplete_event_at_eof() {
        let mut decoder = Decoder::new();
        let events = decoder.push(b"data: a\n").expect("partial stream decodes");
        let tail = decoder.finish().expect("stream finishes");

        assert!(events.is_empty());
        assert!(tail.is_empty());
    }

    #[test]
    fn rejects_invalid_utf8() {
        let mut decoder = Decoder::new();
        let error = decoder.push(&[0xFF, b'\n']).expect_err("invalid utf-8");

        assert!(matches!(error, crate::Error::Utf8(_)));
    }

    #[test]
    fn encode_round_trips_through_decoder() {
        let event = Event {
            event: Some("delta".to_owned()),
            data: "one\ntwo".to_owned(),
            id: Some("42".to_owned()),
            retry: Some(3000),
        };
        let encoded = encode(&event);
        let decoded = decode_all(encoded.as_bytes());

        assert_eq!(decoded.len(), 1);
        assert_eq!(decoded[0], event);
    }

    #[test]
    fn encodes_empty_data_as_single_data_line() {
        let event = Event::default();
        let encoded = encode(&event);

        assert_eq!(encoded, "data: \n\n");
        assert_eq!(decode_all(encoded.as_bytes())[0].data, "");
    }
}
