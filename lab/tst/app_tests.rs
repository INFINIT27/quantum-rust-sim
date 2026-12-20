//! Tests for `app.rs`'s pure helpers. The painting itself needs a window (see the README).

use super::*;
use crate::diagram::Diagram;

#[test]
fn each_column_is_as_wide_as_its_widest_glyph_but_never_narrower_than_the_minimum() {
    let (centres, width) = column_centres(&[10.0, 100.0, 0.0], 50.0, 40.0, 10.0);
    // Columns of 40 (raised from 10), 100 and 40, each with a gap of 10 split around it.
    assert_eq!(centres, vec![75.0, 155.0, 235.0]);
    assert_eq!(width, 50.0 + 50.0 + 110.0 + 50.0);
    let (none, empty_width) = column_centres(&[], 50.0, 40.0, 10.0);
    assert!(none.is_empty());
    assert_eq!(empty_width, 50.0);
}

#[test]
fn a_probability_shows_its_standard_error_only_when_it_has_one() {
    let exact = OutcomeRow {
        bits: "01".to_string(),
        numbers: String::new(),
        probability: 0.47830,
        standard_error: 0.0,
    };
    assert_eq!(probability_text(&exact), "0.4783");
    let sampled = OutcomeRow {
        standard_error: 0.00353,
        ..exact
    };
    assert_eq!(probability_text(&sampled), "0.4783 ± 0.0035");
}

#[test]
fn boundaries_fall_between_the_columns_and_a_click_finds_its_column() {
    let edges = column_edges(&[10.0, 100.0, 0.0], 50.0, 40.0, 10.0);
    assert_eq!(edges, vec![50.0, 100.0, 210.0, 260.0]);
    let (centres, width) = column_centres(&[10.0, 100.0, 0.0], 50.0, 40.0, 10.0);
    assert_eq!(*edges.last().unwrap(), width);
    for (c, &centre) in centres.iter().enumerate() {
        assert!(edges[c] < centre && centre < edges[c + 1]);
        assert_eq!(column_at(centre, &edges), Some(c));
    }
    assert_eq!(column_at(20.0, &edges), None, "on the labels");
    assert_eq!(column_at(300.0, &edges), None, "past the last column");
    assert_eq!(
        column_at(100.0, &edges),
        Some(1),
        "a boundary belongs to the column after it"
    );
}

#[test]
fn a_column_is_described_instruction_by_instruction() {
    let compiled = quantum_sim::lang::compile(
        "qubit a, b, c\nbit m\na.h; c.x\na.cnot(b)\nb => m\nwhen !m { c.z }\na.sync(b)",
    )
    .unwrap();
    let d = Diagram::of(&compiled);
    assert_eq!(step_description(&d, 0), "H on a, X on c");
    assert_eq!(step_description(&d, 1), "CNOT a → b");
    assert_eq!(step_description(&d, 2), "measure b → m");
    assert_eq!(step_description(&d, 3), "when !m: Z on c, sync a, b");
}

#[test]
fn a_custom_gate_is_described_by_its_name_and_qubits() {
    let compiled =
        quantum_sim::lang::compile("gate flip_both(a, b) { a.x; b.x }\nqubit p, q\nq.flip_both(p)")
            .unwrap();
    let d = Diagram::of(&compiled);
    assert_eq!(step_description(&d, 0), "flip_both on q, p");
}

#[test]
fn hiding_comments_leaves_the_code_and_its_paragraphs() {
    let source = "# A title\n#\n# more words\n\nqubit a   # one qubit\nbit m\n\n\n# step one\n\
                  a.h\n\n# then\n  # indented comment\na => m   \n\n# the end\n";
    assert_eq!(without_comments(source), "qubit a\nbit m\n\na.h\n\na => m");
    assert_eq!(without_comments("a.h"), "a.h");
    // A comment line between two lines of code leaves no blank line behind.
    assert_eq!(without_comments("a.h\n# then\na.x"), "a.h\na.x");
    assert_eq!(without_comments("# only words\n"), "");
    // The code alone compiles to the same circuit.
    let shor = crate::examples::Example::Shor15.source();
    let stripped = without_comments(shor);
    assert!(!stripped.contains('#'));
    assert_eq!(
        quantum_sim::lang::compile(&stripped).unwrap().circuit,
        quantum_sim::lang::compile(shor).unwrap().circuit
    );
}

#[test]
fn the_experiment_is_the_program_s_opening_comment() {
    // The run of `#` lines at the top, without the `#` and one space, keeping an indented line's
    // indent; blank lines before it skipped; the code and later comments left out.
    let source = "\n# Adding: b <- a + b.\n#\n#     4 + 3 = 7\nqubit a\n# later\na.h";
    assert_eq!(
        opening_comment(source).as_deref(),
        Some("Adding: b <- a + b.\n\n    4 + 3 = 7")
    );
    assert_eq!(opening_comment("qubit a\n# not at the top"), None);
    assert_eq!(opening_comment("#\n#\nqubit a"), None);
    // `##` lines are the description, shown on their own: left out here, and they and the blank
    // lines after them may come before the opening comment.
    let source =
        "## Adding two numbers.\n\n# The method.\n## (aside)\n#   column by column\nqubit a";
    assert_eq!(
        opening_comment(source).as_deref(),
        Some("The method.\n  column by column")
    );
    assert_eq!(opening_comment("## Only a description.\nqubit a"), None);
}

#[test]
fn the_description_is_every_line_marked_with_two_or_more_hashes() {
    // Without the `#`s and one space; lines next to each other one paragraph, a line between
    // two runs starting another; `#` lines and code left out wherever they are.
    let source = "\
## Multiplying: p <- a·b.
##   a = 3, b = 2 or 3.
# How it works, at length.
qubit a
### Expect 6 or 9.
a.h  ## not a whole-line comment: code comes first
##
";
    assert_eq!(
        about(source).as_deref(),
        Some("Multiplying: p <- a·b.\n  a = 3, b = 2 or 3.\n\nExpect 6 or 9.")
    );
    assert_eq!(about("# one hash only\nqubit a"), None);
    assert_eq!(about("##\n##   \nqubit a"), None);
    // The language reads them as comments: a description changes nothing compiled.
    let plain = "qubit a\nbit m\na.h\na => m\n";
    let described = format!("## A coin.\n##\n## Expect 0 or 1.\n{plain}");
    assert_eq!(
        quantum_sim::lang::compile(&described).unwrap().circuit,
        quantum_sim::lang::compile(plain).unwrap().circuit
    );
    // Every example says what it is about, and how it works under that.
    for example in Example::ALL {
        let name = example.name();
        assert!(about(example.source()).is_some(), "{name}: no ## lines");
        assert!(opening_comment(example.source()).is_some(), "{name}");
    }
}
