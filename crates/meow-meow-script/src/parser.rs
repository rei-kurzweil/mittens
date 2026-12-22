use crate::ast::{
    AssignmentStatement, BinOpKind, BlockStatement, CallExpression, ComponentExpression,
    ConstructorCall, ElseBranch, Expression, FunctionAnnotations, Ident, IfStatement, ImportItem, ReturnStatement, Span,
    Statement, StatementSpans, TableFieldValue, TypeExpression, TypeField, UnaryOpKind,
    POSITIONAL_COMPONENT_CONSTRUCTOR,
};
use crate::token::{Token, TokenKind};
use std::collections::HashSet;

#[derive(Debug, Clone, PartialEq)]
pub struct ParseError {
    pub message: String,
    pub token_index: usize,
    pub span: Span,
}

pub struct MeowMeowParser {
    tokens: Vec<Token>,
    pos: usize,
    component_names: Option<HashSet<String>>,
    non_component_names: HashSet<String>,
    bound_names: HashSet<String>,
    static_component_apis: HashSet<String>,
    open_uppercase_components: bool,
    /// The runtime spec's component names are authoritative (strict
    /// policy): an unregistered uppercase name followed by a block is
    /// component syntax only at the head of a statement, so a mistyped
    /// component still reports as unknown while `x >= LIMIT { ... }` keeps
    /// LIMIT a value.
    strict_catalog: bool,
    /// Token index of the current expression statement's first token.
    statement_start: Option<usize>,
}

