//! Tests for `lexer.rs`.

use super::*;

fn kinds(source: &str) -> Vec<TokenKind> {
    tokenize(source)
        .unwrap()
        .into_iter()
        .map(|t| t.kind)
        .collect()
}

fn name(s: &str) -> TokenKind {
    TokenKind::Name(s.to_string())
}

fn number(value: f64, suffix: Option<&str>) -> TokenKind {
    TokenKind::Number {
        value,
        suffix: suffix.map(str::to_string),
    }
}

#[test]
fn tokens_carry_their_line_and_column() {
    let tokens = tokenize("a.h # comment\n  b => m0\n").unwrap();
    let found: Vec<(TokenKind, usize, usize)> = tokens
        .into_iter()
        .map(|t| (t.kind, t.span.line, t.span.column))
        .collect();
    assert_eq!(
        found,
        vec![
            (name("a"), 1, 1),
            (TokenKind::Dot, 1, 2),
            (name("h"), 1, 3),
            (TokenKind::LineEnd, 1, 14),
            (name("b"), 2, 3),
            (TokenKind::Arrow, 2, 5),
            (name("m0"), 2, 8),
            (TokenKind::LineEnd, 2, 10),
            (TokenKind::End, 3, 1),
        ]
    );
}

#[test]
fn numbers_take_the_suffix_written_against_them() {
    assert_eq!(
        kinds("200ns 2pi 1.5e-3 90deg 1µs 7"),
        vec![
            number(200.0, Some("ns")),
            number(2.0, Some("pi")),
            number(1.5e-3, None),
            number(90.0, Some("deg")),
            number(1.0, Some("µs")),
            number(7.0, None),
            TokenKind::End,
        ]
    );
    // A dot after an index is a call, not a fraction; an `e` with no digits is a suffix.
    assert_eq!(
        kinds("q[0].h 3e"),
        vec![
            name("q"),
            TokenKind::OpenBracket,
            number(0.0, None),
            TokenKind::CloseBracket,
            TokenKind::Dot,
            name("h"),
            number(3.0, Some("e")),
            TokenKind::End,
        ]
    );
}

#[test]
fn every_symbol_is_a_token() {
    assert_eq!(
        kinds("{ } ( ) [ ] , ; ! + - * / =>"),
        vec![
            TokenKind::OpenBrace,
            TokenKind::CloseBrace,
            TokenKind::OpenParen,
            TokenKind::CloseParen,
            TokenKind::OpenBracket,
            TokenKind::CloseBracket,
            TokenKind::Comma,
            TokenKind::Semicolon,
            TokenKind::Bang,
            TokenKind::Plus,
            TokenKind::Minus,
            TokenKind::Star,
            TokenKind::Slash,
            TokenKind::Arrow,
            TokenKind::End,
        ]
    );
}

#[test]
fn a_stray_character_is_reported_where_it_is() {
    assert_eq!(
        tokenize("a.h\n  b = c").unwrap_err(),
        Error::Program {
            line: 2,
            column: 5,
            message: "`=` cannot start anything here".to_string()
        }
    );
    // Columns count characters, so the µ before it is one column.
    assert!(matches!(
        tokenize("1µs $"),
        Err(Error::Program { column: 5, .. })
    ));
}

#[test]
fn a_range_and_a_power_are_their_own_symbols() {
    assert_eq!(
        kinds("0..4 2^k"),
        vec![
            number(0.0, None),
            TokenKind::DotDot,
            number(4.0, None),
            number(2.0, None),
            TokenKind::Caret,
            name("k"),
            TokenKind::End
        ]
    );
    // A fraction still needs a digit after its point.
    assert_eq!(kinds("1.5..2")[..2], [number(1.5, None), TokenKind::DotDot]);
}

#[test]
fn a_remainder_is_its_own_symbol() {
    assert_eq!(
        kinds("A%N"),
        vec![name("A"), TokenKind::Percent, name("N"), TokenKind::End]
    );
}
