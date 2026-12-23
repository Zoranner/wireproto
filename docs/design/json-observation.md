# JSON observation

English | [中文](zh-CN/json-observation.md)

The JSON observer uses the scanner in `observe::json`. It produces source ranges, repeated object members, and scalar lexemes without constructing `serde_json::Value`. Strict field conversion remains separate and uses the field type's Serde implementation.

## Grammar and retained structure

The scanner accepts UTF-8 JSON text as defined by RFC 8259. It accepts object names whether or not they repeat and retains their occurrence order. A number is checked as syntax and remains its uncounted source text; conversion to an integer or floating-point field type belongs to strict decoding. Strings must decode to Unicode scalar values, including paired UTF-16 escapes in the source.

The scanner retains whitespace around values separately from each value range. Schema lookup compares decoded object names without Unicode normalization or case folding. A name written with JSON escapes and the same unescaped name denote the same field and can make a field ambiguous when both occur.

The complete payload is retained before observation. The scanner stops structure retention at the configured depth or value count and diagnostic collection stops at its configured count. A limit leaves the complete captured bytes available. Strict decoding and opaque forwarding do not use these limits.

## Implementation choice

The comparison uses the public capabilities documented for crates available on 2026-12-17 and the retained-range, duplicate-member, number-text, limit, chunking, and malformed-input requirements of this interface.

| Candidate | Retained results | Gap for this interface |
|:---|:---|:---|
| `serde_json` 1.0 | A typed value tree | Object construction chooses a representation for repeated names; parsed numbers become numeric values; value ranges are unavailable |
| `spanned_json_parser` 0.2.0 | A value tree with line and column positions | Parsing starts from a string, produces a value tree, and does not expose repeated-member occurrences or number source text |
| `json-event-parser` 0.3.0 | Ordered parser events, number text, decoded names, and consumed-byte counts | Exact scalar ranges still require scanning the consumed source; limits and recovery belong to this crate; added events do not remove that adapter |
| JSON observer scanner | The retained results required above | Its grammar and resource behavior are maintained as part of wireproto |

The event parser preserves the useful event stream without constructing a value tree. Its consumed-byte positions are not exact token ranges, and strings with escapes arrive decoded. Producing the public ranges would therefore retain a second scan of every consumed value while adding a dependency. The crate scanner performs that work directly and lets limits stop before allocating further structure or decoded names.

## Evidence

The scanner tests compare every accepted value and member with its source range, retain different spellings of numeric values, preserve repeated names, and reject malformed lengths, escapes, Unicode, literals, numbers, arrays, objects, and trailing content. Every byte split of a document must produce the same structure. Fixed truncation and mutation cases check termination, with a deterministic finite mutation runner for broader input.

`scanner_comparison` runs the duplicate-name, number-text, and malformed-input corpus through the documented candidate versions and the wireproto observer. It records the value-tree, spanned-value, event-stream, and retained-byte results without making either comparison dependency a runtime dependency.

Protocol tests use the resulting ranges to invoke a field's strict decoder on only that field. They first observe a response or stream-event body, then observe a retained nested range as its protocol model. The same operations remain unavailable to strict encoders.
