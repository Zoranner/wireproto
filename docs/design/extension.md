# Adding a protocol

English | [中文](zh-CN/extension.md)

These steps follow the roadmap's protocol checklist and produce a checkable artifact at each stage.

## Capture real messages

- Store at least one success response, one stream transcript, and one error body under `src/protocols/<module>/tests/fixtures/`
- Captured traffic carries no marker; documentation-derived samples carry a `.synthetic` suffix
- State the fixture origin in `tests/mod.rs` and in the README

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
- `validate.rs`: required fields, ranges, and mutually exclusive parameters live here; `from_slice` keeps to structure

## Add the capability row

- Add one row to the README capability table with the endpoint, inbound, outbound, and streaming columns
- Add a Cargo feature only when callers can meaningfully drop a protocol; a single always-on protocol needs none

## Add the three test groups

- Round-trip: decode, encode, and decode again, then compare structures
- Byte-by-byte streaming: feed the same transcript one byte at a time and compare the event sequence with a whole-feed run; protocols without streaming skip this group and record why
- Rejection cases: invalid JSON, missing required fields, and non-UTF-8 bytes each land in the expected error; unknown values of known fields decode and re-encode unchanged

## Review shared-layer admission

- Check whether the new protocol needs a capability that a second protocol already needs; promote it to `sse`, `frame`, `body`, or `error` only then
- A capability with one consumer stays in the protocol directory

## Final checks

- `cargo test --all-features`, including `tests/module_isolation.rs`, which picks up the new protocol automatically
- `cargo fmt --all -- --check`
- `cargo clippy --all-targets --all-features -- -D warnings`
