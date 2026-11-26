# wireproto architecture and boundaries

English | [中文](zh-CN/architecture.md)

## Positioning

Wire-protocol codec library for AI model APIs. One set of protocol-native types serves clients and servers; the crate owns message bytes and leaves delivery to the caller.

## Scope

The crate owns:

- protocol-native request, response, event, and error types
- byte-level encode and decode for each supported protocol
- incremental SSE framing
- documented-constraint checks behind `validate()`

Clients, endpoints, authentication, routing, retries, metering, and session state belong to the embedding SDK or gateway. A consumer that needs a canonical model builds its own mapping layer on top of these types.

## Why this split

`lmkit` 0.1.1 shipped as an SDK: a `Provider` enum, a modality matrix, and `reqwest`. Two consumers vendored identical copies, `provider-relay` grew six thousand lines of its own codec, and three places tracked protocol evolution.

Conversational protocols differ in semantics, not field names: signed thinking blocks replay, `tool_result.is_error` carries meaning, cache usage has three shapes, `stop_reason` can be `refusal`, and unsupported parameters get dropped silently. A unifying model flattens all of that into `Value` and hands unpacking back to every caller.

The boundary follows from that: protocol-native types stay in their own modules, and the shared layer holds byte-level plumbing with no protocol semantics.

## Layering

```text
byte-level shared   sse / frame / body / error
protocol modules    chat_completions / responses / messages / gemini / openai_images / openai_audio
```

Dependencies flow one way: protocol modules use the shared layer, and the shared layer knows no protocol. Protocol modules stay independent of each other, which `tests/module_isolation.rs` enforces.

## Shared-layer admission

A capability enters the shared layer only when two or more protocols need it; otherwise it stays inside the protocol directory. This keeps the shared layer from growing into a second unified SDK.

Planned shared content:

- `sse`: SSE framing in both directions, an incremental decoder plus an encoder
- `frame`: `Text` / `Binary` frames shared by SSE and WebSocket
- `body`: `Json` / `Multipart` / `Bytes` request bodies
- `error`: codec-level errors such as JSON decode failures, missing fields, and constraint failures, with transport errors left out

## Protocol module template

Each protocol gets its own directory:

| file | content |
|:---|:---|
| `mod.rs` | `Request` / `Response` / content parts / protocol enumerations |
| `stream.rs` | `StreamEvent` and the accumulator; omitted when the protocol has no streaming |
| `error.rs` | the protocol's error body |
| `headers.rs` | header-name constants the specification requires |
| `validate.rs` | specification constraints, optional |
| `tests/` | fixture-driven tests |

Public entry names stay consistent: `Request`, `Response`, `StreamEvent`, `ErrorBody`, `validate`. Shapes vary per protocol; names do not.

## Data-model rules

- **serde derives directly.** Callers may use any JSON library.
- **Unknown fields survive.** Requests, responses, and error bodies carry `#[serde(flatten)] extra: Map<String, Value>`, preserved in both directions.
- **Enumerations keep room for spec growth.** Known values become constants, fields stay strings or use an `Unknown` variant, and a new specification value never rejects the whole message.
- **Decoding checks structure, not rules.** `from_slice` guarantees structure only; specification constraints live in `validate()`, so a gateway can accept a message first and judge it later.
- **base64 stays a string.** Inline image and audio payloads are not decoded here, which keeps the dependency set small.

## Naming and publishing

Crate name `wireproto`, repository `Zoranner/wireproto`, first version `0.1.0`. `lmkit` stays frozen at 0.1.1.

Transport crates arrive later as sibling repositories: `wireproto-http`, `wireproto-ws`, and `wireproto-axum`, each depending on `wireproto`. They move bytes, carry no protocol semantics, and hold no vendor endpoint or auth preset.

## Boundaries

The crate ends at the byte layer. Transport and connection pools, retries and backoff, vendor catalogs, capability matrices, default endpoints, cross-protocol conversion, embeddings, reranking, MCP, A2A, and realtime session state machines belong to the surrounding SDK or gateway. Realtime event encoding and ordering checks stay inside this crate.
