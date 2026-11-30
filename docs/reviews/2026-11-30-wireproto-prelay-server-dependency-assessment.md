# wireproto and prelay-server dependency assessment

## Scope

This review checks whether the current `wireproto` checkout can serve as the byte-layer codec dependency for `prelay-server`.

It does not assess business behavior, routing policy, deployment, or the complete engineering quality of `prelay-server`.

## Basis

- `wireproto` repository rules, architecture, roadmap, public modules, and current working tree.
- `prelay-server` at `32c6f45629dac33a5b4dbb5be9e5997d0f39401f`, version `0.8.0`, clean working tree.
- The published `wireproto` crate metadata on crates.io, read on 2026-11-30.
- The current `wireproto` checkout at `52fe5b900e3cf2d17ab477f06de95302daa6eb7e`, with uncommitted changes.

## Overall conclusion

`wireproto` is suitable as a typed byte-layer codec for the OpenAI Chat Completions, Responses, and Images generation endpoints.

It is not a drop-in dependency that can replace the current `prelay-server` protocol bridge.

`prelay-server` keeps raw `serde_json::Value` payloads for parts of its ingress, converts Responses and provider messages into its own `InternalRequest` and `InternalResponse`, translates Chat streams into Responses streams, records usage, and applies custom-tool compatibility. Those responsibilities are outside `wireproto` by design.

The practical integration is a consumer-owned adapter: decode bytes with `wireproto`, map protocol-native types into `prelay-server` types, and keep transport, canonical models, stream translation, and vendor policy in `prelay-server`.

The prelay-specific metadata and partial-snapshot cases do not justify changing `wireproto`; the consumer must decide how to handle non-conforming traffic. The concrete Responses response-schema mismatches found in this review are now fixed in the working tree. The remaining library-side release step is versioned packaging.

## Checks

`wireproto` checks on the current checkout passed:

```text
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-features
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --all-features
git diff --check
```

The test run passed 158 unit tests, 1 fixture-origin check, 1 module-isolation check, and 1 doc-test.

No `prelay-server` build or test run was performed because no dependency or implementation change was made, and the compatibility findings below come from current source inspection.

## Findings

### The current API has no consumable release artifact

Classification: release readiness, high.

`wireproto/Cargo.toml` still declares version `0.1.0`, while the current checkout has uncommitted breaking API changes.

The published crates.io release is `0.1.0`; `prelay-server/Cargo.toml` has no `wireproto` dependency.

Risk: a path dependency would point at a dirty development checkout, and a version dependency would not contain the reviewed API changes.

Recommendation: commit and publish the breaking API as `0.2.0`, then pin a normal version in `prelay-server`, or use a path or Git dependency pinned to a committed revision and document that temporary arrangement.

### Non-string metadata is accepted by current prelay tests but rejected by wireproto

Classification: consumer compatibility, high for direct typed ingress.

`wireproto` models Chat and Responses `metadata` as `BTreeMap<String, String>` at `src/protocols/chat_completions/mod.rs:177` and `src/protocols/responses/mod.rs:130`.

`prelay-server` has a native Responses test whose `metadata` value contains an array: `src/codec/providers/responses/tests.rs:20`.

Risk: decoding such a request with `wireproto::protocols::responses::Request::from_slice` fails during JSON deserialization before `validate()` runs.

Recommendation: keep the raw `Value` path for prelay extensions that intentionally accept non-conforming metadata, or move that data to a vendor-specific field before typed decoding.

The crate should not weaken the official string-map type for one consumer.

### Current prelay partial Responses snapshots are non-conforming

Classification: consumer test and specification compliance, medium.

The official `response.created` schema defines `response` as a full `Response`; the official generated type requires `id`, `created_at`, `object`, `model`, and `output`, read from `openai-python` on 2026-11-30.

`prelay-server`'s native Responses rewriter fixture sends `response.created` with only `id` and `status`, and `response.completed` without `object`, `created_at`, or `model` (`src/inbound/v1/responses/tests/fixtures/rewriting.rs:20` and `:26`).

