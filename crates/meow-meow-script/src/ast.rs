// All AST types in one place to avoid circular module dependencies.
// `Expression::Function` contains `BlockStatement` which contains `Vec<Statement>` which
// contains `Expression` — putting them in separate files would create a true circular import.

#[derive(Debug, Clone, PartialEq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    pub fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }

    /// 1-based line and column of the span's start in `source`.
    pub fn line_column(&self, source: &str) -> (usize, usize) {
        let offset = self.start.min(source.len());
        let before = &source[..offset];
        let line = before.matches('\n').count() + 1;
        let column = before.rfind('\n').map_or(offset + 1, |newline| offset - newline);
        (line, column)
    }
}

/// Source byte ranges of a block's statements, parallel to `statements`.
/// Blocks built in code have none. Spans never affect equality: two trees
/// that differ only in where they were parsed from compare equal.
#[derive(Debug, Clone, Default)]
pub struct StatementSpans(pub Vec<Span>);

impl PartialEq for StatementSpans {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Ident(pub String);

/// The default constructor: what `ComponentType(args)` calls. Hosts register
/// a component's argument-taking constructor under this name; it is never
/// written as a named method in MMS source.
pub const POSITIONAL_COMPONENT_CONSTRUCTOR: &str = "__positional";

// ---------------------------------------------------------------------------
// Expressions
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub enum Expression {
    String(String),
    Number(f64),
    /// Numeric literal with a unit suffix in source (e.g. `50%`, `20gu`,
    /// `30deg`). Evaluator materializes as `Value::Dimension`; consumers
    /// like the Style setters convert to `SizeDimension`.
    Dimension(f64, crate::token::Unit),
    Bool(bool),
    Null,
    Identifier(Ident),
    Array(Vec<Expression>),
    Table(Vec<TableFieldValue>),
    /// A type-only expression; never an initialized table of values.
    Type(TypeExpression),
    Index {
        base: Box<Expression>,
        index: Box<Expression>,
    },
    Call(CallExpression),
    Component(ComponentExpression),
    BinaryOp {
        op: BinOpKind,
        lhs: Box<Expression>,
        rhs: Box<Expression>,
    },
    UnaryOp {
        op: UnaryOpKind,
        operand: Box<Expression>,
    },
    Function {
        params: Vec<Ident>,
        body: BlockStatement,
        /// `fn f(a: f32) -> bool` annotations; `None` when it has none.
        /// Checked by tools (brushy-brushy); evaluation ignores them.
        annotations: Option<Box<FunctionAnnotations>>,
    },
}

/// A function's postfix type annotations (`name: Type`), parallel to its
/// parameters, and its return annotation (after the parameter list).
#[derive(Debug, Clone, PartialEq)]
pub struct FunctionAnnotations {
    pub params: Vec<Option<TypeExpression>>,
    pub returns: Option<TypeExpression>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TableFieldValue {
    pub name: Ident,
    pub value: Expression,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TypeExpression {
    Named { name: Ident, span: Span },
    Record { fields: Vec<TypeField>, span: Span },
}

#[derive(Debug, Clone, PartialEq)]
pub struct TypeField {
    pub name: Ident,
    pub ty: TypeExpression,
    pub span: Span,
    /// `name?: Type`: the table may leave the field out (reads give null).
    /// Only `type` declarations have optional fields.
    pub optional: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum BinOpKind {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Eq,
    NotEq,
    Lt,
    Gt,
    LtEq,
    GtEq,
    And,
    Or,
    Dot, // obj.method(args) — method receiver
}

#[derive(Debug, Clone, PartialEq)]
pub enum UnaryOpKind {
    Neg,
    Not,
}

/// A free-standing function call: `foo(a, b)` or a method call `obj.method(a, b)`.
///
/// For plain calls the callee is `Expression::Identifier`.
/// For method calls the callee is `Expression::BinaryOp { op: BinOpKind::Dot, .. }`.
#[derive(Debug, Clone, PartialEq)]
pub struct CallExpression {
    pub callee: Box<Expression>,
    pub args: Vec<Expression>,
}

/// A constructor or chained builder call on a component expression header.
///
/// `T.position(x, y, z).scale(a, b, c)` produces two `ConstructorCall`s:
/// `[{ method: "position", args: [x,y,z] }, { method: "scale", args: [a,b,c] }]`
///
/// The first entry is the "primary" constructor (selects the component variant).
/// Subsequent entries are chained builder calls applied after creation.
#[derive(Debug, Clone, PartialEq)]
pub struct ConstructorCall {
    pub method: Ident,
    pub args: Vec<Expression>,
}

/// A component expression: the declarative tree-building form.
///
/// `ComponentType.method(args)[.method2(args2)...] { body }`
///
/// - `T { ... }` — no constructor, has body
/// - `R.cube()` — one constructor, no body
/// - `T.position(x,y,z).scale(a,b,c) { C {} }` — two constructors + body
///
/// The body is a plain `BlockStatement`: all MMS language features are
/// available inside it. CE emissions inside the body become children of this
/// node; builder calls (identifiers not in env) configure this component.
#[derive(Debug, Clone, PartialEq)]
pub struct ComponentExpression {
    pub component_type: Ident,
    /// All chained constructor calls from the header (before `{`), in order.
    /// Empty when there is no `.method(...)` on the type name.
    pub constructors: Vec<ConstructorCall>,
    pub body: BlockStatement,
}

// ---------------------------------------------------------------------------
// Statements
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct BlockStatement {
    pub statements: Vec<Statement>,
    pub spans: StatementSpans,
}

impl BlockStatement {
    /// A block built in code, without source spans.
    pub fn new(statements: Vec<Statement>) -> Self {
        Self {
            statements,
            spans: StatementSpans::default(),
        }
    }

    /// Where statement `index` was parsed from. `None` for code-built blocks,
    /// or once statements were added or removed after parsing.
    pub fn span_of(&self, index: usize) -> Option<&Span> {
        if self.spans.0.len() != self.statements.len() {
            return None;
        }
        self.spans.0.get(index)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Statement {
    Assignment(AssignmentStatement),
    /// `x = expr` or `obj.field = expr` — mutate an existing binding or table field.
    ///
    /// Scope note (v1): reassignment updates the binding in the current block's local env.
    /// It does NOT propagate outward to enclosing scopes — that requires a scope chain
    /// (deferred). Inside a `for` loop body the loop's accumulated env is used, so
    /// accumulator patterns (`sum = sum + i`) work correctly within the loop.
    Reassign {
        target: Expression,
        value: Expression,
    },
    Return(ReturnStatement),
    If(IfStatement),
    Block(BlockStatement),
    Expression(Expression),
    ForIn {
        binding: Ident,
        iterable: Expression,
        body: BlockStatement,
    },
    While {
        condition: Expression,
        body: BlockStatement,
    },
    Break,
    Continue,
    Import {
        /// `true` for `import ast { ... } from "..."`.  AST imports bind
        /// deferred, materialized component templates; ordinary imports bind
        /// evaluated runtime values (including detached live components).
        ast: bool,
        items: Vec<ImportItem>,
        path: String,
    },
    /// `type Name = { field: Type, other?: Type }` — names a table shape for
    /// annotations (`fn f(options: Name)`). Type-only: running it does
    /// nothing and binds nothing.
    TypeDecl {
        name: Ident,
        ty: TypeExpression,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct AssignmentStatement {
    pub name: Ident,
    pub value: Expression,
    /// `true` when declared with `export let` / `export fn`.
    pub exported: bool,
    /// `let name: Type = value`; evaluation ignores it.
    pub ty: Option<TypeExpression>,
}

/// One item in an `import { ... } from "..."` list.
#[derive(Debug, Clone, PartialEq)]
pub enum ImportItem {
    /// `{ name }` — import a named export.
    Named(Ident),
    /// `{ name as alias }` — import a named export under a different local name.
    NamedAlias { name: Ident, alias: Ident },
    /// `{ 0 as alias }` — import the Nth root CE emit, bound to `alias`.
    PositionalAlias { index: usize, alias: Ident },
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReturnStatement {
    pub value: Option<Expression>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct IfStatement {
    pub condition: Expression,
    pub then_branch: BlockStatement,
    pub else_branch: Option<ElseBranch>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ElseBranch {
    Block(BlockStatement),
    If(Box<IfStatement>),
}
