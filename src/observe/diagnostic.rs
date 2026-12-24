/// A half-open byte range in the observed payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Range {
    /// Inclusive first byte offset.
    pub start: usize,
    /// Exclusive final byte offset.
    pub end: usize,
}

impl Range {
    pub(crate) fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }
}

/// A path through the interpreted structure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Path {
    /// A root value.
    Root,
    /// An object member. The occurrence distinguishes duplicate names.
    Member {
        /// Decoded member name.
        name: String,
        /// Zero-based occurrence of this name among the object's members.
        occurrence: usize,
    },
    /// An array element.
    Element {
        /// Zero-based element index.
        index: usize,
    },
}

/// A structural location and its payload coordinate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Position {
    /// Path into the interpreted structure.
    pub path: Vec<Path>,
    /// Byte range in the interpreted payload.
    pub range: Range,
}

/// Category of an observation finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    /// The payload does not have valid syntax for the selected format.
    Syntax,
    /// A modeled field is missing, malformed, or ambiguous.
    Shape,
    /// A declared protocol constraint has a result.
    Constraint,
    /// Content is retained without being interpreted as a modeled field.
    Unmodeled,
    /// Observation stopped before it could produce a complete result.
    Incomplete,
}

/// Structural information named by a model or format check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expected {
    /// A required member or value.
    Present,
    /// A value described by the generated model.
    Type(String),
    /// A named protocol constraint.
    Constraint(String),
    /// A member may be retained as an extension.
    Extension(Option<String>),
}

/// Observed structure. Values and text are deliberately absent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Actual {
    /// No member was present.
    Missing,
    /// The value is an object.
    Object,
    /// The value is an array.
    Array,
    /// The value is a string.
    String,
    /// The value is a number.
    Number,
    /// The value is a boolean.
    Boolean,
    /// The value is null.
    Null,
    /// Multiple members have the same modeled field identity.
    Ambiguous,
    /// The value cannot be represented by the modeled field type.
    Unrepresentable,
    /// The value decoded but failed a declared field constraint.
    ViolatesConstraint,
}

/// One structured observation finding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    /// Kind of result.
    pub category: Category,
    /// Structural location; `None` when the format could not establish one.
    pub position: Option<Position>,
    /// Expected model or format fact.
    pub expected: Expected,
    /// Observed structural fact.
    pub actual: Actual,
}

/// A resource limit reached during observation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LimitKind {
    /// The payload length limit.
    Bytes,
    /// The nesting-depth limit.
    Depth,
    /// The parsed structure count limit.
    Structures,
    /// The retained diagnostic count limit.
    Diagnostics,
}

/// Whether every requested analysis could finish within its limits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Completeness {
    /// Analysis completed.
    Complete,
    /// Analysis stopped or omitted results because of a limit.
    Limited(LimitKind),
}

/// Reason a declared constraint has no result for this observation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConstraintStatus {
    /// No constraints are declared for the model.
    NotApplicable,
    /// The constraint needs a complete, strictly decoded model.
    CompleteModelRequired,
    /// The constraint was not run because observation was incomplete.
    IncompleteObservation,
}

/// Resource limits applied before and during observation.
///
/// Zero retains the default for the corresponding bound. Observation limits do not
/// affect strict decoding or an opaque forwarding path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Maximum retained payload bytes.
    pub max_bytes: usize,
    /// Maximum nested arrays and objects.
    pub max_depth: usize,
    /// Maximum parsed values and members.
    pub max_nodes: usize,
    /// Maximum retained diagnostics.
    pub max_findings: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_bytes: 16 * 1024 * 1024,
            max_depth: 128,
            max_nodes: 1_000_000,
            max_findings: 128,
        }
    }
}

impl Limits {
    pub(crate) fn resolved(self) -> Self {
        let defaults = Self::default();
        Self {
            max_bytes: if self.max_bytes == 0 {
                defaults.max_bytes
            } else {
                self.max_bytes
            },
            max_depth: if self.max_depth == 0 {
                defaults.max_depth
            } else {
                self.max_depth
            }
            .min(super::json::HARD_MAX_DEPTH),
            max_nodes: if self.max_nodes == 0 {
                defaults.max_nodes
            } else {
                self.max_nodes
            },
            max_findings: if self.max_findings == 0 {
                defaults.max_findings
            } else {
                self.max_findings
            },
        }
    }
}

/// Observation results other than typed field values.
#[derive(Debug, Clone)]
pub struct Report {
    findings: Vec<Diagnostic>,
    completeness: Completeness,
    constraints: ConstraintStatus,
    omitted_findings: usize,
    pub(crate) max_findings: usize,
}

impl Report {
    pub(crate) fn new(max_findings: usize) -> Self {
        Self {
            findings: Vec::new(),
            completeness: Completeness::Complete,
            constraints: ConstraintStatus::NotApplicable,
            omitted_findings: 0,
            max_findings,
        }
    }

    /// Structured findings retained within the configured limit.
    pub fn findings(&self) -> &[Diagnostic] {
        &self.findings
    }

    /// Whether all requested analysis finished.
    pub fn completeness(&self) -> Completeness {
        self.completeness
    }

    /// Completeness of declared constraints without decoding a complete model.
    pub fn constraint_status(&self) -> ConstraintStatus {
        self.constraints
    }

    /// Number of findings omitted after the diagnostic limit.
    pub fn omitted_findings(&self) -> usize {
        self.omitted_findings
    }

    pub(crate) fn push(&mut self, diagnostic: Diagnostic) {
        if self.findings.len() < self.max_findings {
            self.findings.push(diagnostic);
        } else {
            self.omitted_findings += 1;
            self.mark_limited(LimitKind::Diagnostics);
        }
    }

    pub(crate) fn mark_limited(&mut self, kind: LimitKind) {
        if matches!(self.completeness, Completeness::Complete) {
            self.completeness = Completeness::Limited(kind);
        }
    }

    pub(crate) fn set_constraints(&mut self, status: ConstraintStatus) {
        self.constraints = status;
    }

    pub(crate) fn is_complete(&self) -> bool {
        matches!(self.completeness, Completeness::Complete)
    }
}
