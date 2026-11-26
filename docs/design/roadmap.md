# wireproto roadmap

English | [中文](zh-CN/roadmap.md)

## First stage

The first stage covers the three protocol families that OpenAI-compatible gateways exchange most often: chat completions, responses, and image generation. Each ships in both directions.

| module | inbound | outbound |
|:---|:---|:---|
| `chat_completions` | decode `/v1/chat/completions` requests, encode responses and SSE | encode upstream requests, decode responses and SSE |
| `responses` | decode `/v1/responses` requests, encode responses and event streams | the same in reverse |
| `openai_images` | decode `/v1/images/*` requests, encode results | the same in reverse |

Later stages add Anthropic Messages, Gemini, audio, and realtime.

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

This stage introduces the `body` shared module.

Done when the same criteria hold, plus structural equivalence against captured traffic fixtures.

The specification version is pinned before work starts and recorded in the module docs; a later specification version arrives as a new version number rather than an in-place semantic change.

### Consumer adoption

Deliverables: a gateway depends on `wireproto` and removes its local codecs for the supported protocols, while routing, authentication, metering, and its own request model stay in place.

Done when the same fixtures fed to both implementations agree on decoded structures, encoded bytes, and event sequences, the consumer test suite passes, and the local implementations leave no references behind.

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
