//! The parser: from tokens to a syntax tree.
//!
//! # Recursive descent
//!
//! The grammar (in [`crate::lang`]) is a set of rules, each saying what one kind of phrase is made
//! of: "a statement is a declaration, a `when`, or a chain", "a chain is a reference, then calls,
//! then maybe `=> bit`". The parser has one function per rule, and each function reads its phrase
//! from the front of the token list by calling the functions of the phrases inside it. That is
//! **recursive descent**: the call stack follows the shape of the program. A `when` block holds
//! statements, so `when_block` calls `statement`, which may call `when_block` again for a block
//! inside it. A `gate` definition's body is read the same way.
//!
//! Each function looks only at the next token to choose its way, so the parser never backtracks:
//! it reads the program once, front to back, and at any token that fits no rule it stops with an
//! error at that token's place.
//!
//! # Expressions and precedence
//!
//! `2pi/3 + 1` must mean `((2pi)/3) + 1`. The usual way to get that from recursive descent is one
//! rule per level of binding strength, the loosest on the outside:
//!
//! ```text
//! sum     = product { ("+" | "-") product }     loosest: + and −
//! product = unary { ("*" | "/") unary }         tighter: × and ÷
//! unary   = "-" unary | power                   a leading minus
//! power   = atom [ "^" unary ]                  tightest: a power
//! atom    = number | "len" "(" reference ")" | reference | "(" sum ")"
//! ```
//!
//! `sum` reads products and joins them with `+`; a `product` reads atoms and joins them with `×`;
//! so the `×` joins happen first, inside, which is what binding more tightly means. The loops
//! join from the left, so `8/2/2` is `(8/2)/2 = 2`, as in arithmetic.
//!
//! A power is the other way round, as in mathematics: `2^3^2` is `2^(3^2) = 2⁹`, because
//! `aᵇᶜ` written as a tower means `a^(bᶜ)` (the other grouping, `(a^b)^c`, is just `a^(bc)` and
//! needs no tower). The parser gets that by reading the exponent with `unary`, which reads a whole
//! power again, instead of looping. And `-2^2` is `-(2^2) = -4`, the minus applied last, again as
//! in mathematics, because `unary` takes the minus before it reads the power.
//!
//! The tree only records what was written. What the names mean (a qubit, a bit, `pi`) and whether
//! the units agree is the compiler's job (`compiler.rs`).

use crate::error::Error;
use crate::lang::lexer::{Span, Token, TokenKind};

/// A whole program: its statements, in order.
#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    /// The statements.
    pub statements: Vec<Statement>,
}

/// Whether a declaration makes qubits or classical bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// `qubit`.
    Qubit,
    /// `bit`.
    Bit,
}

/// One statement.
#[derive(Clone, Debug, PartialEq)]
pub enum Statement {
    /// `qubit a, b, q[4]` or `bit m, out[2]`.
    Declare {
        /// Qubits or bits.
        kind: Kind,
        /// The names declared, each with its register size if it has one.
        names: Vec<Declared>,
        /// Where the keyword is.
        span: Span,
    },
    /// `subject.call.call(args) => bit`: calls on one wire, then maybe a measurement.
    Chain {
        /// The qubit (or register) the calls act on.
        subject: Reference,
        /// The calls, in order.
        calls: Vec<Call>,
        /// The bit (or register) the subject is measured into, after the calls.
        measure: Option<Reference>,
    },
    /// `when bit { … }` or `when !bit { … }`: the body runs only if the bit reads 1 (or 0).
    When {
        /// True for `!bit`: run when the bit reads 0.
        negated: bool,
        /// The bit read.
        bit: Reference,
        /// The statements inside the braces.
        body: Vec<Statement>,
        /// Where `when` is.
        span: Span,
    },
    /// `gate name(a, q[], theta) { … }`: a new gate, made of the statements in its body.
    Gate {
        /// The gate's name, called as `.name(…)`.
        name: String,
        /// The parameters. The first is the qubit (or register) the gate is called on.
        params: Vec<Param>,
        /// The statements inside the braces.
        body: Vec<Statement>,
        /// Where the gate's name is.
        span: Span,
    },
    /// `use fourier.qft, controlled.toffoli`: gates taken from the language's library.
    Use {
        /// The gates taken, each with its module.
        items: Vec<Imported>,
        /// Where `use` is.
        span: Span,
    },
    /// `for i in start..end { … }`: the body once for each whole number from `start` up to, but
    /// not including, `end`.
    For {
        /// The loop variable.
        var: String,
        /// Where the loop variable is.
        var_span: Span,
        /// The first value.
        start: Expr,
        /// The value the loop stops before.
        end: Expr,
        /// The statements inside the braces.
        body: Vec<Statement>,
        /// Where `for` is.
        span: Span,
    },
}

