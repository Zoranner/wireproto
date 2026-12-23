# wireproto architecture and boundaries

English | [中文](zh-CN/architecture.md)

## Position

Wire-protocol codec library for AI model APIs. The crate owns message bytes; the caller owns delivery.

## Specification and consumer neutrality

Official type definitions and conforming traffic define the surface. A consumer's needs can show which part of the surface is exercised; they do not change field shapes, requiredness, or validation.

A consumer that needs different tolerance or a vendor-specific field keeps that policy outside the crate.

## Layering

```text
byte-level shared   sse / frame / body / error
protocol modules    chat_completions / responses / messages / gemini / openai_images / openai_audio
```

Dependencies flow one way: protocol modules use the shared layer, and the shared layer knows no protocol. Protocol modules stay independent of each other, which `tests/module_isolation.rs` enforces.

## Observation

Strict decoding and observation have separate results. Strict types, `from_slice`, `validate`, and encoding define protocol conformance. Observation retains bytes, locates JSON members, and reports independent field reads and constraints without requiring a complete protocol value. An observation result has no protocol encoding entry.

Model declarations generate field presence, names, types, unknown-field ownership, and constraint entry points while Serde derives remain the serialization and deserialization implementation. A field observation invokes the same Rust field type's `Deserialize` implementation on that field's exact JSON range. Transforms that need their complete parent object remain available only through strict decoding and as retained text through observation.

Exact bytes mean the bytes delivered to the observation boundary. Interpreted payloads such as the joined data of an SSE event have their own range and origin; they are not presented as one exact slice of the input stream. Observation limits affect analysis or retention only. Strict decoding and opaque forwarding do not inherit those limits.

## Shared-layer admission

A capability enters the shared layer only when two or more protocols need it; otherwise it stays inside the protocol directory.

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
| `stream.rs` | `StreamEvent`; includes an accumulator only when the terminal event does not carry the complete result |
| `error.rs` | the protocol's error body |
| `headers.rs` | header-name constants owned by the protocol; omitted when transport owns them |
| `validate.rs` | specification constraints, optional |
| `tests/` | fixture-driven tests |

The OpenAI surface is specified in `docs/specs/2026-12-03-openai-protocol-surface-design.md`.

Public entry names stay consistent: `Request`, `Response`, `StreamEvent`, `ErrorBody`, `validate`. Shapes vary per protocol; names do not.

## Data-model rules

- **serde derives directly.** Callers may use any JSON library.
- **Unknown fields survive.** Requests, responses, and error bodies carry `#[serde(flatten)] extra: Map<String, Value>`, preserved in both directions.
- **Enumerations keep room for spec growth.** Known values become constants, fields stay strings or use an `Unknown` variant, and a new specification value never rejects the whole message.
- **Decoding checks structure, not rules.** `from_slice` guarantees structure only; specification constraints live in `validate()`, so a gateway can accept a message first and judge it later.
- **base64 stays a string.** Inline image and audio payloads stay base64 strings.

## Boundaries

The crate covers protocol-native request, response, event, and error types, byte-level encode and decode for each supported protocol, incremental SSE framing, and the constraint checks behind `validate()`. Transport and connection pools, retries and backoff, authentication, routing, metering, session state, vendor catalogs, capability matrices, default endpoints, canonical models, cross-protocol conversion, embeddings, reranking, MCP, A2A, and realtime session state machines belong to the surrounding SDK or gateway. Realtime event encoding and ordering checks stay inside this crate.
