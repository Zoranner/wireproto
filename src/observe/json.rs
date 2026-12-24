use std::collections::BTreeMap;
use std::marker::PhantomData;
use std::sync::Arc;

use super::capture::Captured;
use super::diagnostic::{
    Actual, Category, ConstraintStatus, Diagnostic, Expected, LimitKind, Limits, Path, Position,
    Range, Report,
};
use super::model::{Decoded, FieldSpec, Model, Presence};

pub(super) const HARD_MAX_DEPTH: usize = 512;

/// State of one field declared by a protocol model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldState {
    /// One member was present and the strict field decoder accepted it.
    Decoded,
    /// A required member was absent.
    MissingRequired,
    /// An optional member was absent. No default value is synthesized.
    MissingOptional,
    /// One member was present and the strict field decoder rejected it.
    TypeMismatch,
    /// More than one accepted wire name identified this field.
    Ambiguous,
    /// The declaration retains unmatched members here.
    Extension,
    /// Observation could not establish this field because the document was unusable.
    Unavailable,
}

enum Storage<'a> {
    Borrowed(&'a [u8]),
    Owned(Arc<[u8]>),
}

impl Storage<'_> {
    fn as_bytes(&self) -> &[u8] {
        match self {
            Self::Borrowed(bytes) => bytes,
            Self::Owned(bytes) => bytes,
        }
    }
}

/// Read-only result for one modeled field.
pub struct Field<'a> {
    name: &'static str,
    state: FieldState,
    range: Option<Range>,
    decoded: Option<&'a Decoded>,
}

impl std::fmt::Debug for Field<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Field")
            .field("name", &self.name)
            .field("state", &self.state)
            .field("range", &self.range)
            .finish()
    }
}

impl Field<'_> {
    /// Canonical field name from the model declaration.
    pub fn name(&self) -> &'static str {
        self.name
    }

    /// Whether the field was decoded or why it was not.
    pub fn state(&self) -> FieldState {
        self.state
    }

    /// Exact value range in the interpreted payload.
    pub fn range(&self) -> Option<Range> {
        self.range
    }

    /// Returns the decoded field value when the requested type is the modeled type.
    pub fn value<T: 'static>(&self) -> Option<&T> {
        self.decoded.and_then(Decoded::downcast_ref)
    }
}

struct FieldRecord {
    name: &'static str,
    state: FieldState,
    range: Option<Range>,
    decoded: Option<Decoded>,
}

/// Non-normative observation of one JSON payload as a protocol model.
///
/// The result has no conversion to a protocol model and no encoder entry point.
///
/// ```compile_fail
/// use wireproto::observe::{Captured, Limits};
/// use wireproto::protocols::responses::{Request, observation};
///
/// let bytes = br#"{"model":"gpt"}"#;
/// let captured = Captured::borrowed(bytes);
/// let observed = observation::request(&captured, Limits::default());
/// let strict: Request = observed;
/// ```
pub struct Observation<'a, M> {
    bytes: Storage<'a>,
    fields: Vec<FieldRecord>,
    report: Report,
    marker: PhantomData<M>,
}

impl<'a, M> Observation<'a, M> {
    /// Results other than modeled field values.
    pub fn report(&self) -> &Report {
        &self.report
    }

    /// Returns one field result by its canonical model name.
    pub fn field(&self, name: &str) -> Option<Field<'_>> {
        self.fields
            .iter()
            .find(|field| field.name == name)
            .map(|field| Field {
                name: field.name,
                state: field.state,
                range: field.range,
                decoded: field.decoded.as_ref(),
            })
    }

    /// Returns a requested byte excerpt. The caller chooses both location and length.
    pub fn excerpt(&self, range: Range, max_bytes: usize) -> Option<&[u8]> {
        let bytes = self.bytes.as_bytes();
        if range.start > range.end || range.end > bytes.len() {
            return None;
        }
        let end = range.end.min(range.start.saturating_add(max_bytes));
        Some(&bytes[range.start..end])
    }

    /// Returns every declared field in declaration order.
    pub fn fields(&self) -> impl Iterator<Item = Field<'_>> {
        self.fields.iter().map(|field| Field {
            name: field.name,
            state: field.state,
            range: field.range,
            decoded: field.decoded.as_ref(),
        })
    }

    pub(crate) fn report_unmodeled_field(&mut self, name: &str, expected: &str) {
        let Some(field) = self.fields.iter().find(|field| field.name == name) else {
            return;
        };
        if field.state != FieldState::Decoded {
            return;
        }
        let Some(range) = field.range else {
            return;
        };
        self.report.push(Diagnostic {
            category: Category::Unmodeled,
            position: Some(Position {
                path: vec![Path::Member {
                    name: name.to_owned(),
                    occurrence: 0,
                }],
                range,
            }),
            expected: Expected::Extension(Some(expected.to_owned())),
            actual: Actual::String,
        });
    }
}

