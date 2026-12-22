use crate::ast::Span;

// -----------------------------------------------------------------------------
// Lexical tokens
// -----------------------------------------------------------------------------

/// Unit suffix on a numeric literal in MMS source (e.g. `50%`, `20gu`,
/// `30deg`). Bare numbers without a suffix tokenize as `Number(f64)` and
/// do not carry a unit. When a unit suffix is present, the lexer emits
/// `Dimension(f64, Unit)` instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Unit {
    /// `%` — percentage (relative to the consumer's reference, e.g.
    /// container inline-axis width for layout consumers).
    Percent,
    /// `gu` — glyph units (cat-engine's intrinsic layout unit).
    GlyphUnits,
    /// `wu` — world units (cat-engine's renderer-frame unit). A layout
    /// consumer converts to/from glyph units via the nearest LayoutRoot's
    /// `unit_scale`.
    WorldUnits,
    /// `deg` — degrees (forward-compatible; no current consumer).
    Degrees,
    /// `rad` — radians (forward-compatible; no current consumer).
    Radians,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    Ident(String),
    String(String),
    Number(f64),
    /// Numeric literal with a unit suffix: `50%`, `20gu`, `30deg`, `0.5rad`.
    Dimension(f64, Unit),

    Let,
    If,
    Else,
    Return,
    True,
    False,
    Null,

    LBrace,
    RBrace,
    LParen,
    RParen,
    LBracket,
    RBracket,

    Comma,
    Colon,
    /// `?` after a field name in a `type` declaration: the field is optional.
    Question,
    Dot,
    Eq,
    Semicolon,

    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    EqEq,
    BangEq,
    Lt,
    Gt,
    LtEq,
    GtEq,
    Arrow,
    AmpAmp,
    PipePipe,
    Bang,
    Fn,
    For,
    While,
    In,
    Break,
    Continue,
    Export,
    Import,

    Eof,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
    /// A line break in the whitespace/comments preceding this token.
    pub line_break_before: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TokenizeError {
    pub message: String,
    pub span: Span,
}