/// One gate named in a `use`: `fourier.qft`.
#[derive(Clone, Debug, PartialEq)]
pub struct Imported {
    /// The library module: `fourier`.
    pub module: String,
    /// The gate taken from it: `qft`.
    pub gate: String,
    /// Where the module's name is.
    pub span: Span,
}

/// A custom gate's parameter: `a`, or `q[]` for a whole register of any size.
#[derive(Clone, Debug, PartialEq)]
pub struct Param {
    /// The name.
    pub name: String,
    /// True for `name[]`: the parameter takes a whole register.
    pub register: bool,
    /// Where the name is.
    pub span: Span,
}

/// A declared name, with its size if it is a register (`q[4]`).
#[derive(Clone, Debug, PartialEq)]
pub struct Declared {
    /// The name.
    pub name: String,
    /// The register size, for `name[size]`.
    pub size: Option<usize>,
    /// Where the name is.
    pub span: Span,
}

/// A use of a name: `a`, or one element of a register, `q[2]` or `q[i + 1]`.
#[derive(Clone, Debug, PartialEq)]
pub struct Reference {
    /// The name.
    pub name: String,
    /// The index, for `name[index]`: an expression that must come to a whole number.
    pub index: Option<Box<Expr>>,
    /// Where the name is.
    pub span: Span,
}

/// One call in a chain: `.h`, `.ry(2pi/3)`, `.cnot(c)`.
#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    /// The name after the dot.
    pub name: String,
    /// The arguments, each an expression (a qubit is written as a reference expression).
    pub args: Vec<Expr>,
    /// Where the name is.
    pub span: Span,
}

/// An arithmetic expression, or a reference used as an argument.
#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    /// A number with its suffix (`200ns`, `2pi`, `0.5`).
    Number {
        /// The value as written.
        value: f64,
        /// The suffix, if any.
        suffix: Option<String>,
        /// Where it is.
        span: Span,
    },
    /// A name: a qubit, a constant such as `pi`, or a register element.
    Name(Reference),
    /// `-x`.
    Negate(Box<Expr>, Span),
    /// `len(q)`: the number of elements of a register.
    Len(Reference, Span),
    /// `a + b`, `a - b`, `a * b`, `a / b`, `a % b`, `a ^ b`.
    Binary {
        /// The operator: one of `+ - * / % ^`.
        op: char,
        /// The left side.
        left: Box<Expr>,
        /// The right side.
        right: Box<Expr>,
        /// Where the operator is.
        span: Span,
    },
}

impl Expr {
    /// Where the expression starts.
    pub fn span(&self) -> Span {
        match self {
            Expr::Number { span, .. } | Expr::Negate(_, span) | Expr::Len(_, span) => *span,
            Expr::Name(reference) => reference.span,
            Expr::Binary { left, .. } => left.span(),
        }
    }
}

/// Parse `tokens` (from [`crate::lang::lexer::tokenize`]) into a [`Program`]. Errors at the
/// first token that fits no rule.
pub fn parse(tokens: &[Token]) -> Result<Program, Error> {
    let mut parser = Parser { tokens, at: 0 };
    let statements = parser.statements(false)?;
    Ok(Program { statements })
}

/// Parse one arithmetic expression (the rule `sum`) starting at token `*at`, and move `*at` past
/// it. Device files (`device_file.rs`) write their values with the program's arithmetic, so they
/// share this rule rather than repeat it.
pub(crate) fn expression(tokens: &[Token], at: &mut usize) -> Result<Expr, Error> {
    let mut parser = Parser { tokens, at: *at };
    let expr = parser.sum()?;
    *at = parser.at;
    Ok(expr)
}

struct Parser<'t> {
    tokens: &'t [Token],
    at: usize,
}