/// Observes one complete JSON payload without making it available to strict encoders.
pub(crate) fn observe<'content, M: Model>(
    captured: &Captured<'content>,
    limits: Limits,
) -> Observation<'content, M> {
    let storage = match captured {
        Captured::Borrowed(bytes) => Storage::Borrowed(bytes),
        Captured::Owned(bytes) => Storage::Owned(Arc::clone(bytes)),
    };
    observe_storage(storage, limits)
}

pub(crate) fn observe_chunks<M: Model, I, B>(chunks: I, limits: Limits) -> Observation<'static, M>
where
    I: IntoIterator<Item = B>,
    B: AsRef<[u8]>,
{
    let limits = limits.resolved();
    let mut bytes = Vec::new();
    let mut limited = false;
    for chunk in chunks {
        let chunk = chunk.as_ref();
        if limited {
            continue;
        }
        let remaining = limits.max_bytes.saturating_sub(bytes.len());
        let retained = chunk.len().min(remaining);
        bytes.extend_from_slice(&chunk[..retained]);
        if retained != chunk.len() {
            limited = true;
        }
    }
    if limited {
        let mut report = Report::new(limits.max_findings);
        report.mark_limited(LimitKind::Bytes);
        report.set_constraints(constraint_status::<M>(false));
        return Observation {
            bytes: Storage::Owned(Arc::from(bytes)),
            fields: missing_fields::<M>(),
            report,
            marker: PhantomData,
        };
    }
    observe_storage(Storage::Owned(Arc::from(bytes)), limits)
}

fn observe_storage<'a, M: Model>(storage: Storage<'a>, limits: Limits) -> Observation<'a, M> {
    let limits = limits.resolved();
    let bytes = storage.as_bytes();
    let mut report = Report::new(limits.max_findings);
    if bytes.len() > limits.max_bytes {
        report.mark_limited(LimitKind::Bytes);
        report.set_constraints(constraint_status::<M>(false));
        return Observation {
            bytes: storage,
            fields: missing_fields::<M>(),
            report,
            marker: PhantomData,
        };
    }

    let mut parser = Parser {
        bytes,
        nodes: Vec::new(),
        max_depth: limits.max_depth,
        max_nodes: limits.max_nodes,
        position: 0,
    };
    let root = match parser.document() {
        Ok(root) => root,
        Err(ParseError::Syntax(offset)) => {
            report.push(Diagnostic {
                category: Category::Syntax,
                position: Some(Position {
                    path: vec![Path::Root],
                    range: Range::new(offset, (offset + 1).min(bytes.len())),
                }),
                expected: Expected::Type("JSON value".to_owned()),
                actual: Actual::Unrepresentable,
            });
            report.set_constraints(constraint_status::<M>(false));
            return Observation {
                bytes: storage,
                fields: missing_fields::<M>(),
                report,
                marker: PhantomData,
            };
        }
        Err(ParseError::Limit(kind)) => {
            report.mark_limited(kind);
            report.set_constraints(constraint_status::<M>(false));
            return Observation {
                bytes: storage,
                fields: missing_fields::<M>(),
                report,
                marker: PhantomData,
            };
        }
    };

    let specs = M::fields();
    let members = match &parser.nodes[root].kind {
        NodeKind::Object(members) => members,
        kind => {
            report.push(Diagnostic {
                category: Category::Shape,
                position: Some(Position {
                    path: vec![Path::Root],
                    range: parser.nodes[root].span,
                }),
                expected: Expected::Type(std::any::type_name::<M>().to_owned()),
                actual: actual(kind),
            });
            report.set_constraints(constraint_status::<M>(false));
            return Observation {
                bytes: storage,
                fields: missing_fields::<M>(),
                report,
                marker: PhantomData,
            };
        }
    };
    let mut records = Vec::with_capacity(specs.len());
    for spec in specs {
        records.push(observe_field::<M>(
            spec,
            members,
            &parser.nodes,
            bytes,
            &mut report,
        ));
    }
    observe_unmodeled(specs, members, &parser.nodes, &mut report);
    report.set_constraints(constraint_status::<M>(report.is_complete()));

    Observation {
        bytes: storage,
        fields: records,
        report,
        marker: PhantomData,
    }
}

