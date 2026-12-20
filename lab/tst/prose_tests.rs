//! Tests of `prose`: the marks read inside a line, and the lines gathered into blocks.

use super::*;
use crate::app::{about, opening_comment};
use crate::examples::Example;

fn plain(text: &str) -> Span {
    Span {
        text: text.to_string(),
        ..Span::default()
    }
}

fn code(text: &str) -> Span {
    Span {
        code: true,
        ..plain(text)
    }
}

fn bold(text: &str) -> Span {
    Span {
        bold: true,
        ..plain(text)
    }
}

fn italic(text: &str) -> Span {
    Span {
        italic: true,
        ..plain(text)
    }
}

#[test]
fn backticks_and_stars_become_styles_and_leave_the_text() {
    assert_eq!(
        spans("Ideal: `out` reads 1, **never** 0; *why* is below."),
        [
            plain("Ideal: "),
            code("out"),
            plain(" reads 1, "),
            bold("never"),
            plain(" 0; "),
            italic("why"),
            plain(" is below."),
        ]
    );
    // Styles nest, and nothing is read inside code.
    let bold_code = Span {
        bold: true,
        ..code("a**b")
    };
    assert_eq!(spans("**take `a**b`**"), [bold("take "), bold_code]);
    assert_eq!(spans("(*so*)"), [plain("("), italic("so"), plain(")")]);
    assert_eq!(spans(""), []);
}

#[test]
fn mathematics_names_and_marks_with_no_partner_stay_as_typed() {
    for text in [
        "2*a*b",
        "2 * a * b",
        "a_k + b_k, ripple_add",
        "an open ` alone",
        "an open ** alone and a *",
        "``",
        "```",
        "****",
        "sin²(θ/2) = 3/4 · |w><w|",
    ] {
        assert_eq!(spans(text), [plain(text)], "{text}");
    }
}

#[test]
fn wrapped_lines_join_into_paragraphs_and_lists_and_indented_lines_keep_theirs() {
    let text = "\
The method, column
by column. So:
- going up, `maj` leaves
  the carry;
- coming down.
Back to the text, which ends in
3. Then more.

1. First.
2. Second,
   at length.

    a b | and
      0 |  0

  a small indent is text";
    let item = |marker: &str, text: Vec<Span>| Block::Item {
        marker: marker.to_string(),
        text,
    };
    assert_eq!(
        blocks(text),
        [
            Block::Paragraph(vec![plain("The method, column by column. So:")]),
            item(
                "•",
                vec![
                    plain("going up, "),
                    code("maj"),
                    plain(" leaves the carry;")
                ]
            ),
            item("•", vec![plain("coming down.")]),
            Block::Paragraph(vec![plain("Back to the text, which ends in 3. Then more.")]),
            item("1.", vec![plain("First.")]),
            item("2.", vec![plain("Second, at length.")]),
            Block::Verbatim("a b | and\n  0 |  0".to_string()),
            Block::Paragraph(vec![plain("a small indent is text")]),
        ]
    );
    assert_eq!(blocks("\n \n"), []);
}

#[test]
fn every_example_is_shown_without_marks_and_without_losing_a_word() {
    for example in Example::ALL {
        let name = example.name();
        let summary = about(example.source()).unwrap();
        let details = opening_comment(example.source()).unwrap();
        let mut shown = String::new();
        let mut add = |pieces: &[Span]| {
            for piece in pieces {
                assert!(!piece.text.contains('`'), "{name}: {}", piece.text);
                shown.push_str(&piece.text);
            }
            shown.push(' ');
        };
        for line in summary.lines() {
            add(&spans(line));
        }
        for block in blocks(&details) {
            match block {
                Block::Paragraph(text) => add(&text),
                Block::Item { marker, text } => {
                    let marker = if marker == "•" { "-" } else { &marker };
                    add(&[plain(marker), plain(" ")]);
                    add(&text);
                }
                Block::Verbatim(text) => add(&[plain(&text)]),
            }
        }
        // The examples use backticks only, so the words are theirs with the backticks gone.
        let typed = format!("{summary}\n{details}").replace('`', "");
        let words =
            |text: &str| -> Vec<String> { text.split_whitespace().map(str::to_string).collect() };
        assert_eq!(words(&shown), words(&typed), "{name}");
    }
}
