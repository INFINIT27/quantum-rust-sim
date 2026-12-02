//! Tests for `parser.rs`.

use super::*;
use crate::lang::lexer::tokenize;

fn parsed(source: &str) -> Result<Program, Error> {
    parse(&tokenize(source)?)
}

fn at(line: usize, column: usize) -> Span {
    Span { line, column }
}

/// A reference written `name` or `name[index]` with no spaces, starting at `span`.
fn reference(name: &str, index: Option<usize>, span: Span) -> Reference {
    Reference {
        name: name.to_string(),
        index: index.map(|i| {
            Box::new(Expr::Number {
                value: i as f64,
                suffix: None,
                span: at(span.line, span.column + name.chars().count() + 1),
            })
        }),
        span,
    }
}

/// An expression with every operation in brackets, to show how it was grouped.
fn show(e: &Expr) -> String {
    match e {
        Expr::Number { value, .. } => format!("{value}"),
        Expr::Name(r) => match &r.index {
            Some(index) => format!("{}[{}]", r.name, show(index)),
            None => r.name.clone(),
        },
        Expr::Len(r, _) => format!("len({})", r.name),
        Expr::Negate(inner, _) => format!("(-{})", show(inner)),
        Expr::Binary {
            op, left, right, ..
        } => format!("({} {op} {})", show(left), show(right)),
    }
}

#[test]
fn a_chain_is_its_subject_its_calls_and_its_measurement() {
    let program = parsed("a.cnot(b[2]).h => m").unwrap();
    assert_eq!(
        program.statements,
        vec![Statement::Chain {
            subject: reference("a", None, at(1, 1)),
            calls: vec![
                Call {
                    name: "cnot".to_string(),
                    args: vec![Expr::Name(reference("b", Some(2), at(1, 8)))],
                    span: at(1, 3),
                },
                Call {
                    name: "h".to_string(),
                    args: vec![],
                    span: at(1, 14),
                },
            ],
            measure: Some(reference("m", None, at(1, 19))),
        }]
    );
}

#[test]
fn declarations_and_blocks_nest_as_written() {
    let program =
        parsed("qubit a, q[3]\nbit m\nwhen !m {\n  when m { a.x }\n  a.reset\n}").unwrap();
    assert_eq!(program.statements.len(), 3);
    assert_eq!(
        program.statements[0],
        Statement::Declare {
            kind: Kind::Qubit,
            names: vec![
                Declared {
                    name: "a".to_string(),
                    size: None,
                    span: at(1, 7)
                },
                Declared {
                    name: "q".to_string(),
                    size: Some(3),
                    span: at(1, 10)
                },
            ],
            span: at(1, 1),
        }
    );
    let Statement::When {
        negated,
        bit,
        body,
        span,
    } = &program.statements[2]
    else {
        panic!("expected a `when`");
    };
    assert!(*negated);
    assert_eq!(bit, &reference("m", None, at(3, 7)));
    assert_eq!(*span, at(3, 1));
    assert_eq!(body.len(), 2);
    assert!(matches!(&body[0], Statement::When { negated: false, body, .. } if body.len() == 1));
}

#[test]
fn multiplication_binds_tighter_than_addition_and_both_join_from_the_left() {
    // `1 + 2*3 - 8/2/2`: products first, so (1 + (2·3)) − ((8/2)/2).
    let program = parsed("a.rx(1 + 2*3 - 8/2/2)").unwrap();
    let Statement::Chain { calls, .. } = &program.statements[0] else {
        panic!("expected a chain");
    };
    assert_eq!(show(&calls[0].args[0]), "((1 + (2 * 3)) - ((8 / 2) / 2))");
    let negated = parsed("a.rx(-pi/-2)").unwrap();
    let Statement::Chain { calls, .. } = &negated.statements[0] else {
        panic!("expected a chain");
    };
    assert_eq!(show(&calls[0].args[0]), "((-pi) / (-2))");
}

#[test]
fn statements_end_at_line_ends_semicolons_and_braces() {
    let program = parsed("qubit a; bit m\n\n a.h; a => m\nwhen m { a.x; a.z }").unwrap();
    assert_eq!(program.statements.len(), 5);
}

#[test]
fn a_misplaced_token_is_reported_where_it_is() {
    let error = |source: &str| match parsed(source) {
        Err(Error::Program {
            line,
            column,
            message,
        }) => (line, column, message),
        other => panic!("expected a program error, got {other:?}"),
    };
    assert_eq!(
        error("a.h b"),
        (
            1,
            5,
            "expected the end of the statement, found `b`".to_string()
        )
    );
    assert_eq!(
        error("qubit a\na"),
        (
            2,
            2,
            "expected `.` and an operation, or `=>` and a bit, found the end of the program"
                .to_string()
        )
    );
    assert_eq!(error("when m { a.x").0, 1);
    assert!(error("when m { a.x").2.contains("`}`"));
    assert_eq!(error("a.rx(1 +)").1, 9);
    assert_eq!(error("qubit q[1.5]").1, 9);
    assert_eq!(error("a.cnot(b").1, 9);
}