fn constraint_status<M: Model>(complete: bool) -> ConstraintStatus {
    if !M::has_constraints() {
        ConstraintStatus::NotApplicable
    } else if complete {
        ConstraintStatus::CompleteModelRequired
    } else {
        ConstraintStatus::IncompleteObservation
    }
}

fn missing_fields<M: Model>() -> Vec<FieldRecord> {
    M::fields()
        .iter()
        .map(|spec| FieldRecord {
            name: spec.name,
            state: FieldState::Unavailable,
            range: None,
            decoded: None,
        })
        .collect()
}

fn observe_field<M: Model>(
    spec: &FieldSpec,
    members: &[Member],
    nodes: &[Node],
    bytes: &[u8],
    report: &mut Report,
) -> FieldRecord {
    if spec.presence == Presence::Extension {
        return FieldRecord {
            name: spec.name,
            state: FieldState::Extension,
            range: None,
            decoded: None,
        };
    }

    let matches: Vec<&Member> = members
        .iter()
        .filter(|member| member_matches(member, spec))
        .collect();
    match matches.as_slice() {
        [] => {
            let required = spec.presence == Presence::Required;
            if required {
                report.push(Diagnostic {
                    category: Category::Shape,
                    position: Some(Position {
                        path: vec![Path::Root],
                        range: Range::new(0, 0),
                    }),
                    expected: Expected::Type(spec.type_name.to_owned()),
                    actual: Actual::Missing,
                });
            }
            FieldRecord {
                name: spec.name,
                state: if required {
                    FieldState::MissingRequired
                } else {
                    FieldState::MissingOptional
                },
                range: None,
                decoded: None,
            }
        }
        [member] => {
            let node = &nodes[member.value];
            let path = vec![Path::Member {
                name: member.name.clone(),
                occurrence: member.occurrence,
            }];
            match spec.decode(&bytes[node.span.start..node.span.end]) {
                Some(Ok(decoded)) => {
                    if let Some(Err(error)) = M::check_field(spec.name, &decoded) {
                        let constraint = match error {
                            crate::Error::Validation { field, message } => {
                                format!("{field}: {message}")
                            }
                            _ => "field constraint".to_owned(),
                        };
                        report.push(Diagnostic {
                            category: Category::Constraint,
                            position: Some(Position {
                                path,
                                range: node.span,
                            }),
                            expected: Expected::Constraint(constraint),
                            actual: Actual::ViolatesConstraint,
                        });
                    }
                    FieldRecord {
                        name: spec.name,
                        state: FieldState::Decoded,
                        range: Some(node.span),
                        decoded: Some(decoded),
                    }
                }
                Some(Err(_)) => {
                    report.push(Diagnostic {
                        category: Category::Shape,
                        position: Some(Position {
                            path,
                            range: node.span,
                        }),
                        expected: Expected::Type(spec.type_name.to_owned()),
                        actual: actual(&node.kind),
                    });
                    FieldRecord {
                        name: spec.name,
                        state: FieldState::TypeMismatch,
                        range: Some(node.span),
                        decoded: None,
                    }
                }
                None => FieldRecord {
                    name: spec.name,
                    state: FieldState::TypeMismatch,
                    range: Some(node.span),
                    decoded: None,
                },
            }
        }
        several => {
            let first = several[0];
            let last = several[several.len() - 1];
            let range = Range::new(first.key_range.start, nodes[last.value].span.end);
            report.push(Diagnostic {
                category: Category::Shape,
                position: Some(Position {
                    path: vec![Path::Member {
                        name: first.name.clone(),
                        occurrence: first.occurrence,
                    }],
                    range,
                }),
                expected: Expected::Type(spec.type_name.to_owned()),
                actual: Actual::Ambiguous,
            });
            FieldRecord {
                name: spec.name,
                state: FieldState::Ambiguous,
                range: Some(range),
                decoded: None,
            }
        }
    }
}

