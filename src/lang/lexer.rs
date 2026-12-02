//! The lexer: from characters to tokens.
//!
//! # Why a separate step
//!
//! Reading a program happens in two stages, the way a person reads a sentence: first the words,
//! then the grammar. The lexer does the words. It walks the text once, character by character, and
//! groups characters into **tokens**: a name (`cnot`), a number with its unit (`200ns`), a symbol
//! (`.`, `=>`, `{`). Spaces and comments are dropped here, so the parser never sees them, and
//! every token remembers where it started, so any later error can point at the line and column.
//!
//! The grammar is then a question about tokens only ("a name, then a dot, then a name"), which is
//! much simpler than the same question asked about characters.
//!
//! # The tokens
//!
//! - **Names:** a letter or `_`, then letters, digits and `_`. Keywords (`qubit`, `bit`, `when`,
//!   `gate`, `for`, `in`) are names here; the parser decides what they mean.
//! - **Numbers:** digits, an optional fraction (`2.5`) and an optional exponent (`1e-6`), then an
//!   optional **suffix** written right after it with no space: a unit (`200ns`, `90deg`) or `pi`
//!   (`2pi`). Writing the unit on the number keeps a time from being mistaken for an angle.
//! - **Symbols:** `. .. , ; ( ) { } [ ] => ! + - * / % ^`. A number stops before a `.` with no digit
//!   after it, so `0..4` is a number, `..`, and a number.
//! - **Line ends** are tokens too, because a line end ends a statement.
//! - `#` starts a comment, to the end of the line.
//!
//! Columns count characters, not bytes, so `µs` is one column wide per character, as an editor
//! shows it.

use crate::error::Error;

/// Where a token starts: line and column, both counting from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Span {
    /// The line.
    pub line: usize,
    /// The column, in characters.
    pub column: usize,
}

impl Span {
    /// An error at this place.
    pub fn error(self, message: impl Into<String>) -> Error {
        Error::Program {
            line: self.line,
            column: self.column,
            message: message.into(),
        }
    }
}

/// What a token is.
#[derive(Clone, Debug, PartialEq)]
pub enum TokenKind {
    /// A name or keyword.
    Name(String),
    /// A number, and the suffix written right after it (`ns`, `deg`, `pi`), if any.
    Number {
        /// The value as written, before the suffix.
        value: f64,
        /// The suffix.
        suffix: Option<String>,
    },
    /// `.`
    Dot,
    /// `..`
    DotDot,
    /// `,`
    Comma,
    /// `;`
    Semicolon,
    /// `(`
    OpenParen,
    /// `)`
    CloseParen,
    /// `{`
    OpenBrace,
    /// `}`
    CloseBrace,
    /// `[`
    OpenBracket,
    /// `]`
    CloseBracket,
    /// `=>`
    Arrow,
    /// `!`
    Bang,
    /// `+`
    Plus,
    /// `-`
    Minus,
    /// `*`
    Star,
    /// `/`
    Slash,
    /// `%`
    Percent,
    /// `^`
    Caret,
    /// The end of a line.
    LineEnd,
    /// The end of the text; always the last token.
    End,
}

impl TokenKind {
    /// How the token is described in an error message.
    pub fn describe(&self) -> String {
        match self {
            TokenKind::Name(name) => format!("`{name}`"),
            TokenKind::Number { .. } => "a number".to_string(),
            TokenKind::Dot => "`.`".to_string(),
            TokenKind::DotDot => "`..`".to_string(),
            TokenKind::Comma => "`,`".to_string(),
            TokenKind::Semicolon => "`;`".to_string(),
            TokenKind::OpenParen => "`(`".to_string(),
            TokenKind::CloseParen => "`)`".to_string(),
            TokenKind::OpenBrace => "`{`".to_string(),
            TokenKind::CloseBrace => "`}`".to_string(),
            TokenKind::OpenBracket => "`[`".to_string(),
            TokenKind::CloseBracket => "`]`".to_string(),
            TokenKind::Arrow => "`=>`".to_string(),
            TokenKind::Bang => "`!`".to_string(),
            TokenKind::Plus => "`+`".to_string(),
            TokenKind::Minus => "`-`".to_string(),
            TokenKind::Star => "`*`".to_string(),
            TokenKind::Slash => "`/`".to_string(),
            TokenKind::Percent => "`%`".to_string(),
            TokenKind::Caret => "`^`".to_string(),
            TokenKind::LineEnd => "the end of the line".to_string(),
            TokenKind::End => "the end of the program".to_string(),
        }
    }
}

