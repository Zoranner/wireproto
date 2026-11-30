# wireproto repository rules

This file is the standing rule set for the repository. Read it before changing code, documentation, tests, or dependencies, then read `docs/design/architecture.md` for boundaries and layering and `docs/design/roadmap.md` for scope and sequencing. When the three disagree, stop and report instead of choosing a direction.

## Positioning

Wire-protocol codecs for AI model APIs: bytes in, bytes out, with one set of protocol-native types shared by clients and servers. The crate occupies the byte layer; transport and gateway responsibilities stay with the caller. `docs/design/architecture.md` records the reasoning.

## Design principles

### Bytes are the contract

The crate maps bytes to types and back. The public API stays typed; `serde_json::Value` is a caller-side intermediate representation, and `#[serde(flatten)] extra` is the documented exception. A caller that already holds a `Value` converts it with `serde_json::from_value`.

### Protocol-native

Each protocol keeps its own field names and semantics. Canonical models and cross-protocol conversion live in the consumer, which builds that mapping layer outside this crate.

### Tolerant decode, explicit validation

- `from_slice` enforces structure only; documented constraints (required fields, ranges, mutually exclusive parameters) live in `validate()`
- unknown fields survive in both directions, and an absent known field stays absent
- known values are `String` plus `pub const`, so new specification values keep decoding
- error bodies from upstreams and gateways use `Option` fields, so a partial body still decodes

### Shared code needs two consumers

A capability enters `sse`, `frame`, `body`, or `error` only when a second protocol needs it. Single-consumer convenience stays inside the protocol directory.

### Dependencies are a commitment

`serde` (derive) and `serde_json` form the dependency set. A new dependency needs a protocol-level reason written in the commit body. `Display` and `std::error::Error` are implemented directly, and network, runtime, and encoding crates stay out.

### Official specifications first

- field names come from official type definitions or captured traffic, and module docs record the source plus the read date
- consumer code shows whether a specification surface is in use; field shapes follow the specification
- a consumer request for an unimplemented endpoint first gets checked against the protocol's mandatory surface
- standard behaviour such as SSE framing follows the specification, and consumers update to match it

### Consumer neutrality

- the specification and conforming traffic define the surface; a consumer's needs are demand signals, not API requirements
- a change must stand when no current consumer asks for it
- vendor extensions, gateway error shapes, and compatibility policies stay in the consumer
- usage evidence shows that a specification surface is exercised; it never changes field shapes or requiredness
- when a consumer conflicts with the specification, the consumer adapts; the crate does not add a compatibility mode

## Change admission

A change enters the crate only when all of these hold:

- an official type definition or a captured conforming message cites the surface, with the source and read date recorded
- required fields, optional fields, field types, ranges, and mutually exclusive parameters match the specification
- encode and decode both round-trip, and unknown fields survive in both directions
- the change stays inside the byte layer; transport, session, canonical models, conversion, and vendor policy stay outside
- a shared-layer capability has a second protocol
- affected fixtures, `tests/mod.rs`, the README, and `validate()` reflect the change

## Implementation requirements

- every request, response, and error body carries `#[serde(flatten)] pub extra: Map<String, Value>`
- public entry names: `Request`, `Response`, `StreamEvent`, `ErrorBody`, `validate`; a module with one endpoint uses these names, a module with several uses endpoint-specific names
- inline image and audio data stay strings
- fixtures record their origin: captured traffic carries no marker and its filename appears with the source in `tests/mod.rs`; documentation-derived samples carry `.synthetic`, and the protocol's `tests/mod.rs` plus the README state the origin
- `tests/fixture_origin.rs` enforces the `tests/mod.rs` and README statements
- a new protocol follows the steps in `docs/design/extending.md`, ending with the shared-layer review
- library code avoids `unwrap` and `expect`; tests may use them for diagnosable failures
- protocol modules stay independent of each other, and `tests/module_isolation.rs` enforces it

## Documentation

- state what the code does and owns; describe capability directly, in positive terms
- write one line per paragraph and per list item; line breaks separate paragraphs, items, and sections
- headings carry no ordinals; section order expresses sequence
- command examples use `text` blocks unless the command depends on a specific shell
- record stable principles, facts, and boundaries; keep process logs, guesses, and open task lists out
- English is the source language; translations sit next to the source, a `zh-CN/` directory inside a content directory such as `docs/design/zh-CN/`, or a `<name>.zh-CN.md` file beside a root document such as `README.zh-CN.md`

## Boundaries

The crate stops at the byte layer. The transport layer and the embedding gateway own HTTP, TLS, authentication, connection pooling, retries, routing, metering, and session state. Vendor catalogs, capability matrices, default endpoints, canonical models, and cross-protocol conversion belong to consumers. Transport crates are sibling repositories.

## Verification

Run before committing:

```text
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-features
```

When a check cannot run, state the reason and the affected range, and keep unverified work out of the results. `rust-version = "1.85"` is declared; the local toolchain is newer, and CI runs the MSRV check.

CI runs formatting, Clippy, tests, documentation, and the MSRV check on pushes to `master` and on pull requests.

## Commits

Subjects are English imperative sentences with one independently reviewable deliverable per commit. Bodies state facts the diff proves, without verification commands or process narration. Commit, push, tag, and release are separate authorizations.