fn observe_unmodeled(specs: &[FieldSpec], members: &[Member], nodes: &[Node], report: &mut Report) {
    let extension = specs
        .iter()
        .find(|spec| spec.presence == Presence::Extension)
        .map(|spec| spec.name);
    for member in members {
        if specs.iter().any(|spec| member_matches(member, spec)) {
            continue;
        }
        report.push(Diagnostic {
            category: Category::Unmodeled,
            position: Some(Position {
                path: vec![Path::Member {
                    name: member.name.clone(),
                    occurrence: member.occurrence,
                }],
                range: nodes[member.value].span,
            }),
            expected: Expected::Extension(extension.map(str::to_owned)),
            actual: actual(&nodes[member.value].kind),
        });
    }
}

fn member_matches(member: &Member, spec: &FieldSpec) -> bool {
    spec.aliases.contains(&member.name.as_str())
}

fn actual(kind: &NodeKind) -> Actual {
    match kind {
        NodeKind::Object(_) => Actual::Object,
        NodeKind::Array => Actual::Array,
        NodeKind::String => Actual::String,
        NodeKind::Number => Actual::Number,
        NodeKind::Boolean => Actual::Boolean,
        NodeKind::Null => Actual::Null,
    }
}

#[derive(Debug)]
enum ParseError {
    Syntax(usize),
    Limit(LimitKind),
}

struct Parser<'a> {
    bytes: &'a [u8],
    nodes: Vec<Node>,
    max_depth: usize,
    max_nodes: usize,
    position: usize,
}

struct Node {
    span: Range,
    kind: NodeKind,
}

enum NodeKind {
    Object(Vec<Member>),
    Array,
    String,
    Number,
    Boolean,
    Null,
}

struct Member {
    name: String,
    key_range: Range,
    occurrence: usize,
    value: usize,
}