impl Parser<'_> {
    fn peek(&self) -> &Token {
        &self.tokens[self.at.min(self.tokens.len() - 1)]
    }

    fn next(&mut self) -> Token {
        let token = self.peek().clone();
        if self.at < self.tokens.len() {
            self.at += 1;
        }
        token
    }

    fn at(&self, kind: &TokenKind) -> bool {
        &self.peek().kind == kind
    }

    fn expect(&mut self, kind: TokenKind, wanted: &str) -> Result<Token, Error> {
        if self.at(&kind) {
            Ok(self.next())
        } else {
            Err(self.unexpected(wanted))
        }
    }

    fn unexpected(&self, wanted: &str) -> Error {
        let token = self.peek();
        token.span.error(format!(
            "expected {wanted}, found {}",
            token.kind.describe()
        ))
    }

    fn name(&mut self, wanted: &str) -> Result<(String, Span), Error> {
        match self.peek().kind.clone() {
            TokenKind::Name(name) => {
                let span = self.next().span;
                Ok((name, span))
            }
            _ => Err(self.unexpected(wanted)),
        }
    }

    /// `statements = { statement | ";" | line end }`, up to the end of the text or, inside a
    /// block, up to the closing `}` (not consumed).
    fn statements(&mut self, in_block: bool) -> Result<Vec<Statement>, Error> {
        let mut statements = Vec::new();
        loop {
            match &self.peek().kind {
                TokenKind::LineEnd | TokenKind::Semicolon => {
                    self.next();
                }
                TokenKind::End if !in_block => return Ok(statements),
                TokenKind::CloseBrace if in_block => return Ok(statements),
                TokenKind::End => return Err(self.unexpected("`}` to close the block")),
                _ => {
                    statements.push(self.statement()?);
                    self.statement_end()?;
                }
            }
        }
    }

    /// A statement ends at a line end, a `;`, a `}` or the end of the text.
    fn statement_end(&mut self) -> Result<(), Error> {
        match self.peek().kind {
            TokenKind::LineEnd | TokenKind::Semicolon => {
                self.next();
                Ok(())
            }
            TokenKind::CloseBrace | TokenKind::End => Ok(()),
            _ => Err(self.unexpected("the end of the statement")),
        }
    }

    /// `statement = declaration | use | when | gate | for | chain`.
    fn statement(&mut self) -> Result<Statement, Error> {
        match &self.peek().kind {
            TokenKind::Name(word) if word == "qubit" || word == "bit" => self.declaration(),
            TokenKind::Name(word) if word == "use" => self.use_statement(),
            TokenKind::Name(word) if word == "when" => self.when_block(),
            TokenKind::Name(word) if word == "gate" => self.gate_definition(),
            TokenKind::Name(word) if word == "for" => self.for_loop(),
            TokenKind::Name(_) => self.chain(),
            _ => Err(self.unexpected(
                "a statement (a declaration, `use`, `when`, `gate`, `for`, or a qubit)",
            )),
        }
    }

    /// `use = "use" name "." name { "," name "." name }`: each item a module and one of its
    /// gates. Whether they exist is the compiler's check.
    fn use_statement(&mut self) -> Result<Statement, Error> {
        let (_, span) = self.name("`use`")?;
        let mut items = Vec::new();
        loop {
            let (module, module_span) =
                self.name("a library module and a gate, as in `use fourier.qft`")?;
            self.expect(
                TokenKind::Dot,
                &format!("`.` and a gate of `{module}`, as in `use {module}.name`"),
            )?;
            let (gate, _) = self.name(&format!("a gate of `{module}`"))?;
            items.push(Imported {
                module,
                gate,
                span: module_span,
            });
            if !self.at(&TokenKind::Comma) {
                return Ok(Statement::Use { items, span });
            }
            self.next();
        }
    }

    /// `gate = "gate" name "(" param { "," param } ")" "{" statements "}"`, with
    /// `param = name [ "[" "]" ]`. Whether the body may hold what it holds, and what kind each
    /// parameter is, are the compiler's checks.
    fn gate_definition(&mut self) -> Result<Statement, Error> {
        self.name("`gate`")?;
        let (name, span) = self.name("the new gate's name")?;
        self.expect(
            TokenKind::OpenParen,
            "`(` and the gate's parameters, the qubit it is called on first",
        )?;
        let mut params = vec![self.param()?];
        while self.at(&TokenKind::Comma) {
            self.next();
            params.push(self.param()?);
        }
        self.expect(TokenKind::CloseParen, "`,` or `)`")?;
        self.expect(TokenKind::OpenBrace, "`{` to open the gate's body")?;
        let body = self.statements(true)?;
        self.expect(TokenKind::CloseBrace, "`}`")?;
        Ok(Statement::Gate {
            name,
            params,
            body,
            span,
        })
    }

    /// `param = name [ "[" "]" ]`.
    fn param(&mut self) -> Result<Param, Error> {
        let (name, span) = self.name("a parameter name")?;
        let register = self.at(&TokenKind::OpenBracket);
        if register {
            self.next();
            self.expect(
                TokenKind::CloseBracket,
                "`]`: a register parameter is written `name[]` and takes any size",
            )?;
        }
        Ok(Param {
            name,
            register,
            span,
        })
    }

    /// `for = "for" name "in" sum ".." sum "{" statements "}"`.
    fn for_loop(&mut self) -> Result<Statement, Error> {
        let (_, span) = self.name("`for`")?;
        let (var, var_span) = self.name("the loop variable's name")?;
        match self.peek().kind.clone() {
            TokenKind::Name(word) if word == "in" => {
                self.next();
            }
            _ => return Err(self.unexpected("`in`, as in `for i in 0..4`")),
        }
        let start = self.sum()?;
        self.expect(
            TokenKind::DotDot,
            "`..` between the first value and the end",
        )?;
        let end = self.sum()?;
        self.expect(TokenKind::OpenBrace, "`{` to open the loop's body")?;
        let body = self.statements(true)?;
        self.expect(TokenKind::CloseBrace, "`}`")?;
        Ok(Statement::For {
            var,
            var_span,
            start,
            end,
            body,
            span,
        })
    }

    /// `declaration = ("qubit" | "bit") declared { "," declared }`, with
    /// `declared = name [ "[" integer "]" ]`.
    fn declaration(&mut self) -> Result<Statement, Error> {
        let (word, span) = self.name("`qubit` or `bit`")?;
        let kind = if word == "qubit" {
            Kind::Qubit
        } else {
            Kind::Bit
        };
        let mut names = Vec::new();
        loop {
            let (name, name_span) = self.name("a name to declare")?;
            let size = if self.at(&TokenKind::OpenBracket) {
                Some(self.size()?)
            } else {
                None
            };
            names.push(Declared {
                name,
                size,
                span: name_span,
            });
            if !self.at(&TokenKind::Comma) {
                break;
            }
            self.next();
        }
        Ok(Statement::Declare { kind, names, span })
    }

    /// `"[" integer "]"`: a register's size in a declaration, a whole number with no suffix.
    fn size(&mut self) -> Result<usize, Error> {
        self.expect(TokenKind::OpenBracket, "`[`")?;
        let token = self.next();
        let index = match token.kind {
            TokenKind::Number {
                value,
                suffix: None,
            } if value.fract() == 0.0 && value >= 0.0 && value <= u32::MAX as f64 => value as usize,
            _ => return Err(token.span.error("expected a whole number inside `[ ]`")),
        };
        self.expect(TokenKind::CloseBracket, "`]`")?;
        Ok(index)
    }

    /// `reference = name [ "[" sum "]" ]`. The index is any expression; that it comes to a whole
    /// number is the compiler's check.
    fn reference(&mut self, wanted: &str) -> Result<Reference, Error> {
        let (name, span) = self.name(wanted)?;
        let index = if self.at(&TokenKind::OpenBracket) {
            self.next();
            let index = self.sum()?;
            self.expect(TokenKind::CloseBracket, "`]`")?;
            Some(Box::new(index))
        } else {
            None
        };
        Ok(Reference { name, index, span })
    }

    /// `when = "when" [ "!" ] reference "{" statements "}"`.
    fn when_block(&mut self) -> Result<Statement, Error> {
        let (_, span) = self.name("`when`")?;
        let negated = self.at(&TokenKind::Bang);
        if negated {
            self.next();
        }
        let bit = self.reference("a bit to read")?;
        self.expect(TokenKind::OpenBrace, "`{` to open the `when` block")?;
        let body = self.statements(true)?;
        self.expect(TokenKind::CloseBrace, "`}`")?;
        Ok(Statement::When {
            negated,
            bit,
            body,
            span,
        })
    }

    /// `chain = reference { "." call } [ "=>" reference ]`, with
    /// `call = name [ "(" [ sum { "," sum } ] ")" ]`.
    fn chain(&mut self) -> Result<Statement, Error> {
        let subject = self.reference("a qubit")?;
        let mut calls = Vec::new();
        while self.at(&TokenKind::Dot) {
            self.next();
            let (name, span) = self.name("a gate or operation after `.`")?;
            let mut args = Vec::new();
            if self.at(&TokenKind::OpenParen) {
                self.next();
                if !self.at(&TokenKind::CloseParen) {
                    loop {
                        args.push(self.sum()?);
                        if !self.at(&TokenKind::Comma) {
                            break;
                        }
                        self.next();
                    }
                }
                self.expect(TokenKind::CloseParen, "`,` or `)`")?;
            }
            calls.push(Call { name, args, span });
        }
        let measure = if self.at(&TokenKind::Arrow) {
            self.next();
            Some(self.reference("a bit to measure into")?)
        } else {
            None
        };
        if calls.is_empty() && measure.is_none() {
            return Err(self.unexpected("`.` and an operation, or `=>` and a bit"));
        }
        Ok(Statement::Chain {
            subject,
            calls,
            measure,
        })
    }

    /// `sum = product { ("+" | "-") product }`.
    fn sum(&mut self) -> Result<Expr, Error> {
        let mut left = self.product()?;
        loop {
            let op = match self.peek().kind {
                TokenKind::Plus => '+',
                TokenKind::Minus => '-',
                _ => return Ok(left),
            };
            let span = self.next().span;
            let right = self.product()?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
                span,
            };
        }
    }

    /// `product = unary { ("*" | "/" | "%") unary }`. The remainder sits with `*` and `/`
    /// because it is the other half of a division (`a = q·b + a % b`), and it joins from the left
    /// like them, so `2 * 7 % 4` is `(2·7) % 4`.
    fn product(&mut self) -> Result<Expr, Error> {
        let mut left = self.unary()?;
        loop {
            let op = match self.peek().kind {
                TokenKind::Star => '*',
                TokenKind::Slash => '/',
                TokenKind::Percent => '%',
                _ => return Ok(left),
            };
            let span = self.next().span;
            let right = self.unary()?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
                span,
            };
        }
    }

    /// `unary = "-" unary | power`.
    fn unary(&mut self) -> Result<Expr, Error> {
        if self.at(&TokenKind::Minus) {
            let span = self.next().span;
            return Ok(Expr::Negate(Box::new(self.unary()?), span));
        }
        self.power()
    }

    /// `power = atom [ "^" unary ]`. The exponent is a `unary`, which may hold another power,
    /// so `2^3^2` is `2^(3^2)`, and a leading minus applies after the power: `-2^2` is `-(2^2)`.
    fn power(&mut self) -> Result<Expr, Error> {
        let base = self.atom()?;
        if !self.at(&TokenKind::Caret) {
            return Ok(base);
        }
        let span = self.next().span;
        let exponent = self.unary()?;
        Ok(Expr::Binary {
            op: '^',
            left: Box::new(base),
            right: Box::new(exponent),
            span,
        })
    }

    /// `atom = number | "len" "(" reference ")" | reference | "(" sum ")"`.
    fn atom(&mut self) -> Result<Expr, Error> {
        match self.peek().kind.clone() {
            TokenKind::Number { value, suffix } => {
                let span = self.next().span;
                Ok(Expr::Number {
                    value,
                    suffix,
                    span,
                })
            }
            TokenKind::Name(word)
                if word == "len"
                    && self.tokens.get(self.at + 1).map(|t| &t.kind)
                        == Some(&TokenKind::OpenParen) =>
            {
                let span = self.next().span;
                self.next();
                let register = self.reference("a register")?;
                self.expect(TokenKind::CloseParen, "`)`")?;
                Ok(Expr::Len(register, span))
            }
            TokenKind::Name(_) => Ok(Expr::Name(self.reference("a name")?)),
            TokenKind::OpenParen => {
                self.next();
                let inner = self.sum()?;
                self.expect(TokenKind::CloseParen, "`)`")?;
                Ok(inner)
            }
            _ => Err(self.unexpected("a number, a name or `(`")),
        }
    }
}

#[cfg(test)]
#[path = "../../tst/lang/parser_tests.rs"]
mod tests;