/// A token and where it starts.
#[derive(Clone, Debug, PartialEq)]
pub struct Token {
    /// What it is.
    pub kind: TokenKind,
    /// Where it starts.
    pub span: Span,
}

/// Split `source` into tokens, ending with [`TokenKind::End`]. Errors at the first character that
/// cannot start a token.
pub fn tokenize(source: &str) -> Result<Vec<Token>, Error> {
    let chars: Vec<char> = source.chars().collect();
    let mut tokens = Vec::new();
    let (mut i, mut line, mut column) = (0, 1, 1);
    while i < chars.len() {
        let c = chars[i];
        let span = Span { line, column };
        let start = i;
        let kind = match c {
            '\n' => {
                i += 1;
                tokens.push(Token {
                    kind: TokenKind::LineEnd,
                    span,
                });
                line += 1;
                column = 1;
                continue;
            }
            ' ' | '\t' | '\r' => {
                i += 1;
                column += 1;
                continue;
            }
            '#' => {
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                    column += 1;
                }
                continue;
            }
            '=' if chars.get(i + 1) == Some(&'>') => {
                i += 2;
                TokenKind::Arrow
            }
            '.' if chars.get(i + 1) == Some(&'.') => {
                i += 2;
                TokenKind::DotDot
            }
            c if c.is_ascii_digit() => {
                i = number_end(&chars, i);
                let text: String = chars[start..i].iter().collect();
                let value = text
                    .parse::<f64>()
                    .map_err(|_| span.error(format!("`{text}` is not a number")))?;
                let suffix_start = i;
                while i < chars.len() && is_suffix_char(chars[i]) {
                    i += 1;
                }
                let suffix = (i > suffix_start).then(|| chars[suffix_start..i].iter().collect());
                TokenKind::Number { value, suffix }
            }
            c if c.is_alphabetic() || c == '_' => {
                while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                    i += 1;
                }
                TokenKind::Name(chars[start..i].iter().collect())
            }
            _ => {
                i += 1;
                match c {
                    '.' => TokenKind::Dot,
                    ',' => TokenKind::Comma,
                    ';' => TokenKind::Semicolon,
                    '(' => TokenKind::OpenParen,
                    ')' => TokenKind::CloseParen,
                    '{' => TokenKind::OpenBrace,
                    '}' => TokenKind::CloseBrace,
                    '[' => TokenKind::OpenBracket,
                    ']' => TokenKind::CloseBracket,
                    '!' => TokenKind::Bang,
                    '+' => TokenKind::Plus,
                    '-' => TokenKind::Minus,
                    '*' => TokenKind::Star,
                    '/' => TokenKind::Slash,
                    '%' => TokenKind::Percent,
                    '^' => TokenKind::Caret,
                    _ => return Err(span.error(format!("`{c}` cannot start anything here"))),
                }
            }
        };
        column += i - start;
        tokens.push(Token { kind, span });
    }
    tokens.push(Token {
        kind: TokenKind::End,
        span: Span { line, column },
    });
    Ok(tokens)
}

/// Where the number starting at `i` ends: digits, then `.` and digits, then an exponent. The
/// fraction needs a digit after the `.` and the exponent a digit after the `e` (and its sign), so
/// `q[0].h` and `3e` stop before the `.` and the `e`.
fn number_end(chars: &[char], mut i: usize) -> usize {
    let digit_at = |k: usize| chars.get(k).is_some_and(|c| c.is_ascii_digit());
    while digit_at(i) {
        i += 1;
    }
    if chars.get(i) == Some(&'.') && digit_at(i + 1) {
        i += 1;
        while digit_at(i) {
            i += 1;
        }
    }
    if matches!(chars.get(i), Some('e' | 'E')) {
        let sign = usize::from(matches!(chars.get(i + 1), Some('+' | '-')));
        if digit_at(i + 1 + sign) {
            i += 1 + sign;
            while digit_at(i) {
                i += 1;
            }
        }
    }
    i
}

/// A character of a number's suffix: a letter, including `µ`.
fn is_suffix_char(c: char) -> bool {
    c.is_alphabetic()
}

#[cfg(test)]
#[path = "../../tst/lang/lexer_tests.rs"]
mod tests;