impl Parser<'_> {
    fn document(&mut self) -> Result<usize, ParseError> {
        self.whitespace();
        let root = self.value(0)?;
        self.whitespace();
        if self.position() != self.bytes.len() {
            return Err(ParseError::Syntax(self.position()));
        }
        Ok(root)
    }

    fn value(&mut self, depth: usize) -> Result<usize, ParseError> {
        if depth > self.max_depth {
            return Err(ParseError::Limit(LimitKind::Depth));
        }
        self.whitespace();
        let start = self.position();
        let byte = *self.bytes.get(start).ok_or(ParseError::Syntax(start))?;
        match byte {
            b'{' => self.object(depth, start),
            b'[' => self.array(depth, start),
            b'"' => {
                let span = self.string()?;
                self.node(NodeKind::String, span)
            }
            b't' => {
                self.literal(b"true")?;
                self.node(NodeKind::Boolean, Range::new(start, self.position()))
            }
            b'f' => {
                self.literal(b"false")?;
                self.node(NodeKind::Boolean, Range::new(start, self.position()))
            }
            b'n' => {
                self.literal(b"null")?;
                self.node(NodeKind::Null, Range::new(start, self.position()))
            }
            b'-' | b'0'..=b'9' => {
                self.number()?;
                self.node(NodeKind::Number, Range::new(start, self.position()))
            }
            _ => Err(ParseError::Syntax(start)),
        }
    }

    fn object(&mut self, depth: usize, start: usize) -> Result<usize, ParseError> {
        self.bump();
        self.whitespace();
        let mut members = Vec::new();
        let mut counts = BTreeMap::new();
        if self.take(b'}') {
            return self.node(
                NodeKind::Object(members),
                Range::new(start, self.position()),
            );
        }
        loop {
            self.whitespace();
            if self.bytes.get(self.position()) != Some(&b'"') {
                return Err(ParseError::Syntax(self.position()));
            }
            let key_range = self.string()?;
            let name: String = serde_json::from_slice(&self.bytes[key_range.start..key_range.end])
                .map_err(|_| ParseError::Syntax(key_range.start))?;
            let occurrence = counts.entry(name.clone()).or_insert(0);
            let this_occurrence = *occurrence;
            *occurrence += 1;
            self.whitespace();
            if !self.take(b':') {
                return Err(ParseError::Syntax(self.position()));
            }
            let value = self.value(depth + 1)?;
            members.push(Member {
                name,
                key_range,
                occurrence: this_occurrence,
                value,
            });
            self.whitespace();
            if self.take(b'}') {
                break;
            }
            if !self.take(b',') {
                return Err(ParseError::Syntax(self.position()));
            }
        }
        self.node(
            NodeKind::Object(members),
            Range::new(start, self.position()),
        )
    }

    fn array(&mut self, depth: usize, start: usize) -> Result<usize, ParseError> {
        self.bump();
        self.whitespace();
        if self.take(b']') {
            return self.node(NodeKind::Array, Range::new(start, self.position()));
        }
        loop {
            let _ = self.value(depth + 1)?;
            self.whitespace();
            if self.take(b']') {
                break;
            }
            if !self.take(b',') {
                return Err(ParseError::Syntax(self.position()));
            }
        }
        self.node(NodeKind::Array, Range::new(start, self.position()))
    }

    fn string(&mut self) -> Result<Range, ParseError> {
        let start = self.position();
        if !self.take(b'"') {
            return Err(ParseError::Syntax(start));
        }
        loop {
            let byte = *self
                .bytes
                .get(self.position())
                .ok_or(ParseError::Syntax(self.position()))?;
            match byte {
                b'\\' => {
                    self.bump();
                    let escape = *self
                        .bytes
                        .get(self.position())
                        .ok_or(ParseError::Syntax(self.position()))?;
                    match escape {
                        b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't' => self.bump(),
                        b'u' => {
                            self.bump();
                            let first = self.hex_quad()?;
                            if (0xD800..=0xDBFF).contains(&first) {
                                if self.bytes.get(self.position()..self.position() + 2)
                                    != Some(&b"\\u"[..])
                                {
                                    return Err(ParseError::Syntax(self.position()));
                                }
                                self.position += 2;
                                let second = self.hex_quad()?;
                                if !(0xDC00..=0xDFFF).contains(&second) {
                                    return Err(ParseError::Syntax(self.position()));
                                }
                            } else if (0xDC00..=0xDFFF).contains(&first) {
                                return Err(ParseError::Syntax(self.position()));
                            }
                        }
                        _ => return Err(ParseError::Syntax(self.position())),
                    }
                }
                b'"' => {
                    self.bump();
                    let span = Range::new(start, self.position());
                    std::str::from_utf8(&self.bytes[start + 1..self.position() - 1])
                        .map_err(|_| ParseError::Syntax(start))?;
                    return Ok(span);
                }
                0x00..=0x1f => return Err(ParseError::Syntax(self.position())),
                _ => {
                    self.bump();
                }
            }
        }
    }

    fn number(&mut self) -> Result<(), ParseError> {
        let start = self.position();
        self.take(b'-');
        match self.bytes.get(self.position()) {
            Some(b'0') => {
                self.bump();
            }
            Some(b'1'..=b'9') => {
                self.bump();
                while matches!(self.bytes.get(self.position()), Some(b'0'..=b'9')) {
                    self.bump();
                }
            }
            _ => return Err(ParseError::Syntax(self.position())),
        }
        if self.take(b'.') {
            if !matches!(self.bytes.get(self.position()), Some(b'0'..=b'9')) {
                return Err(ParseError::Syntax(self.position()));
            }
            while matches!(self.bytes.get(self.position()), Some(b'0'..=b'9')) {
                self.bump();
            }
        }
        if matches!(self.bytes.get(self.position()), Some(b'e' | b'E')) {
            self.bump();
            if matches!(self.bytes.get(self.position()), Some(b'+' | b'-')) {
                self.bump();
            }
            if !matches!(self.bytes.get(self.position()), Some(b'0'..=b'9')) {
                return Err(ParseError::Syntax(self.position()));
            }
            while matches!(self.bytes.get(self.position()), Some(b'0'..=b'9')) {
                self.bump();
            }
        }
        if self.position() == start {
            return Err(ParseError::Syntax(start));
        }
        Ok(())
    }

    fn hex_quad(&mut self) -> Result<u16, ParseError> {
        let mut value = 0_u16;
        for _ in 0..4 {
            let digit = match self.bytes.get(self.position()) {
                Some(b'0'..=b'9') => self.bytes[self.position()] - b'0',
                Some(b'a'..=b'f') => self.bytes[self.position()] - b'a' + 10,
                Some(b'A'..=b'F') => self.bytes[self.position()] - b'A' + 10,
                _ => return Err(ParseError::Syntax(self.position())),
            };
            value = (value << 4) | u16::from(digit);
            self.bump();
        }
        Ok(value)
    }

    fn literal(&mut self, expected: &[u8]) -> Result<(), ParseError> {
        let start = self.position();
        let end = start.saturating_add(expected.len());
        if self.bytes.get(start..end) != Some(expected) {
            return Err(ParseError::Syntax(start));
        }
        self.position = end;
        Ok(())
    }

    fn node(&mut self, kind: NodeKind, span: Range) -> Result<usize, ParseError> {
        if self.nodes.len() >= self.max_nodes {
            return Err(ParseError::Limit(LimitKind::Structures));
        }
        let index = self.nodes.len();
        self.nodes.push(Node { span, kind });
        Ok(index)
    }

    fn whitespace(&mut self) {
        while matches!(
            self.bytes.get(self.position()),
            Some(b' ' | b'\n' | b'\r' | b'\t')
        ) {
            self.bump();
        }
    }

    fn take(&mut self, byte: u8) -> bool {
        if self.bytes.get(self.position()) == Some(&byte) {
            self.bump();
            true
        } else {
            false
        }
    }

    fn bump(&mut self) {
        self.position += 1;
    }

    fn position(&self) -> usize {
        self.position
    }
}

