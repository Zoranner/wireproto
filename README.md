# wireproto

![wireproto](https://raw.githubusercontent.com/Zoranner/wireproto/HEAD/docs/assets/wireproto-header.svg)

[![crates.io](https://img.shields.io/crates/v/wireproto.svg)](https://crates.io/crates/wireproto)
[![downloads](https://img.shields.io/crates/d/wireproto.svg)](https://crates.io/crates/wireproto)
[![docs.rs](https://img.shields.io/docsrs/wireproto)](https://docs.rs/wireproto)
[![license](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![stars](https://img.shields.io/github/stars/Zoranner/wireproto)](https://github.com/Zoranner/wireproto)

English | [中文](README.zh-CN.md)

wireproto is a Rust codec library for AI model APIs.

OpenAI JSON bodies and SSE streams decode into typed messages, and the same types encode back to bytes. A client and a server share one set of types.

The crate follows the official protocol types. Consumer-specific compatibility stays in the consumer.

## Supported protocols

| Protocol | Module | Endpoint | Messages | Streaming |
|:---|:---|:---|:---|:---|
| OpenAI Chat Completions | `chat_completions` | `POST /chat/completions` | request, response, error body | SSE, ends with `[DONE]` |
| OpenAI Responses | `responses` | `POST /responses` | request, response, error body | SSE, closes on `response.completed`, `response.failed`, or `response.incomplete` |
| OpenAI Images | `openai_images` | `POST /images/generations` | request, response, error body | SSE, partial-image events and `image_generation.completed` |

Every fixture records its origin. Documentation-derived samples carry `.synthetic` in the file name; captured traffic carries no marker and is named with its source in the protocol's `tests/mod.rs`.

Anthropic Messages, Gemini, audio, and realtime sit on the [roadmap](docs/design/roadmap.md).

## Installation

```text
cargo add wireproto
```

The crate depends on `serde` with derive and on `serde_json`. All source is safe Rust.

## Usage

Decode a request and check the specification constraints:

```rust
use wireproto::protocols::chat_completions::{Request, validate};
use wireproto::Result;

fn main() -> Result<()> {
    let body = br#"{"model":"gpt-5.4","messages":[{"role":"user","content":"hi"}]}"#;
    let request = Request::from_slice(body)?;
    validate(&request)?;
    println!("{}", request.model);
    Ok(())
}
```

Rewrite a field and encode the message back:

```rust
use wireproto::protocols::chat_completions::{Request, validate};
use wireproto::Result;

fn main() -> Result<()> {
    let body = br#"{"model":"gpt-5.4","messages":[{"role":"user","content":"hi"}]}"#;
    let mut request = Request::from_slice(body)?;
    request.model = "gpt-5.4-mini".to_owned();
    validate(&request)?;
    let outgoing = request.to_vec()?;
    println!("{}", outgoing.len());
    Ok(())
}
```

Read a streamed response and assemble the result:

```rust
use wireproto::protocols::chat_completions::{StreamAccumulator, StreamEvent};
use wireproto::{sse, Result};

fn main() -> Result<()> {
    let transcript = r#"data: {"id":"chatcmpl-1","object":"chat.completion.chunk","created":1735689600,"model":"gpt-5.4","choices":[{"index":0,"delta":{"content":"Hi"},"finish_reason":null}]}

data: [DONE]

"#;

    let mut decoder = sse::Decoder::new();
    let mut accumulator = StreamAccumulator::new();
    for event in decoder.push(transcript.as_bytes())? {
        accumulator.push(&StreamEvent::from_event(&event)?);
    }
    let assembled = accumulator.finish();
    assert_eq!(assembled.choices[0].content, "Hi");
    Ok(())
}
```

Observe a body that contains fields outside the strict protocol model:

```rust
use wireproto::observe::{Captured, FieldState, Limits};
use wireproto::protocols::responses::{Request, observation};

let bytes = br#"{"model":"gpt-5.4","metadata":["upstream"]}"#;
let captured = Captured::borrowed(bytes);
let observed = observation::request(&captured, Limits::default());

assert_eq!(observed.field("model").unwrap().state(), FieldState::Decoded);
assert_eq!(observed.field("metadata").unwrap().state(), FieldState::TypeMismatch);
assert!(Request::from_slice(bytes).is_err());
```

Observation keeps the input available for forwarding and reports independent fields and their locations. Its result cannot be encoded. Sending a changed message still requires a strict protocol value and `validate()`.

Responses and individual stream-event JSON bodies use the same operations:

```rust
use wireproto::observe::{Captured, FieldState, Limits};
use wireproto::protocols::responses::observation;

let response = br#"{"id":"resp_1","metadata":["upstream"]}"#;
let captured = Captured::borrowed(response);
let observed = observation::response(&captured, Limits::default());
assert_eq!(observed.field("id").unwrap().state(), FieldState::Decoded);
assert_eq!(observed.field("output").unwrap().state(), FieldState::MissingRequired);

let event = br#"{"type":"response.created","response":{"id":"resp_1"}}"#;
let captured = Captured::borrowed(event);
let observed = observation::event(&captured, Limits::default());
assert_eq!(observed.field("kind").unwrap().state(), FieldState::Decoded);
```

For an SSE event, pass the interpreted `data` bytes to `observation::event`. The SSE decoder and event boundaries remain part of the stream layer.

Records can also be retained at the byte boundary before protocol decoding:

```rust
use wireproto::observe::Limits;
use wireproto::protocols::responses::observation;
use wireproto::sse::observation::Splitter;

let transcript = b"data: {\"type\":\"response.created\"}\n\n";
let mut splitter = Splitter::new(4096);
let mut records = Vec::new();
splitter.feed(transcript, |record| records.push(record));
assert_eq!(records[0].wire(), Some(transcript.as_slice()));
let data = records[0].data().unwrap().unwrap();
let captured = wireproto::observe::Captured::owned(data.into_bytes());
let event = observation::event(&captured, Limits::default());
assert_eq!(event.field("kind").unwrap().state(), wireproto::observe::FieldState::Decoded);
```

## Message fidelity

- Field names and enumeration values come from the official type definitions, and each module records its source and read date
- Fields the crate does not model stay in `extra` and retain their logical values; exact bytes, duplicate members, and number spellings are available through observation
- Known enumerations are `String` with `pub const` companions, so a value added to the specification later still decodes
- Inline image and audio data stays a base64 string

## Validation and errors

- `from_slice` checks structure only; `validate()` checks required non-empty fields and the ranges documented in each module's `validate()`
- `Error` separates JSON decode failures with their position, validation failures with the field name, and stream text that is not UTF-8, and implements `std::error::Error`

## Types

| Role | Types | Responsibility |
|:---|:---|:---|
| Messages | `Request` / `Response` / `ErrorBody` | Protocol-native fields; `from_slice` decodes, `to_vec` encodes |
| Stream event | `StreamEvent` | Turns one SSE event into a protocol event |
| Stream assembly | `chat_completions::StreamAccumulator` | Merges incremental fragments by index and returns the complete result |
| SSE framing | `sse::Decoder` / `sse::encode` | Decodes any slice boundary incrementally and writes standard `text/event-stream` |
| Frame | `frame::Frame` | `Text` and `Binary` frames shared by SSE and WebSocket |
| Observation | `observe::Captured` / `observe::Observation` | Retains bytes, reports independent field reads, and has no encoding entry |
| SSE observation | `sse::observation::Splitter` / `Record` | Retains wire records, reports retention limits, and interprets `data` without decoding a protocol event |
| Errors | `wireproto::Error` | JSON, UTF-8, and validation failures raised while decoding or checking a message |

The Images module names its message types `GenerationRequest` and `GenerationResponse`. Message types derive `Serialize` and `Deserialize`, so `serde_json::from_value` and `to_value` move them between the crate and an existing `Value` pipeline.

## Documentation

- [Architecture](docs/design/architecture.md): layering, boundaries, data-model rules, and consumer neutrality.
- [Roadmap](docs/design/roadmap.md): the current protocol surface and the next work.
- [Adding a protocol](docs/design/extending.md): steps from samples to tests.
- [Repository rules](AGENTS.md): implementation, documentation, and commit conventions.

## License

MIT, see [LICENSE](LICENSE).