impl MeowMeowParser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Self {
            tokens,
            pos: 0,
            component_names: None,
            non_component_names: HashSet::new(),
            bound_names: HashSet::new(),
            static_component_apis: HashSet::new(),
            open_uppercase_components: true,
            strict_catalog: false,
            statement_start: None,
        }
    }

    /// Construct a parser whose component-expression disambiguation is driven
    /// by a runtime catalog. Names are matched case-insensitively.
    pub fn with_component_names(
        tokens: Vec<Token>,
        names: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        Self {
            tokens,
            pos: 0,
            component_names: Some(
                names
                    .into_iter()
                    .map(|name| name.into().to_lowercase())
                    .collect(),
            ),
            non_component_names: HashSet::new(),
            bound_names: HashSet::new(),
            static_component_apis: HashSet::new(),
            // Strict runtimes still parse uppercase component-shaped syntax
            // at the head of a statement; the runtime catalog then reports an
            // unknown component instead of silently interpreting it as
            // unrelated expressions. Inside an expression only registered
            // names are components (see `starts_component_block`).
            open_uppercase_components: true,
            strict_catalog: true,
            statement_start: None,
        }
    }

    /// Like [`Self::with_component_names`], while reserving configured
    /// namespace spellings from uppercase component-expression parsing.
    pub fn with_component_names_and_namespaces(
        tokens: Vec<Token>,
        names: impl IntoIterator<Item = impl Into<String>>,
        namespaces: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        let mut parser = Self::with_component_names(tokens, names);
        parser.non_component_names = namespaces
            .into_iter()
            .map(|name| name.into().to_lowercase())
            .collect();
        parser
    }

    /// Construct a parser that recognizes registered names and arbitrary
    /// structural component names matching ASCII `[A-Z][A-Za-z0-9_]*`.
    pub fn with_open_component_names(
        tokens: Vec<Token>,
        names: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        Self {
            tokens,
            pos: 0,
            component_names: Some(
                names
                    .into_iter()
                    .map(|name| name.into().to_lowercase())
                    .collect(),
            ),
            non_component_names: HashSet::new(),
            bound_names: HashSet::new(),
            static_component_apis: HashSet::new(),
            open_uppercase_components: true,
            strict_catalog: false,
            statement_start: None,
        }
    }

    /// Open-component variant of
    /// [`Self::with_component_names_and_namespaces`].
    pub fn with_open_component_names_and_namespaces(
        tokens: Vec<Token>,
        names: impl IntoIterator<Item = impl Into<String>>,
        namespaces: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        let mut parser = Self::with_open_component_names(tokens, names);
        parser.non_component_names = namespaces
            .into_iter()
            .map(|name| name.into().to_lowercase())
            .collect();
        parser
    }

    /// Like [`Self::with_component_names_and_namespaces`], while allowing a
    /// component type to expose named static APIs. A registered static call
    /// such as `AudioInput.devices()` remains a normal call expression, while
    /// `AudioInput.device_number(1) {}` remains a component constructor.
    pub fn with_component_names_namespaces_and_static_apis(
        tokens: Vec<Token>,
        names: impl IntoIterator<Item = impl Into<String>>,
        namespaces: impl IntoIterator<Item = impl Into<String>>,
        static_component_apis: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        let mut parser = Self::with_component_names_and_namespaces(tokens, names, namespaces);
        parser.static_component_apis = static_component_apis
            .into_iter()
            .map(|path| path.into().to_lowercase())
            .collect();
        parser
    }

    /// Open-component variant of
    /// [`Self::with_component_names_namespaces_and_static_apis`].
    pub fn with_open_component_names_namespaces_and_static_apis(
        tokens: Vec<Token>,
        names: impl IntoIterator<Item = impl Into<String>>,
        namespaces: impl IntoIterator<Item = impl Into<String>>,
        static_component_apis: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        let mut parser = Self::with_open_component_names_and_namespaces(tokens, names, namespaces);
        parser.static_component_apis = static_component_apis
            .into_iter()
            .map(|path| path.into().to_lowercase())
            .collect();
        parser
    }

    fn is_component_name(&self, name: &str) -> bool {
        !self.bound_names.contains(name)
            && !self.non_component_names.contains(&name.to_lowercase())
            && (self
                .component_names
                .as_ref()
                .is_some_and(|names| names.contains(&name.to_lowercase()))
                || self.open_uppercase_components && is_open_component_name(name))
    }

    /// Whether `name { ... }` (the identifier at token `index`) is a
    /// component expression rather than a value followed by a block.
    fn starts_component_block(&self, name: &str, index: usize) -> bool {
        if !self.is_component_name(name) {
            return false;
        }
        let registered = self
            .component_names
            .as_ref()
            .is_some_and(|names| names.contains(&name.to_lowercase()));
        registered || !self.strict_catalog || self.statement_start == Some(index)
    }

    fn is_static_component_api(&self, component: &str) -> bool {
        matches!(self.peek_kind(), TokenKind::Dot)
            && matches!(
                self.tokens.get(self.pos + 1).map(|token| &token.kind),
                Some(TokenKind::Ident(_))
            )
            && self.static_component_apis.contains(
                &format!(
                    "{}.{}",
                    component,
                    match self.tokens.get(self.pos + 1).map(|token| &token.kind) {
                        Some(TokenKind::Ident(method)) => method,
                        _ => unreachable!("checked above"),
                    }
                )
                .to_lowercase(),
            )
    }

    pub fn parse_program(self) -> Result<Vec<Statement>, ParseError> {
        Ok(self.parse_program_block()?.statements)
    }

    /// The program as a block, with each top-level statement's source span.
    pub fn parse_program_block(mut self) -> Result<BlockStatement, ParseError> {
        let mut statements = Vec::new();
        let mut spans = Vec::new();
        while !self.is_eof() {
            if self.try_consume(&TokenKind::Semicolon) {
                continue;
            }
            self.parse_spanned_statement(&mut statements, &mut spans)?;
        }
        Ok(BlockStatement {
            statements,
            spans: StatementSpans(spans),
        })
    }

    /// Parse one statement and record the source range it covered.
    fn parse_spanned_statement(
        &mut self,
        statements: &mut Vec<Statement>,
        spans: &mut Vec<Span>,
    ) -> Result<(), ParseError> {
        let start = self.tokens[self.pos].span.start;
        statements.push(self.parse_statement()?);
        let end = self.pos.checked_sub(1).map_or(start, |last| self.tokens[last].span.end);
        spans.push(Span::new(start, end.max(start)));
        Ok(())
    }

    fn parse_statement(&mut self) -> Result<Statement, ParseError> {
        if self.at_type_declaration() {
            return self.parse_type_declaration();
        }
        match self.peek_kind() {
            TokenKind::Let => {
                self.consume(&TokenKind::Let)?;
                let name = self.expect_ident()?;
                let ty = self.parse_optional_annotation()?;
                self.consume(&TokenKind::Eq)?;
                let value = self.parse_expression()?;
                self.bound_names.insert(name.0.clone());
                self.try_consume(&TokenKind::Semicolon);
                Ok(Statement::Assignment(AssignmentStatement {
                    name,
                    value,
                    exported: false,
                    ty,
                }))
            }
            TokenKind::Fn => {
                self.bump(); // consume `fn`
                // `fn name(params) { body }` — named function sugar for `let name = fn(params) { body }`
                if matches!(self.peek_kind(), TokenKind::Ident(_)) {
                    let name = self.expect_ident()?;
                    let func = self.parse_fn_body()?;
                    self.try_consume(&TokenKind::Semicolon);
                    Ok(Statement::Assignment(AssignmentStatement {
                        name,
                        value: func,
                        exported: false,
                        ty: None,
                    }))
                } else {
                    // anonymous fn in statement position — unusual but valid
                    let func = self.parse_fn_body()?;
                    self.try_consume(&TokenKind::Semicolon);
                    Ok(Statement::Expression(func))
                }
            }
            TokenKind::Export => {
                self.bump(); // consume 'export'
                let exported = true;
                match self.peek_kind() {
                    TokenKind::Let => {
                        self.bump();
                        let name = self.expect_ident()?;
                        let ty = self.parse_optional_annotation()?;
                        self.consume(&TokenKind::Eq)?;
                        let value = self.parse_expression()?;
                        self.bound_names.insert(name.0.clone());
                        self.try_consume(&TokenKind::Semicolon);
                        Ok(Statement::Assignment(AssignmentStatement {
                            name,
                            value,
                            exported,
                            ty,
                        }))
                    }
                    TokenKind::Fn => {
                        self.bump();
                        let name = self.expect_ident()?;
                        let func = self.parse_fn_body()?;
                        self.try_consume(&TokenKind::Semicolon);
                        Ok(Statement::Assignment(AssignmentStatement {
                            name,
                            value: func,
                            exported,
                            ty: None,
                        }))
                    }
                    _ if self.at_type_declaration() => Err(self.err(
                        "export type is not supported yet; declare the type in the file whose functions take it",
                    )),
                    _ => Err(self.err("Expected 'let' or 'fn' after 'export'")),
                }
            }
            TokenKind::Import => {
                self.bump(); // consume 'import'
                // `import ast { ... }`; `ast` is a word here, not a keyword.
                let ast = self.is_word("ast")
                    && matches!(self.peek_kind_at(1), TokenKind::LBrace)
                    && self.try_consume_word("ast");
                self.consume(&TokenKind::LBrace)?;
                let mut items = Vec::new();
                if !self.try_consume(&TokenKind::RBrace) {
                    loop {
                        match self.peek_kind().clone() {
                            TokenKind::Number(n) => {
                                self.bump();
                                let index = n as usize;
                                self.consume_word("as")?;
                                let alias = self.expect_ident()?;
                                items.push(ImportItem::PositionalAlias { index, alias });
                            }
                            TokenKind::Ident(_) => {
                                let name = self.expect_ident()?;
                                if self.try_consume_word("as") {
                                    let alias = self.expect_ident()?;
                                    items.push(ImportItem::NamedAlias { name, alias });
                                } else {
                                    items.push(ImportItem::Named(name));
                                }
                            }
                            _ => {
                                return Err(
                                    self.err("Expected identifier or number in import list")
                                );
                            }
                        }
                        if !self.try_consume(&TokenKind::Comma) {
                            break;
                        }
                        if matches!(self.peek_kind(), TokenKind::RBrace) {
                            break; // trailing comma
                        }
                    }
                    self.consume(&TokenKind::RBrace)?;
                }
                self.consume_word("from")?;
                let path = match self.peek_kind().clone() {
                    TokenKind::String(s) => {
                        self.bump();
                        s
                    }
                    _ => return Err(self.err("Expected string path after 'from'")),
                };
                self.try_consume(&TokenKind::Semicolon);
                // Imported values bind their local names, so an imported
                // constant before a block (`if x >= LIMIT { ... }`) stays a
                // value, as a `let` would. `import ast` may bring component
                // templates, which keep their component syntax.
                if !ast {
                    for item in &items {
                        let local = match item {
                            ImportItem::Named(name) => name,
                            ImportItem::NamedAlias { alias, .. } => alias,
                            ImportItem::PositionalAlias { alias, .. } => alias,
                        };
                        self.bound_names.insert(local.0.clone());
                    }
                }
                Ok(Statement::Import { ast, items, path })
            }
            TokenKind::Return => {
                self.consume(&TokenKind::Return)?;
                if matches!(self.peek_kind(), TokenKind::Semicolon | TokenKind::RBrace) {
                    self.try_consume(&TokenKind::Semicolon);
                    return Ok(Statement::Return(ReturnStatement { value: None }));
                }
                let value = self.parse_expression()?;
                self.try_consume(&TokenKind::Semicolon);
                Ok(Statement::Return(ReturnStatement { value: Some(value) }))
            }
            TokenKind::If => Ok(Statement::If(self.parse_if_statement()?)),
            TokenKind::For => {
                self.consume(&TokenKind::For)?;
                let binding = self.expect_ident()?;
                self.consume(&TokenKind::In)?;
                let iterable = self.parse_expression()?;
                // The binding shadows a component of the same name in the body
                // only, as function parameters do.
                let outer_bindings = self.bound_names.clone();
                self.bound_names.insert(binding.0.clone());
                let body = self.parse_block_statement()?;
                self.bound_names = outer_bindings;
                Ok(Statement::ForIn {
                    binding,
                    iterable,
                    body,
                })
            }
            TokenKind::While => {
                self.consume(&TokenKind::While)?;
                let condition = self.parse_expression()?;
                let body = self.parse_block_statement()?;
                Ok(Statement::While { condition, body })
            }
            TokenKind::Break => {
                self.bump();
                self.try_consume(&TokenKind::Semicolon);
                Ok(Statement::Break)
            }
            TokenKind::Continue => {
                self.bump();
                self.try_consume(&TokenKind::Semicolon);
                Ok(Statement::Continue)
            }
            TokenKind::LBrace => Ok(Statement::Block(self.parse_block_statement()?)),
            _ => {
                self.statement_start = Some(self.pos);
                let expr = self.parse_expression()?;
                if self.try_consume(&TokenKind::Eq) {
                    if !is_assignable_target(&expr) {
                        return Err(self.err("invalid reassignment target"));
                    }
                    let value = self.parse_expression()?;
                    self.try_consume(&TokenKind::Semicolon);
                    return Ok(Statement::Reassign {
                        target: expr,
                        value,
                    });
                }
                self.try_consume(&TokenKind::Semicolon);
                Ok(Statement::Expression(expr))
            }
        }
    }

    fn parse_block_statement(&mut self) -> Result<BlockStatement, ParseError> {
        self.consume(&TokenKind::LBrace)?;
        let outer_bindings = self.bound_names.clone();
        let mut statements = Vec::new();
        let mut spans = Vec::new();
        while !self.try_consume(&TokenKind::RBrace) {
            if self.is_eof() {
                return Err(self.err("Unterminated block"));
            }
            if self.try_consume(&TokenKind::Semicolon) {
                continue;
            }
            self.parse_spanned_statement(&mut statements, &mut spans)?;
        }
        self.bound_names = outer_bindings;
        Ok(BlockStatement {
            statements,
            spans: StatementSpans(spans),
        })
    }

    fn parse_if_statement(&mut self) -> Result<IfStatement, ParseError> {
        self.consume(&TokenKind::If)?;
        // No parentheses: `if condition { }` — condition is everything up to `{`
        let condition = self.parse_expression()?;
        let then_branch = self.parse_block_statement()?;
        let else_branch = if self.try_consume(&TokenKind::Else) {
            if matches!(self.peek_kind(), TokenKind::If) {
                Some(ElseBranch::If(Box::new(self.parse_if_statement()?)))
            } else {
                Some(ElseBranch::Block(self.parse_block_statement()?))
            }
        } else {
            None
        };
        Ok(IfStatement {
            condition,
            then_branch,
            else_branch,
        })
    }

    /// Pratt parser entry point.
    fn parse_expression(&mut self) -> Result<Expression, ParseError> {
        self.parse_expr_bp(0)
    }

    /// Pratt/precedence-climbing expression parser.
    /// `min_bp`: minimum binding power for the left side of the next infix op.
    fn parse_expr_bp(&mut self, min_bp: u8) -> Result<Expression, ParseError> {
        let mut lhs = self.parse_prefix()?;

        loop {
            if self.try_consume(&TokenKind::LBracket) {
                let index = self.parse_expression()?;
                self.consume(&TokenKind::RBracket)?;
                lhs = Expression::Index {
                    base: Box::new(lhs),
                    index: Box::new(index),
                };
                continue;
            }

            if self.try_consume(&TokenKind::Dot) {
                let member = self.expect_component_method_ident()?;
                let dot_expr = Expression::BinaryOp {
                    op: BinOpKind::Dot,
                    lhs: Box::new(lhs),
                    rhs: Box::new(Expression::Identifier(member)),
                };
                lhs = if self.try_consume(&TokenKind::LParen) {
                    Expression::Call(CallExpression {
                        callee: Box::new(dot_expr),
                        args: self.parse_call_args()?,
                    })
                } else {
                    dot_expr
                };
                continue;
            }

            let Some((l_bp, r_bp, op)) = self.peek_infix_op() else {
                break;
            };
            if l_bp < min_bp {
                break;
            }
            self.bump(); // consume the operator token
            let rhs = self.parse_expr_bp(r_bp)?;
            lhs = Expression::BinaryOp {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            };
        }

        Ok(lhs)
    }

    /// Binding powers for infix operators. Returns (left_bp, right_bp, op).
    /// Left-associative: l_bp == r_bp - 1.
    fn peek_infix_op(&self) -> Option<(u8, u8, BinOpKind)> {
        match self.peek_kind() {
            TokenKind::PipePipe => Some((4, 5, BinOpKind::Or)),
            TokenKind::AmpAmp => Some((6, 7, BinOpKind::And)),
            TokenKind::EqEq => Some((8, 9, BinOpKind::Eq)),
            TokenKind::BangEq => Some((8, 9, BinOpKind::NotEq)),
            TokenKind::Lt => Some((10, 11, BinOpKind::Lt)),
            TokenKind::Gt => Some((10, 11, BinOpKind::Gt)),
            TokenKind::LtEq => Some((10, 11, BinOpKind::LtEq)),
            TokenKind::GtEq => Some((10, 11, BinOpKind::GtEq)),
            TokenKind::Plus => Some((12, 13, BinOpKind::Add)),
            TokenKind::Minus => Some((12, 13, BinOpKind::Sub)),
            TokenKind::Star => Some((14, 15, BinOpKind::Mul)),
            TokenKind::Slash => Some((14, 15, BinOpKind::Div)),
            TokenKind::Percent => Some((14, 15, BinOpKind::Rem)),
            _ => None,
        }
    }

    /// Parse prefix / atom expressions (nud).
    fn parse_prefix(&mut self) -> Result<Expression, ParseError> {
        match self.peek_kind() {
            // Unary minus
            TokenKind::Minus => {
                self.bump();
                let operand = self.parse_expr_bp(17)?;
                Ok(Expression::UnaryOp {
                    op: UnaryOpKind::Neg,
                    operand: Box::new(operand),
                })
            }
            // Logical not
            TokenKind::Bang => {
                self.bump();
                let operand = self.parse_expr_bp(17)?;
                Ok(Expression::UnaryOp {
                    op: UnaryOpKind::Not,
                    operand: Box::new(operand),
                })
            }
            // Grouped expression
            TokenKind::LParen => {
                self.bump();
                let inner = self.parse_expr_bp(0)?;
                self.consume(&TokenKind::RParen)?;
                Ok(inner)
            }
            // Function expression
            TokenKind::Fn => {
                self.bump();
                self.parse_fn_body()
            }
            // Literals
            TokenKind::String(_) => {
                if let TokenKind::String(s) = self.bump().kind {
                    Ok(Expression::String(s))
                } else {
                    unreachable!()
                }
            }
            TokenKind::Number(_) => {
                if let TokenKind::Number(n) = self.bump().kind {
                    Ok(Expression::Number(n))
                } else {
                    unreachable!()
                }
            }
            TokenKind::Dimension(_, _) => {
                if let TokenKind::Dimension(n, unit) = self.bump().kind {
                    Ok(Expression::Dimension(n, unit))
                } else {
                    unreachable!()
                }
            }
            TokenKind::True => {
                self.bump();
                Ok(Expression::Bool(true))
            }
            TokenKind::False => {
                self.bump();
                Ok(Expression::Bool(false))
            }
            TokenKind::Null => {
                self.bump();
                Ok(Expression::Null)
            }
            TokenKind::LBrace => self.parse_table(),
            TokenKind::LBracket => self.parse_array(),
            TokenKind::Ident(_) => self.parse_ident_leading_expression(),
            _ => Err(self.err("Unexpected token in expression")),
        }
    }

    /// Parse `(params) { body }` — the part of a function after the `fn` keyword (and optional name).
    fn parse_fn_body(&mut self) -> Result<Expression, ParseError> {
        self.consume(&TokenKind::LParen)?;
        let mut params = Vec::new();
        let mut param_types = Vec::new();
        if !matches!(self.peek_kind(), TokenKind::RParen) {
            loop {
                params.push(self.expect_ident()?);
                param_types.push(self.parse_optional_annotation()?);
                if !self.try_consume(&TokenKind::Comma) {
                    break;
                }
                if matches!(self.peek_kind(), TokenKind::RParen) {
                    break;
                }
            }
        }
        self.consume(&TokenKind::RParen)?;
        let returns = if self.try_consume(&TokenKind::Arrow) {
            Some(self.parse_type_name()?)
        } else {
            None
        };
        let annotations = (returns.is_some() || param_types.iter().any(Option::is_some)).then(|| {
            Box::new(FunctionAnnotations {
                params: param_types,
                returns,
            })
        });
        let outer_bindings = self.bound_names.clone();
        self.bound_names
            .extend(params.iter().map(|param| param.0.clone()));
        let body = self.parse_block_statement()?;
        self.bound_names = outer_bindings;
        Ok(Expression::Function { params, body, annotations })
    }

    /// `: Type` after a binding or parameter, if present.
    fn parse_optional_annotation(&mut self) -> Result<Option<TypeExpression>, ParseError> {
        if !self.try_consume(&TokenKind::Colon) {
            return Ok(None);
        }
        self.parse_type_name().map(Some)
    }

    /// `type Name =` on one line; `type` is a word here, not a keyword.
    fn at_type_declaration(&self) -> bool {
        self.is_word("type")
            && matches!(self.peek_kind_at(1), TokenKind::Ident(_))
            && !self.tokens[self.pos + 1].line_break_before
            && matches!(self.peek_kind_at(2), TokenKind::Eq)
    }

    /// `type Name = { field: Type, other?: Type }`.
    fn parse_type_declaration(&mut self) -> Result<Statement, ParseError> {
        self.bump(); // consume `type`
        let name = self.expect_ident()?;
        self.consume(&TokenKind::Eq)?;
        if !matches!(self.peek_kind(), TokenKind::LBrace) {
            return Err(self.err("a type declaration names a table shape: type Name = { field: Type }"));
        }
        let ty = self.parse_type_record()?;
        self.try_consume(&TokenKind::Semicolon);
        Ok(Statement::TypeDecl { name, ty })
    }

    /// The fields of a `type` declaration. A field's type is a name or another
    /// record; `name?:` marks it optional. Commas or newlines separate fields.
    fn parse_type_record(&mut self) -> Result<TypeExpression, ParseError> {
        let start = self.tokens[self.pos].span.start;
        self.consume(&TokenKind::LBrace)?;
        let mut fields: Vec<TypeField> = Vec::new();
        loop {
            if self.try_consume(&TokenKind::RBrace) {
                break;
            }
            if !fields.is_empty()
                && !self.try_consume(&TokenKind::Comma)
                && !self.tokens[self.pos].line_break_before
            {
                return Err(self.err("expected comma or newline between type fields"));
            }
            if self.try_consume(&TokenKind::RBrace) {
                break;
            }
            let field_start = self.tokens[self.pos].span.start;
            let name = self.expect_ident()?;
            if fields.iter().any(|field| field.name == name) {
                return Err(self.err("duplicate type field"));
            }
            let optional = self.try_consume(&TokenKind::Question);
            self.consume(&TokenKind::Colon)?;
            let ty = if matches!(self.peek_kind(), TokenKind::LBrace) {
                self.parse_type_record()?
            } else {
                self.parse_type_name()?
            };
            fields.push(TypeField {
                name,
                ty,
                span: Span::new(field_start, self.tokens[self.pos - 1].span.end),
                optional,
            });
        }
        Ok(TypeExpression::Record {
            fields,
            span: Span::new(start, self.tokens[self.pos - 1].span.end),
        })
    }

    /// The type in an annotation: a `: Type` or a function's `-> Type`.
    fn parse_type_name(&mut self) -> Result<TypeExpression, ParseError> {
        let span = self.tokens[self.pos].span.clone();
        let name = self.expect_ident()?;
        Ok(TypeExpression::Named { name, span })
    }

    fn parse_array(&mut self) -> Result<Expression, ParseError> {
        self.consume(&TokenKind::LBracket)?;
        let mut items = Vec::new();
        if self.try_consume(&TokenKind::RBracket) {
            return Ok(Expression::Array(items));
        }
        loop {
            items.push(self.parse_expression()?);
            if self.try_consume(&TokenKind::Comma) {
                if self.try_consume(&TokenKind::RBracket) {
                    break;
                }
                continue;
            }
            self.consume(&TokenKind::RBracket)?;
            break;
        }
        Ok(Expression::Array(items))
    }

    fn parse_table(&mut self) -> Result<Expression, ParseError> {
        let start = self.tokens[self.pos].span.start;
        self.consume(&TokenKind::LBrace)?;
        let mut fields = Vec::new();
        let mut type_fields = Vec::new();
        if self.try_consume(&TokenKind::RBrace) {
            return Ok(Expression::Table(fields));
        }
        loop {
            let field_start = self.tokens[self.pos].span.start;
            let name = self.expect_ident()?;
            if matches!(self.peek_kind(), TokenKind::Question) {
                return Err(self.err("optional fields (`name?: Type`) belong in a `type` declaration"));
            }
            if self.try_consume(&TokenKind::Colon) {
                if !fields.is_empty() {
                    return Err(self.err("mixed type and value fields are not supported yet"));
                }
                let span = self.tokens[self.pos].span.clone();
                let type_name = self.expect_ident()?;
                if type_fields
                    .iter()
                    .any(|field: &TypeField| field.name == name)
                {
                    return Err(self.err("duplicate type field"));
                }
                type_fields.push(TypeField {
                    name,
                    ty: TypeExpression::Named {
                        name: type_name,
                        span,
                    },
                    span: Span::new(field_start, self.tokens[self.pos - 1].span.end),
                    optional: false,
                });
            } else {
                if !type_fields.is_empty() {
                    return Err(self.err("mixed type and value fields are not supported yet"));
                }
                self.consume(&TokenKind::Eq)?;
                let value = self.parse_expression()?;
                fields.push(TableFieldValue { name, value });
            }

            if self.try_consume(&TokenKind::Comma) {
                if self.try_consume(&TokenKind::RBrace) {
                    break;
                }
                continue;
            }
            if self.try_consume(&TokenKind::RBrace) {
                break;
            }
            if !type_fields.is_empty() && !self.tokens[self.pos].line_break_before {
                return Err(self.err("expected comma or newline between type fields"));
            }
        }
        if type_fields.is_empty() {
            Ok(Expression::Table(fields))
        } else {
            Ok(Expression::Type(TypeExpression::Record {
                fields: type_fields,
                span: Span::new(start, self.tokens[self.pos - 1].span.end),
            }))
        }
    }

    /// Parse an expression that starts with an identifier.
    ///
    /// Disambiguates:
    /// - Uppercase `Type.method(args)[.method2(args2)...] [{body}]` → ComponentExpression
    /// - `ident(args)`                                              → free CallExpression
    /// - `UpperType { body }`                                       → ComponentExpression, no ctor
    /// - `ident`                                                    → bare Identifier
    fn parse_ident_leading_expression(&mut self) -> Result<Expression, ParseError> {
        let ident_index = self.pos;
        let ident = self.expect_ident()?;
        let is_builtin_table = matches!(ident.0.as_str(), "Math" | "MusicNote");
        let is_component_type = self.is_component_name(&ident.0);

        // `Type(args)` calls the component's default constructor (the host
        // registers it under POSITIONAL_COMPONENT_CONSTRUCTOR).
        if !is_builtin_table
            && is_component_type
            && ident
                .0
                .as_bytes()
                .first()
                .is_some_and(u8::is_ascii_uppercase)
            && !self.is_static_component_api(&ident.0)
            && self.try_consume(&TokenKind::LParen)
        {
            let args = self.parse_call_args()?;
            let constructor = POSITIONAL_COMPONENT_CONSTRUCTOR;
            let mut constructors = vec![ConstructorCall {
                method: Ident(constructor.into()),
                args,
            }];
            while self.try_consume(&TokenKind::Dot) {
                let method = self.expect_component_method_ident()?;
                self.consume(&TokenKind::LParen)?;
                constructors.push(ConstructorCall {
                    method,
                    args: self.parse_call_args()?,
                });
            }
            let body = if matches!(self.peek_kind(), TokenKind::LBrace) {
                self.parse_block_statement()?
            } else {
                BlockStatement::new(Vec::new())
            };
            return Ok(Expression::Component(ComponentExpression {
                component_type: ident,
                constructors,
                body,
            }));
        }

        if !is_builtin_table
            && is_component_type
            && !self.is_static_component_api(&ident.0)
            && self.try_consume(&TokenKind::Dot)
        {
            let method = self.expect_component_method_ident()?;
            self.consume(&TokenKind::LParen)?;
            let args = self.parse_call_args()?;

            // `Type.method(args)[.chain(args)...] [{body}]` → ComponentExpression
            let mut constructors = vec![ConstructorCall { method, args }];
            while self.try_consume(&TokenKind::Dot) {
                let chained = self.expect_component_method_ident()?;
                self.consume(&TokenKind::LParen)?;
                let chained_args = self.parse_call_args()?;
                constructors.push(ConstructorCall {
                    method: chained,
                    args: chained_args,
                });
            }
            let body = if matches!(self.peek_kind(), TokenKind::LBrace) {
                self.parse_block_statement()?
            } else {
                BlockStatement::new(Vec::new())
            };
            return Ok(Expression::Component(ComponentExpression {
                component_type: ident,
                constructors,
                body,
            }));
        }

        // `ident(args)` → free call expression
        if self.try_consume(&TokenKind::LParen) {
            let args = self.parse_call_args()?;
            return Ok(Expression::Call(CallExpression {
                callee: Box::new(Expression::Identifier(ident)),
                args,
            }));
        }

        // `ident { body }` → component expression, no constructor.
        // Convention: component type names always start uppercase; lowercase = variable.
        // This prevents `if flag { ... }` from consuming `flag {` as a component expression.
        let is_component_type = self.starts_component_block(&ident.0, ident_index);
        if !is_builtin_table && is_component_type && matches!(self.peek_kind(), TokenKind::LBrace) {
            let body = self.parse_block_statement()?;
            return Ok(Expression::Component(ComponentExpression {
                component_type: ident,
                constructors: vec![],
                body,
            }));
        }

        // bare identifier
        Ok(Expression::Identifier(ident))
    }

    fn parse_call_args(&mut self) -> Result<Vec<Expression>, ParseError> {
        let mut args = Vec::new();
        if self.try_consume(&TokenKind::RParen) {
            return Ok(args);
        }
        loop {
            args.push(self.parse_expression()?);
            if self.try_consume(&TokenKind::Comma) {
                if self.try_consume(&TokenKind::RParen) {
                    break;
                }
                continue;
            }
            self.consume(&TokenKind::RParen)?;
            break;
        }
        Ok(args)
    }

    fn expect_ident(&mut self) -> Result<Ident, ParseError> {
        // Report the offending token, not the one after it.
        if !matches!(self.peek_kind(), TokenKind::Ident(_)) {
            return Err(self.err("Expected identifier"));
        }
        match self.bump().kind {
            TokenKind::Ident(s) => Ok(Ident(s)),
            _ => unreachable!("checked above"),
        }
    }

    /// Component method names occupy a namespace after `.`
    /// (`Amplitude.rolling_window(...).from(source)`).
    fn expect_component_method_ident(&mut self) -> Result<Ident, ParseError> {
        self.expect_ident()
    }

    /// Whether the next token is the plain word `word` (a contextual
    /// keyword such as `from` in an import).
    fn is_word(&self, word: &str) -> bool {
        matches!(self.peek_kind(), TokenKind::Ident(name) if name == word)
    }

    fn try_consume_word(&mut self, word: &str) -> bool {
        if self.is_word(word) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn consume_word(&mut self, word: &str) -> Result<(), ParseError> {
        if self.try_consume_word(word) {
            Ok(())
        } else {
            Err(self.err(&format!("Expected '{word}'")))
        }
    }

    fn peek_kind_at(&self, offset: usize) -> &TokenKind {
        self.tokens
            .get(self.pos + offset)
            .map(|t| &t.kind)
            .unwrap_or(&TokenKind::Eof)
    }

    fn consume(&mut self, kind: &TokenKind) -> Result<(), ParseError> {
        if self.try_consume(kind) {
            Ok(())
        } else {
            Err(self.err(&format!("Expected {:?}", kind)))
        }
    }

    fn try_consume(&mut self, kind: &TokenKind) -> bool {
        if std::mem::discriminant(self.peek_kind()) == std::mem::discriminant(kind) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn bump(&mut self) -> Token {
        let t = self.tokens.get(self.pos).cloned().unwrap_or(Token {
            kind: TokenKind::Eof,
            span: crate::ast::Span::new(0, 0),
            line_break_before: false,
        });
        self.pos += 1;
        t
    }

    fn peek_kind(&self) -> &TokenKind {
        self.tokens
            .get(self.pos)
            .map(|t| &t.kind)
            .unwrap_or(&TokenKind::Eof)
    }

    fn is_eof(&self) -> bool {
        matches!(self.peek_kind(), TokenKind::Eof)
    }

    fn err(&self, message: &str) -> ParseError {
        let span = self
            .tokens
            .get(self.pos)
            .map(|t| t.span.clone())
            .unwrap_or(Span::new(0, 0));
        ParseError {
            message: message.to_string(),
            token_index: self.pos,
            span,
        }
    }
}

fn is_open_component_name(name: &str) -> bool {
    let mut bytes = name.bytes();
    bytes.next().is_some_and(|byte| byte.is_ascii_uppercase())
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

fn is_assignable_target(expr: &Expression) -> bool {
    match expr {
        Expression::Identifier(_) => true,
        Expression::Index { base, .. } => is_assignable_target(base),
        Expression::BinaryOp {
            op: crate::ast::BinOpKind::Dot,
            lhs,
            rhs,
        } => is_assignable_target(lhs) && matches!(rhs.as_ref(), Expression::Identifier(_)),
        _ => false,
    }
}

#[cfg(test)]
mod annotation_tests {
    use crate::ast::{Expression, Statement, TypeExpression};

    fn parse(source: &str) -> Vec<Statement> {
        let tokens = crate::MeowMeowTokenizer::new(source).tokenize().unwrap();
        super::MeowMeowParser::new(tokens).parse_program().unwrap()
    }

    fn type_name(ty: &Option<TypeExpression>) -> Option<&str> {
        match ty {
            Some(TypeExpression::Named { name, .. }) => Some(&name.0),
            _ => None,
        }
    }

    #[test]
    fn lets_parameters_and_returns_take_postfix_annotations() {
        let program = parse(
            "let speed: f32 = 2.0\nexport let label: str = \"x\"\nfn scale(v: vec3, by) -> vec3 { return v }",
        );
        let Statement::Assignment(speed) = &program[0] else { panic!() };
        assert_eq!(type_name(&speed.ty), Some("f32"));
        let Statement::Assignment(label) = &program[1] else { panic!() };
        assert_eq!(type_name(&label.ty), Some("str"));
        let Statement::Assignment(scale) = &program[2] else { panic!() };
        let Expression::Function { annotations: Some(annotations), .. } = &scale.value else {
            panic!("expected annotations on {:?}", scale.value)
        };
        assert_eq!(type_name(&annotations.params[0]), Some("vec3"));
        assert_eq!(type_name(&annotations.params[1]), None);
        assert_eq!(type_name(&annotations.returns), Some("vec3"));
    }

    #[test]
    fn unannotated_code_parses_as_before() {
        let program = parse("let a = 1\nfn f(x) { return x }\non(a, \"Click\", fn(e) { print(e) })");
        let Statement::Assignment(a) = &program[0] else { panic!() };
        assert!(a.ty.is_none());
        let Statement::Assignment(f) = &program[1] else { panic!() };
        assert!(matches!(&f.value, Expression::Function { annotations: None, .. }));
    }

    #[test]
    fn annotations_survive_unparsing() {
        let source = "let speed: f32 = 2.0\nfn scale(v: vec3, by: f32) -> vec3 { return v }";
        let program = parse(source);
        let text = crate::unparser::unparse_program(&program);
        assert!(text.contains("let speed: f32 = 2.0"), "{text}");
        assert!(text.contains("fn scale(v: vec3, by: f32) -> vec3 {"), "{text}");
        // Annotation spans move with the formatting, so compare text: the
        // unparsed form unparses to itself.
        assert_eq!(crate::unparser::unparse_program(&parse(&text)), text);
    }

    fn parse_error(source: &str) -> String {
        let tokens = crate::MeowMeowTokenizer::new(source).tokenize().unwrap();
        super::MeowMeowParser::new(tokens).parse_program().unwrap_err().message
    }

    #[test]
    fn return_types_follow_an_arrow_and_the_old_colon_is_an_error() {
        let program = parse("let f = fn(x: f32) -> f32 { return x }");
        let Statement::Assignment(f) = &program[0] else { panic!() };
        let Expression::Function { annotations: Some(annotations), .. } = &f.value else { panic!() };
        assert_eq!(type_name(&annotations.returns), Some("f32"));
        parse_error("fn f(x: f32): f32 { return x }");
    }

    #[test]
    fn pipe_and_query_operators_are_gone() {
        assert!(crate::MeowMeowTokenizer::new("let a = 1 |> f").tokenize().is_err());
        parse_error("let t = world -> \"#hero\"");
    }

    #[test]
    fn type_declarations_take_optional_and_nested_fields() {
        let source = "type Options = {\n    color: vec4\n    height?: f32, flicker?: bool\n    trim?: { width: f32 }\n}\nfn lamp(options: Options) { }";
        let program = parse(source);
        let Statement::TypeDecl { name, ty: TypeExpression::Record { fields, .. } } = &program[0] else {
            panic!("expected a type declaration: {:?}", program[0])
        };
        assert_eq!(name.0, "Options");
        let shape: Vec<_> = fields.iter().map(|field| (field.name.0.as_str(), field.optional)).collect();
        assert_eq!(shape, [("color", false), ("height", true), ("flicker", true), ("trim", true)]);
        assert!(matches!(&fields[3].ty, TypeExpression::Record { fields, .. } if fields.len() == 1));

        let text = crate::unparser::unparse_program(&program);
        assert!(text.contains("type Options = {"), "{text}");
        assert!(text.contains("height?: f32"), "{text}");
        assert_eq!(crate::unparser::unparse_program(&parse(&text)), text);
    }

    #[test]
    fn type_stays_an_ordinary_name_outside_declarations() {
        let program = parse("let type = 1\ntype = 2\nlet t = { type = \"lamp\" }\nprint(t.type)");
        assert_eq!(program.len(), 4);
        assert!(matches!(&program[0], Statement::Assignment(_)));
        assert!(matches!(&program[1], Statement::Reassign { .. }));
    }

    #[test]
    fn optional_fields_belong_to_type_declarations() {
        assert!(parse_error("let r = { width?: f32 }").contains("type"));
        assert!(parse_error("export type Options = { width: f32 }").contains("export type"));
        assert!(parse_error("type Options = { width: f32 height: f32 }").contains("comma or newline"));
    }
}

#[cfg(test)]
mod span_tests {
    use crate::ast::{Expression, Statement};

    #[test]
    fn statements_record_their_source_lines() {
        let source = "let a = 1\n\nfn f(x) {\n    let y = x + 1\n    return y\n}\nf(a)";
        let tokens = crate::MeowMeowTokenizer::new(source).tokenize().unwrap();
        let program = super::MeowMeowParser::new(tokens).parse_program_block().unwrap();
        let lines: Vec<_> = (0..program.statements.len())
            .map(|i| program.span_of(i).unwrap().line_column(source).0)
            .collect();
        assert_eq!(lines, [1, 3, 7]);

        let Statement::Assignment(f) = &program.statements[1] else {
            panic!("expected fn assignment, got {:?}", program.statements[1]);
        };
        let Expression::Function { body, .. } = &f.value else {
            panic!("expected function");
        };
        let inner: Vec<_> = (0..body.statements.len())
            .map(|i| body.span_of(i).unwrap().line_column(source))
            .collect();
        assert_eq!(inner, [(4, 5), (5, 5)]);
        let first = body.span_of(0).unwrap();
        assert_eq!(&source[first.start..first.end], "let y = x + 1");
    }

    #[test]
    fn spans_do_not_affect_equality_and_code_built_blocks_have_none() {
        let parse = |source: &str| {
            let tokens = crate::MeowMeowTokenizer::new(source).tokenize().unwrap();
            super::MeowMeowParser::new(tokens).parse_program_block().unwrap()
        };
        assert_eq!(parse("let a = 1"), parse("\n\n   let a = 1"));
        let mut built = crate::ast::BlockStatement::new(parse("let a = 1").statements);
        assert!(built.span_of(0).is_none());
        let mut parsed = parse("let a = 1");
        parsed.statements.push(built.statements.remove(0));
        assert!(parsed.span_of(0).is_none(), "spans out of step with statements");
    }
}

#[cfg(test)]
mod member_tests {
    #[test]
    fn contextual_from_is_valid_on_an_ordinary_receiver() {
        let tokens = crate::MeowMeowTokenizer::new(
            r#"let x = socket.subscribe("pose").from("127.0.0.1:7010").type(kind)"#,
        )
        .tokenize()
        .unwrap();
        super::MeowMeowParser::new(tokens).parse_program().unwrap();
    }

    #[test]
    fn for_binding_shadows_a_component_name_in_its_body_only() {
        let parse = |source: &str| {
            let tokens = crate::MeowMeowTokenizer::new(source).tokenize().unwrap();
            let program = super::MeowMeowParser::with_component_names(tokens, ["Text"])
                .parse_program()
                .unwrap();
            format!("{program:?}")
        };
        let looped = parse(r#"for text in items { text.set_text("x") }"#);
        assert!(!looped.contains("ComponentExpression"), "{looped}");
        let after = parse(r#"for text in items { } text.set_text("x")"#);
        assert!(after.contains("ComponentExpression"), "{after}");
    }

    #[test]
    fn a_call_on_any_component_name_is_its_default_constructor() {
        for name in ["Text", "XRHand"] {
            let source = format!("{name}(1, 2) {{}}");
            let tokens = crate::MeowMeowTokenizer::new(&source).tokenize().unwrap();
            let program = super::MeowMeowParser::with_component_names(tokens, [name])
                .parse_program()
                .unwrap();
            let debug = format!("{program:?}");
            assert!(debug.contains(crate::ast::POSITIONAL_COMPONENT_CONSTRUCTOR), "{debug}");
        }
    }

    #[test]
    fn an_imported_constant_before_a_block_is_a_value() {
        let parse = |source: &str| {
            let tokens = crate::MeowMeowTokenizer::new(source).tokenize().unwrap();
            let program = super::MeowMeowParser::with_component_names(tokens, ["Text"])
                .parse_program()
                .unwrap();
            format!("{program:?}")
        };
        let imported = parse(
            r#"import { LIMIT, OTHER as ALIAS } from "./limits.mms"
            if x >= LIMIT { y = false }
            if x >= ALIAS { y = false }"#,
        );
        assert!(!imported.contains("ComponentExpression"), "{imported}");
        // With the runtime's names, an unregistered name inside an
        // expression is a value even when nothing bound it...
        let unbound = parse(r#"if x >= LIMIT { y = false }"#);
        assert!(!unbound.contains("ComponentExpression"), "{unbound}");
        // ...while at the head of a statement it is still component syntax,
        // so a mistyped component reports as unknown, and registered names
        // are components anywhere.
        let typo = parse(r#"Txet { "hi" }"#);
        assert!(typo.contains("ComponentExpression"), "{typo}");
        let registered = parse(r#"let label = Text { "hi" }"#);
        assert!(registered.contains("ComponentExpression"), "{registered}");
    }
}