#[cfg(test)]
mod tests {
    use super::{NodeKind, Parser, Range};

    fn parse(bytes: &[u8]) -> std::result::Result<(Vec<super::Node>, usize), super::ParseError> {
        let mut parser = Parser {
            bytes,
            nodes: Vec::new(),
            max_depth: 16,
            max_nodes: 128,
            position: 0,
        };
        let root = parser.document()?;
        Ok((parser.nodes, root))
    }

    #[test]
    fn members_keep_occurrence_order_and_number_spelling_without_conversion() {
        let bytes = br#"{"n":1.00,"n":1e0,"u":"\u0061"}"#;
        let (nodes, root) = parse(bytes).expect("syntax is retained");
        let NodeKind::Object(members) = &nodes[root].kind else {
            panic!("root is an object");
        };

        assert_eq!(members.len(), 3);
        assert_eq!(members[0].name, "n");
        assert_eq!(members[0].occurrence, 0);
        assert_eq!(members[1].name, "n");
        assert_eq!(members[1].occurrence, 1);
        assert_eq!(
            &bytes[nodes[members[0].value].span.start..nodes[members[0].value].span.end],
            b"1.00"
        );
        assert_eq!(
            &bytes[nodes[members[1].value].span.start..nodes[members[1].value].span.end],
            b"1e0"
        );
        assert_eq!(members[2].name, "u");
    }

    #[test]
    fn numeric_range_does_not_decide_json_syntax() {
        let mut bytes = b"1".to_vec();
        bytes.extend(std::iter::repeat_n(b'0', 1_000));
        let (nodes, _) = parse(&bytes).expect("an arbitrarily long number is retained");
        assert!(matches!(nodes[0].kind, NodeKind::Number));
    }

    #[test]
    fn malformed_inputs_are_rejected_without_partial_results() {
        for bytes in [
            &b"{"[..],
            b"[1,]",
            b"{\"a\":}",
            b"01",
            b"\"\\uD800\"",
            b"true false",
            b"{\x22a\x22:\x01}",
        ] {
            assert!(parse(bytes).is_err(), "{bytes:?} must be rejected");
        }
    }

    #[test]
    fn every_byte_split_before_a_complete_document_has_the_same_result() {
        let bytes = br#" { "n" : 1.00 , "items" : [true, false, null] } "#;
        for split in 0..=bytes.len() {
            let mut assembled = Vec::new();
            for chunk in [&bytes[..split], &bytes[split..]] {
                assembled.extend_from_slice(chunk);
            }
            let (nodes, root) = parse(&assembled).expect("split input remains valid");
            assert_eq!(nodes[root].span, Range::new(1, bytes.len() - 1));
        }
    }

    #[test]
    fn truncation_and_single_byte_mutations_terminate_within_bounds() {
        let bytes = br#"{"s":"\u0061","n":-12.5e+2,"a":[null,true,false]}"#;
        for end in 0..bytes.len() {
            let _ = parse(&bytes[..end]);
        }
        for index in 0..bytes.len() {
            for replacement in [0, b'\\', b'"', b'[', b'}', 0xff] {
                let mut changed = bytes.to_vec();
                changed[index] = replacement;
                let _ = parse(&changed);
            }
        }
    }
}
