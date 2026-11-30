# Adding a protocol

English | [中文](zh-CN/extending.md)

Each step produces a checkable artifact.

## Record the specification source

- Name the official type definition or documentation page and the read date in the module docs
- A consumer's message shows that a surface is exercised; it does not define field shapes
- Record required fields, optional fields, ranges, and mutually exclusive parameters before writing types

## Capture real messages

- Prefer captured conforming traffic; one consumer's traffic is evidence, not the specification
- Store at least one success response, one stream transcript, and one error body under `src/protocols/<module>/tests/fixtures/`
- Captured traffic carries no marker and its filename appears with the source in `tests/mod.rs`
- Documentation-derived samples carry a `.synthetic` suffix, and `tests/mod.rs` states that they are not captured traffic
- The README states the fixture origin

## Create the directory and the minimal types

- Add `src/protocols/<module>/mod.rs` and register it in `src/protocols/mod.rs`
- Write `Request` / `Response` first, using the fixtures as the source; add `StreamEvent` when the protocol streams
- A module with one endpoint uses `Request` / `Response`; a module with several uses endpoint-specific names such as `GenerationRequest` and `EditRequest`
- Every request, response, and error body carries `#[serde(flatten)] pub extra: Map<String, Value>`
- Known values become `pub const`; fields stay `String` so new specification values keep decoding

## Add the error body, header constants, and validation

- `ErrorBody`: both the envelope and the detail carry `extra`, and detail fields use `Option` so partial bodies decode
- `headers.rs`: present only when the protocol defines header names the codec layer needs, such as `anthropic-version`
- `Authorization` and `Content-Type` belong to the transport layer
- `validate.rs`: required fields, ranges, and mutually exclusive parameters from the specification live here; `from_slice` keeps to structure. Each constraint has a test, and vendor policy stays outside

## Add the capability row

- Add one row to the README capability table with the module, endpoint, message types, and streaming columns
- Add a Cargo feature only when callers can meaningfully drop a protocol; a single always-on protocol needs none

## Add the test groups

- Round-trip: decode, encode, and decode again, then compare structures
- Byte-by-byte streaming: feed the same transcript one byte at a time and compare the event sequence with a whole-feed run; protocols without streaming skip this group and record why
- Rejection cases: invalid JSON, missing required fields, and non-UTF-8 bytes each land in the expected error; unknown values of known fields decode and re-encode unchanged
- Validation: each documented constraint has a boundary test; `from_slice` accepts the shape and `validate()` rejects the rule

## Review shared-layer admission

- Check whether the new protocol needs a capability that a second protocol already needs; promote it to `sse`, `frame`, `body`, or `error` only then
- A capability with one consumer stays in the protocol directory

## Final checks

- `cargo test --all-features`, including `tests/module_isolation.rs` and `tests/fixture_origin.rs`, which pick up the new protocol automatically
- `cargo fmt --all -- --check`
- `cargo clippy --all-targets --all-features -- -D warnings`
