//! Byte ranges are half open. Lines and Unicode scalar columns start at one.
/// A half-open byte range and the location of its first character.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    /// Zero-based byte offset of the first character.
    pub start: usize,
    /// Byte offset immediately after the range.
    pub end: usize,
    /// One-based source line.
    pub line: usize,
    /// One-based column measured in Unicode scalar values.
    pub column: usize,
}

/// A token in a statement.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Word {
    /// Token location including any surrounding quotes.
    pub span: Span,
    /// Token value with surrounding quotes removed and escaped quotes decoded.
    pub text: String,
    /// Whether the token was double-quoted.
    pub quoted: bool,
}

/// Syntactic role assigned before identifier resolution.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatementKind {
    /// A workspace, model, views section or element definition.
    Declaration,
    /// An arrow between elements.
    Relationship,
    /// A context, container or component view definition.
    View,
    /// An include or exclude selection in a view.
    Reference,
    /// A property or unclassified statement.
    Property,
}

/// A statement and any nested statements in source order.
#[derive(Debug)]
pub struct Statement {
    /// Syntactic classification.
    pub kind: StatementKind,
    /// All tokens in source order, including identifiers, operators and arguments.
    pub words: Vec<Word>,
    /// Source range through the final word or closing brace.
    pub span: Span,
    /// Distinguishes an empty block from a single statement.
    pub opens: bool,
    /// Statements inside the block, in source order.
    pub children: Vec<Statement>,
}

impl Statement {
    /// First word in ASCII lowercase, or an empty string for a quoted first word.
    pub fn keyword(&self) -> String {
        self.words
            .first()
            .filter(|w| !w.quoted)
            .map(|w| w.text.to_ascii_lowercase())
            .unwrap_or_default()
    }
}

/// A syntax tree that has not yet been checked for semantic errors.
#[derive(Debug)]
pub struct Document {
    /// Top-level statements in source order.
    pub statements: Vec<Statement>,
}

/// A syntax or validation error and its source location.
#[derive(Debug, PartialEq, Eq)]
pub struct Problem {
    /// One-based source line.
    pub line: usize,
    /// One-based Unicode scalar column.
    pub column: usize,
    /// Zero-based byte offset in the original UTF-8 input.
    pub offset: usize,
    /// Explanation of the problem.
    pub message: String,
}

impl Problem {
    pub(crate) fn at(span: Span, message: impl Into<String>) -> Self {
        Self {
            line: span.line,
            column: span.column,
            offset: span.start,
            message: message.into(),
        }
    }
}
impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "line {}, column {}: {}",
            self.line, self.column, self.message
        )
    }
}
impl std::error::Error for Problem {}
