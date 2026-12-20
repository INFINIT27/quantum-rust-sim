//! Comments and messages as formatted text: what is code, bold or italic, and where the
//! paragraphs, lists and set-apart lines are.
//!
//! A program's comments are written to be read twice: in the editor, as typed, and in the
//! Experiment panel, as text. The marks that help in the first (`` `out` `` for a name in the
//! program) are noise in the second, unless something turns them into what they stand for. That
//! is this module's job. It only works out the structure; [`crate::app`] paints it.
//!
//! # Inside a line ([`spans`])
//!
//! | Written | Shown as |
//! | --- | --- |
//! | `` `out` `` | code, exactly as typed, with no other mark read inside it |
//! | `**never**` | bold |
//! | `*why*` | italic |
//!
//! These comments are full of mathematics, so a mark counts only where it cannot be mathematics:
//!
//! - A `*` opens only at the start of a word and closes only at the end of one, so `2*a*b` and
//!   `2 * a * b` are products.
//! - `_` is never a mark: `a_k` and `ripple_add` are names.
//! - A mark with no partner stays as the character it is. Nothing typed is ever lost.
//!
//! # Between lines ([`blocks`])
//!
//! A comment is broken into lines to fit the editor. The panel has another width, so lines that
//! follow each other are joined into one paragraph and broken again where the panel needs it. Three
//! things keep their own lines:
//!
//! - a blank line ends a paragraph;
//! - a line starting with `- ` starts a list item, and so does one starting with a number and a
//!   dot, such as `1. `, after a blank line or another item (elsewhere it is a sentence that ended
//!   in a number). The lines indented under an item belong to it;
//! - lines indented by four spaces or more are set apart exactly as typed: a formula, or a table
//!   whose columns must stay aligned.

/// The indent from which a line is set apart as typed.
///
/// Not tunable: it is part of how comments are written, as `#` is.
// ALGORITHM CONSTANT: the indent that marks a set-apart line.
const VERBATIM_INDENT: usize = 4;

/// A piece of a line, all in one style.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Span {
    /// The text, without its marks.
    pub text: String,
    /// Written between backticks: a name or a piece of program.
    pub code: bool,
    /// Written between `**`.
    pub bold: bool,
    /// Written between `*`.
    pub italic: bool,
}

/// A piece of a comment that stands on lines of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    /// Running text, its lines joined.
    Paragraph(Vec<Span>),
    /// One item of a list.
    Item {
        /// What stands before it: `•`, or its number as written (`2.`).
        marker: String,
        /// Its text, its lines joined.
        text: Vec<Span>,
    },
    /// Lines shown exactly as typed, without the indent they share.
    Verbatim(String),
}

/// `text` cut into its pieces of one style each (see the module documentation).
pub fn spans(text: &str) -> Vec<Span> {
    let mut found = Vec::new();
    read_spans(text, false, false, &mut found);
    found
}

/// Adds the pieces of `text`, which stands inside bold or italic text as told, to `found`.
fn read_spans(text: &str, bold: bool, italic: bool, found: &mut Vec<Span>) {
    let styled = |text: &str, code| Span {
        text: text.to_string(),
        code,
        bold,
        italic,
    };
    // `text[plain..at]` is the text read since the last piece, in the surrounding style.
    let (mut plain, mut at) = (0, 0);
    while let Some(next) = text[at..].chars().next() {
        let rest = &text[at..];
        let mark = ["`", "**", "*"].into_iter().find(|m| rest.starts_with(m));
        let Some(mark) = mark else {
            at += next.len_utf8();
            continue;
        };
        let start = at + mark.len();
        let Some(end) = closing(text, at, mark) else {
            at = start;
            continue;
        };
        if plain < at {
            found.push(styled(&text[plain..at], false));
        }
        let inside = &text[start..end];
        match mark {
            "`" => found.push(styled(inside, true)),
            "**" => read_spans(inside, true, italic, found),
            _ => read_spans(inside, bold, true, found),
        }
        at = end + mark.len();
        plain = at;
    }
    if plain < text.len() {
        found.push(styled(&text[plain..], false));
    }
}

