# wireproto

Wire-protocol codecs for LLM APIs: bytes in, bytes out, no I/O.

`wireproto` decodes and encodes the wire formats used by AI model APIs so that clients and servers share one set of protocol-native types. Callers hand it a request body or a response stream and get typed structures back; sending, authenticating, and routing stay with the caller.

## Scope

The crate owns one layer:

- byte-level decoding and encoding for each supported protocol
- protocol-native request, response, event, and error types
- incremental SSE framing
- documented-constraint checks behind `validate()`

HTTP, TLS, authentication, routing, retries, metering, and session state belong to the transport layer and to the gateway that embeds this crate. A gateway that needs a canonical model builds its mapping layer on top of these types.

## Installation

```text
cargo add wireproto
```

## Protocols

| Protocol | Endpoint | Inbound | Outbound | Streaming |
|:---|:---|:---|:---|:---|
| `chat_completions` | `POST /chat/completions` | request decode, response encode | request encode, response decode | SSE |
| `responses` | `POST /responses` | request decode, response encode | request encode, response decode | SSE |
| `openai_images` | `POST /images/generations` | request decode, response encode | request encode, response decode | SSE (partial images) |

Shared layers: `sse` for incremental event-stream framing and `frame` for text and binary frames.

`responses` models the stable core: messages, function calls, reasoning items, usage, and error bodies. Entries such as shell, MCP, and apply_patch calls are preserved through the `extra` maps.

The [roadmap](docs/design/roadmap.md) covers the next protocols: Anthropic Messages, Gemini, audio, realtime, `/images/edits`, and multipart bodies.

## Usage

Decode a request and apply the documented constraints:

```rust
use wireproto::protocols::chat_completions::{Request, validate};

let body = br#"{"model":"gpt-5.4","messages":[{"role":"user","content":"hi"}]}"#;
let request = Request::from_slice(body)?;
validate(&request)?;
```

Consume a streamed response:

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

Types derive serde directly, so any JSON library works:

```rust
let request: wireproto::protocols::chat_completions::Request =
    serde_json::from_value(value)?;
```

## Design principles

- **Bytes are the contract.** The crate maps bytes to protocol-native types and back. The public API is typed; `serde_json::Value` stays a caller-side intermediate representation, apart from the `extra` maps.
- **Protocol-native.** Each protocol keeps its own field names and semantics; canonical models and cross-protocol conversion stay outside the crate.
- **Tolerant decode, explicit validation.** Decoding only enforces structure. Documented constraints live in `validate()`. Unknown fields are preserved in both directions, and known enumerations are `String` plus constants so that new specification values never break decoding.
- **Shared code needs two consumers.** A capability moves into `sse`, `frame`, or `body` only when a second protocol needs it.
- **Minimal dependencies.** `serde` and `serde_json` only.

## Validation status

| Protocol | Evidence |
|:---|:---|
| `responses` | Official type definitions plus production traffic through `provider-relay` |
| `chat_completions` | Official type definitions plus synthetic fixtures, no production traffic yet |
| `openai_images` | Official type definitions plus synthetic fixtures, no production traffic yet |

Official type definitions are checked field by field against the `openai-python` types generated from the OpenAPI specification. Synthetic fixtures prove the codec is self-consistent; they do not prove agreement with a live upstream.

## Fixtures

Files under `src/protocols/*/tests/fixtures/` are either captured traffic or documentation-derived samples. Documentation-derived samples carry a `.synthetic` marker; replace them with captured traffic when it becomes available.

## Releases

Pushing a `vX.Y.Z` tag runs `.github/workflows/release.yml`: format, clippy, and tests first, then a check that the tag version matches `Cargo.toml`, then a publish to crates.io. The repository has no always-on CI; checks run as part of the release.

## Documentation

- [Design boundaries](docs/design/architecture.md)
- [Roadmap](docs/design/roadmap.md)
- [Adding a protocol](docs/design/extension.md)
- [Repository rules](AGENTS.md)

Chinese editions live next to the English sources: [README](README.zh-CN.md), [repository rules](AGENTS.zh-CN.md), and `*.zh-CN.md` for each design document.

## License

MIT