Risk: feeding those current events through `StreamEvent::from_event` fails deserialization, but the fixture is not a conforming full-response snapshot.

Recommendation: keep the raw event `Value` path for stream rewriting, or make the fixture and upstream normalization provide conforming full responses. Do not make the complete `Response` type tolerant for this fixture.

### Responses response type alignment was completed in the working tree

Classification: protocol type alignment, resolved in the current working tree.

`Response.status` is now optional, `Response.instructions` accepts a string or input-item array through `Instructions`, and `parallel_tool_calls`, `tool_choice`, and `tools` now follow the official requiredness.

The synthetic response and stream fixtures now contain the required fields, and tests cover optional status, both instructions forms, and missing required tool fields.

A full audit of the remaining optional and unmodeled Responses fields is still a release gate; those fields remain preserved through `extra` for byte-layer forwarding.

### Canonical conversion and stream translation remain consumer responsibilities

Classification: architecture boundary, medium.

`prelay-server` converts provider messages into `InternalRequest` and `InternalResponse` (`src/codec/internal.rs:5` and `:34`), decodes Responses into that model (`src/codec/bridge/responses/decode.rs:9`), and has stateful SSE decoders and Chat-to-Responses translation under `src/codec/bridge/stream/`.

`wireproto` has no canonical model, no cross-protocol conversion, no usage recording, and no SSE keepalive or stream statistics.

Risk: using `wireproto` as a replacement for the whole bridge would duplicate or bypass prelay behavior.

Recommendation: add a thin `wireproto` adapter at the byte boundary, then keep the existing prelay conversion, recording, and streaming pipeline. Use `wireproto::sse::Decoder` only for framing where it replaces the local line splitter.

### The models endpoint is outside wireproto's current protocol surface

Classification: coverage gap, medium.

`prelay-server` exposes `/v1/models` through its local `ModelsResponse` and `ModelEntry` types (`src/inbound/v1/models.rs:14-20`).

`wireproto` currently exposes Chat Completions, Responses, and Images generation modules only.

Risk: `wireproto` cannot be the sole byte-layer codec for every current `/v1` route unless a models module is added.

Recommendation: keep the models response local, or add an official-specification-backed models module when it has enough stable behavior to justify a separate protocol surface.

### Type ranges and requiredness require an explicit mapping layer

Classification: integration risk, low.

`prelay-server` stores `max_tokens` and `max_output_tokens` as `i64`; `wireproto` uses `u32` for Chat token limits and Responses token limits.

`wireproto` allows Responses `model` and `input` to be absent, while the current prelay bridge requires `model` and applies its own input policy.

`prelay-server` reads `stream_options.include_usage` for its streaming usage behavior, while the official Responses type exposes it as an extension that `wireproto` preserves in `extra`.

Risk: direct field assignment is not a valid adapter design; the consumer needs validation and range conversion.

Recommendation: put field mapping and prelay-specific checks in one adapter module, with tests for absent fields, large numeric values, and stream option extensions.

## Integration recommendation

- Release or pin a specific `wireproto` revision before adding the dependency.
- Complete the remaining Responses response-schema audit before the release.
- Keep the current prelay transport, routing, canonical models, stream translation, recording, and vendor compatibility.
- Use typed `wireproto` request and response types where they match the current payload policy.
- Preserve the raw payload path for non-conforming extensions and partial provider snapshots.
- Add integration fixtures for nested metadata, custom tools, conversation, `stream_options`, and partial Responses events.
- Add the models endpoint only if it has an official surface and a second real consumer; otherwise leave it in prelay.

## Priority

1. Publish or pin the reviewed `wireproto` API and add a reproducible dependency entry.
2. Complete the remaining Responses response-schema audit before release.
3. Decide whether non-string metadata remains a prelay extension or is rejected at ingress.
4. Keep raw rewriting for the current partial Responses fixtures, or normalize them to conforming full response snapshots.
5. Introduce the prelay-owned adapter and integration tests.
6. Reassess models-endpoint coverage after the adapter is stable.
