# wireproto roadmap

English | [中文](zh-CN/roadmap.md)

## Protocol surface

| module | endpoints | directions | streaming |
|:---|:---|:---|:---|
| `chat_completions` | `/v1/chat/completions` | encode and decode | SSE |
| `responses` | `/v1/responses` | encode and decode | SSE |
| `openai_images` | `/v1/images/generations` | encode and decode | SSE |

## Next

| work | content | prerequisite |
|:---|:---|:---|
| Anthropic Messages | `messages` protocol | none |
| Gemini | `generateContent`, including image and audio parts | none |
| Audio | `openai_audio`: transcription and synthesis | the `body` abstraction |
| Realtime | event types, text and binary frames, ordering checks | the `frame` abstraction |
| Transport | `wireproto-http`, `wireproto-ws`, `wireproto-axum` | repeated send code across consumers |
| Consumer validation | a consumer depends on the crate and validates the surface; the crate does not reshape itself around one consumer | the supported protocols are stable |
| Conformance | adapters for the Open Responses suite | `responses` is stable |

## Open questions

These need confirmation against official documentation before they enter types:

- Gemini image and audio output fields such as `responseModalities` and `speechConfig`
- Realtime event names and frame types for OpenAI Realtime and Gemini Live
- Which immutable version of Open Responses to target
