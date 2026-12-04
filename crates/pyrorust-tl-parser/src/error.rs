//! Parse errors.

/// A definition of a `.tl` file that could not be parsed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("line {line}: {kind}: {text}")]
pub struct ParseError {
    /// 1-based line where the definition starts.
    pub line: usize,
    /// What is wrong.
    pub kind: ParseErrorKind,
    /// The offending definition text.
    pub text: String,
}

/// The reason a definition was rejected.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ParseErrorKind {
    /// No `=` separating the parameters from the result type.
    #[error("missing '='")]
    MissingEquals,
    /// The combinator name is empty.
    #[error("missing name")]
    MissingName,
    /// The `#id` is not 1-8 hex digits.
    #[error("invalid constructor id")]
    InvalidId,
    /// The result type is empty.
    #[error("missing result type")]
    MissingType,
    /// A parameter is not `name:type` or `{X:Type}`.
    #[error("invalid parameter")]
    InvalidParameter,
    /// A `flags.N?` prefix is malformed.
    #[error("invalid flag")]
    InvalidFlag,
    /// A type is empty or has an unbalanced `<...>`.
    #[error("invalid type")]
    InvalidType,
}
