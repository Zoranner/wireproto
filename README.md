# wireproto

Wire-protocol codecs for LLM APIs: bytes in, bytes out, no I/O.

`wireproto` turns the JSON and SSE payloads of LLM APIs into typed Rust values and back into bytes. Clients and servers share the same protocol-native types, each protocol keeps its own field names and semantics, and the crate works with the bytes you already have.

## Features

- Request, response, error, and streaming event types for every supported protocol
- Plain serde types: any JSON library works, and unknown fields survive a round trip
- Structural decoding, with `validate()` for the constraints a protocol requires
- Incremental SSE framing that accepts any chunk boundary
- Two dependencies: `serde` and `serde_json`

## Supported protocols

| Protocol | Endpoint | Request | Response | Streaming |
|:---|:---|:---|:---|:---|
| OpenAI Chat Completions | `POST /chat/completions` | decode, encode | decode, encode | SSE |
| OpenAI Responses | `POST /responses` | decode, encode | decode, encode | SSE |
| OpenAI Images | `POST /images/generations` | decode, encode | decode, encode | SSE |

## Installation

```text
cargo add wireproto
```

## Quick start

Decode a request and apply the constraints the protocol requires:

```rust
use wireproto::protocols::chat_completions::{Request, validate};

let body = br#"{"model":"gpt-5.4","messages":[{"role":"user","content":"hi"}]}"#;
let request = Request::from_slice(body)?;
validate(&request)?;
```

Read a streamed response:

```rust
use wireproto::protocols::chat_completions::{StreamAccumulator, StreamEvent};
use wireproto::sse;

let mut decoder = sse::Decoder::new();
let mut accumulator = StreamAccumulator::new();
for event in decoder.push(chunk)? {
    accumulator.push(&StreamEvent::from_event(&event)?);
}
let assembled = accumulator.finish();
```

Every type derives `Serialize` and `Deserialize`, so any JSON library works:

```rust
let request: wireproto::protocols::chat_completions::Request =
    serde_json::from_value(value)?;
```

## How decoding behaves

- `from_slice` enforces structure; `validate()` applies the constraints the protocol documents
- Unknown fields round-trip in both directions through `extra`
- Known values are strings with `pub const` helpers, so values added by an API keep decoding
- Inline image and audio data stay base64 strings

## Roadmap

Next protocols: Anthropic Messages, Gemini, audio, realtime, and image edits with multipart bodies.

## Documentation

- [Architecture](docs/design/architecture.md)
- [Roadmap](docs/design/roadmap.md)
- [Adding a protocol](docs/design/extension.md)
- [Repository rules](AGENTS.md)

Chinese editions sit next to the English sources: [README](README.zh-CN.md), [repository rules](AGENTS.zh-CN.md), and `*.zh-CN.md` for each design document.

## License

MIT
