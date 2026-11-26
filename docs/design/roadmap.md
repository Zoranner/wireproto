# wireproto roadmap

English | [中文](zh-CN/roadmap.md)

## First stage

Scope follows the protocol surface `provider-relay` already has.

Evidence: `prelay-protocol`'s `ProviderProtocol` has `ChatCompletions`, `Responses`, and `ImagesGenerations`; `prelay-server`'s inbound tree is `inbound/v1/{chat, responses, images, models}` with no `messages`.

The first stage therefore covers three protocols, each in both directions.

| module | inbound | outbound |
|:---|:---|:---|
| `chat_completions` | decode `/v1/chat/completions` requests, encode responses and SSE | encode upstream requests, decode responses and SSE |
| `responses` | decode `/v1/responses` requests, encode responses and event streams | the same in reverse |
| `openai_images` | decode `/v1/images/*` requests, encode results | the same in reverse |

`messages`, `gemini`, audio, and realtime sit outside prelay's current protocol surface, so they follow later.

## Milestones

### Skeleton and template

Deliverables:

- the crate and its protocol directory template
- `openai_images` with `/images/generations` only, JSON request and response
- a fixture-driven test setup
- format, clippy, and test checks in the release flow
- a protocol-isolation check: an occurrence of `protocols::<b>` inside `protocols/<a>` fails

This stage covers only `/images/generations` with a JSON request and response. The `sse`, `frame`, and `body` shared modules arrive with the second consumer, and multipart plus `/images/edits` follow in later stages.

Done when the checks pass, round-trip and unknown-field cases pass, and the documented steps produce a new protocol.

### chat_completions

Deliverables: messages and content parts (text, image, audio, file), tool definitions and `tool_calls`, sampling parameters, `extra`, SSE in both directions, delta and tool-call accumulation, error bodies, and documented constants.

This stage introduces `sse` and `frame`, as chat and responses both stream.

Done when fixture round-trips pass, a one-byte feed of the same transcript matches a whole feed, and invalid JSON, missing required fields, and unknown enumeration values each land in the expected error.

### responses

Deliverables: input items, output items, tool calls, reasoning items, event streams, and error bodies.

This stage extracts the `body` shared module, since the request body shape is validated by responses and by the image and audio work that follows.

Done when the same criteria hold, plus structural equivalence against the fixtures `provider-relay` already uses.

The specification version is pinned before work starts and recorded in the module docs; a later specification version arrives as a new version number rather than an in-place semantic change.

### prelay migration

Deliverables: `provider-relay` depends on `wireproto`, and `codec/providers/{chat_completions,responses}` plus the image codec are removed. `codec/bridge/*`, the capability matrix, routing, authentication, and metering stay.

Done when the same fixtures fed to both implementations agree on decoded structures, encoded bytes, and event sequences, the `provider-relay` test suite passes, and the local implementations leave no references behind.

## Later stages

| stage | content | prerequisite |
|:---|:---|:---|
| Additional conversational protocols | `messages` (Anthropic), `gemini` (`generateContent`, including image and audio parts) | none, parallel work |
| Audio | `openai_audio`: transcription (multipart request) and synthesis (binary response) | the `body` abstraction is stable |
| Realtime audio | event enumerations, text and binary frames, ordering checks | the `frame` abstraction is stable |
| Transport | `wireproto-http`, `wireproto-ws`, `wireproto-axum` | the same send code appears in a third repository |
| Conformance | adapters for the Open Responses conformance suite | `responses` is stable |

## Adding a protocol

1. Capture real messages: at least one success response, one stream transcript, and one error body, stored as fixtures
2. Create the directory and write `Request` / `Response` / `StreamEvent` from the fixtures
3. Write `ErrorBody`, header constants, and `validate`
4. Add the protocol row to the README capability table
5. Add three test groups: round-trip, byte-by-byte streaming, and rejection cases
6. Check whether a second protocol now needs a shared capability; promote only then

## Open questions

These need confirmation against official documentation before they enter types:

- Gemini image and audio output fields such as `responseModalities` and `speechConfig`
- Realtime event names and frame types for OpenAI Realtime and Gemini Live
- Whether `openai_images` streams partial images and, if so, the event shape
- Which immutable version of Open Responses to target

## Boundaries

Embeddings, reranking, MCP, A2A, vendor abstraction, cross-protocol conversion, session management, and retry policy stay with the surrounding SDK or gateway.