#[test]
fn a_gate_definition_is_its_name_its_parameters_and_its_body() {
    let program = parsed("gate turn(q, theta) {\n  q.rx(theta)\n}\na.turn(pi)").unwrap();
    assert_eq!(program.statements.len(), 2);
    let Statement::Gate {
        name,
        params,
        body,
        span,
    } = &program.statements[0]
    else {
        panic!("expected a gate definition");
    };
    assert_eq!(name, "turn");
    assert_eq!(
        params,
        &[
            Param {
                name: "q".to_string(),
                register: false,
                span: at(1, 11)
            },
            Param {
                name: "theta".to_string(),
                register: false,
                span: at(1, 14)
            }
        ]
    );
    assert_eq!(*span, at(1, 6));
    assert_eq!(body.len(), 1);
    assert!(matches!(&body[0], Statement::Chain { subject, .. } if subject.name == "q"));
}

#[test]
fn a_gate_needs_parameters_and_a_body() {
    let message = |source: &str| match parsed(source) {
        Err(Error::Program { message, .. }) => message,
        other => panic!("expected a program error, got {other:?}"),
    };
    assert!(message("gate g() { }").contains("a parameter name"));
    assert!(message("gate g { }").contains("`(`"));
    assert!(message("gate g(a) a.h").contains("`{`"));
    assert!(message("gate g(a) { a.h").contains("`}` to close the block"));
}

#[test]
fn a_power_binds_tightest_and_joins_from_the_right() {
    let arg = |source: &str| {
        let program = parsed(&format!("a.rx({source})")).unwrap();
        let Statement::Chain { calls, .. } = &program.statements[0] else {
            panic!("expected a chain");
        };
        show(&calls[0].args[0])
    };
    // 2^3^2 = 2^(3^2): a tower is read from the top down.
    assert_eq!(arg("2^3^2"), "(2 ^ (3 ^ 2))");
    // A power before × and ÷, and a leading minus after it: -2^2 = -(2^2).
    assert_eq!(arg("pi/2^k"), "(pi / (2 ^ k))");
    assert_eq!(arg("-2^2"), "(-(2 ^ 2))");
    assert_eq!(arg("2^-1"), "(2 ^ (-1))");
    assert_eq!(arg("3*2^(k-1)"), "(3 * (2 ^ (k - 1)))");
}

#[test]
fn a_remainder_binds_like_multiplication_and_joins_from_the_left() {
    let arg = |source: &str| {
        let program = parsed(&format!("a.rx({source})")).unwrap();
        let Statement::Chain { calls, .. } = &program.statements[0] else {
            panic!("expected a chain");
        };
        show(&calls[0].args[0])
    };
    assert_eq!(arg("2 * 7 % 4"), "((2 * 7) % 4)");
    assert_eq!(arg("N - A*2^k % N"), "(N - ((A * (2 ^ k)) % N))");
    assert_eq!(arg("1 + 9 % 4 % 3"), "(1 + ((9 % 4) % 3))");
}

#[test]
fn indexes_are_expressions_and_len_reads_a_register() {
    let program = parsed("q[i + 1].cnot(q[len(q) - 1])").unwrap();
    let Statement::Chain { subject, calls, .. } = &program.statements[0] else {
        panic!("expected a chain");
    };
    assert_eq!(show(subject.index.as_ref().unwrap()), "(i + 1)");
    assert_eq!(show(&calls[0].args[0]), "q[(len(q) - 1)]");
    // `len` without brackets is an ordinary name; the compiler rejects it.
    assert!(parsed("a.rx(len)").is_ok());
}

#[test]
fn a_loop_is_its_variable_its_range_and_its_body() {
    let program = parsed("for i in 0..n - 1 {\n  q[i].h\n}").unwrap();
    let Statement::For {
        var,
        var_span,
        start,
        end,
        body,
        span,
    } = &program.statements[0]
    else {
        panic!("expected a loop");
    };
    assert_eq!((var.as_str(), *var_span, *span), ("i", at(1, 5), at(1, 1)));
    assert_eq!(
        (show(start), show(end)),
        ("0".to_string(), "(n - 1)".to_string())
    );
    assert_eq!(body.len(), 1);
    let message = |source: &str| match parsed(source) {
        Err(Error::Program { message, .. }) => message,
        other => panic!("expected a program error, got {other:?}"),
    };
    assert!(message("for i 0..4 { }").contains("`in`"));
    assert!(message("for i in 0 4 { }").contains("`..`"));
    assert!(message("for i in 0..4 q.h").contains("`{`"));
}

#[test]
fn a_register_parameter_is_written_with_empty_brackets() {
    let program = parsed("gate qft(q[], theta) { q[0].h }").unwrap();
    let Statement::Gate { params, .. } = &program.statements[0] else {
        panic!("expected a gate definition");
    };
    assert_eq!(
        params
            .iter()
            .map(|p| (p.name.as_str(), p.register))
            .collect::<Vec<_>>(),
        [("q", true), ("theta", false)]
    );
    match parsed("gate g(q[3]) { q[0].h }") {
        Err(Error::Program { message, .. }) => assert!(message.contains("any size")),
        other => panic!("expected a program error, got {other:?}"),
    }
}