/// Where the partner of the `mark` at `open` is, if that mark opens anything.
fn closing(text: &str, open: usize, mark: &str) -> Option<usize> {
    let start = open + mark.len();
    if mark == "`" {
        let length = text[start..].find('`')?;
        return (length > 0).then_some(start + length);
    }
    let in_word = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    let blank = |c: Option<char>| c.is_none_or(|c| c.is_whitespace() || c == '*');
    if in_word(text[..open].chars().next_back()) || blank(text[start..].chars().next()) {
        return None;
    }
    let mut in_code = false;
    let mut at = start;
    while let Some(next) = text[at..].chars().next() {
        if next == '`' {
            in_code = !in_code;
        } else if next == '*' && !in_code {
            // The whole run of `*`s: `**` never closes a `*`, nor the other way round.
            let run = text[at..].len() - text[at..].trim_start_matches('*').len();
            let before = text[..at].chars().next_back();
            if run == mark.len() && !blank(before) && !in_word(text[at + run..].chars().next()) {
                return Some(at);
            }
            at += run;
            continue;
        }
        at += next.len_utf8();
    }
    None
}

/// The marker of the list item `line` starts, and the text after it. A number counts only when
/// `numbered` allows it.
fn item(line: &str, numbered: bool) -> Option<(String, &str)> {
    let line = line.trim_start();
    if let Some(text) = line.strip_prefix("- ") {
        return Some(("•".to_string(), text));
    }
    let (number, text) = line.split_once(". ")?;
    let is_number = !number.is_empty() && number.chars().all(|c| c.is_ascii_digit());
    (numbered && is_number).then(|| (format!("{number}."), text))
}

/// The block being read, its lines not yet joined.
enum Open<'a> {
    Paragraph(Vec<&'a str>),
    Item(String, Vec<&'a str>),
    Verbatim(Vec<&'a str>),
}

impl Open<'_> {
    fn close(self) -> Block {
        match self {
            Open::Paragraph(lines) => Block::Paragraph(spans(&lines.join(" "))),
            Open::Item(marker, lines) => Block::Item {
                marker,
                text: spans(&lines.join(" ")),
            },
            Open::Verbatim(lines) => {
                let shared = lines.iter().map(|line| indent(line)).min().unwrap_or(0);
                let lines: Vec<&str> = lines.iter().map(|line| &line[shared..]).collect();
                Block::Verbatim(lines.join("\n"))
            }
        }
    }
}

/// The number of spaces `line` starts with.
fn indent(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

/// `text`, a comment without its `#`s, cut into paragraphs, list items and set-apart lines (see
/// the module documentation).
pub fn blocks(text: &str) -> Vec<Block> {
    let mut found = Vec::new();
    let mut open: Option<Open> = None;
    for line in text.lines() {
        let words = line.trim();
        if words.is_empty() {
            found.extend(open.take().map(Open::close));
            continue;
        }
        // Lines indented under an item are its own, however far.
        if let Some(Open::Item(_, lines)) = &mut open {
            if indent(line) > 0 && item(line, true).is_none() {
                lines.push(words);
                continue;
            }
        }
        if indent(line) >= VERBATIM_INDENT {
            if let Some(Open::Verbatim(lines)) = &mut open {
                lines.push(line.trim_end());
            } else {
                found.extend(open.take().map(Open::close));
                open = Some(Open::Verbatim(vec![line.trim_end()]));
            }
            continue;
        }
        let numbered = matches!(open, None | Some(Open::Item(..)));
        if let Some((marker, text)) = item(line, numbered) {
            found.extend(open.take().map(Open::close));
            open = Some(Open::Item(marker, vec![text.trim()]));
        } else if let Some(Open::Paragraph(lines)) = &mut open {
            lines.push(words);
        } else {
            found.extend(open.take().map(Open::close));
            open = Some(Open::Paragraph(vec![words]));
        }
    }
    found.extend(open.map(Open::close));
    found
}

#[cfg(test)]
#[path = "../tst/prose_tests.rs"]
mod tests;
