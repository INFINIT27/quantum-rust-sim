//! Tests of `calculator`: reading a sum, the registers' lengths, and every operation giving the
//! answer worked out classically, read back from the measured bits.

use quantum_sim::lang::compile;
use quantum_sim::{Engine, Program, Trajectories};

use super::*;
use crate::app::about;
use crate::device::DevicePreset;
use crate::lab::{run_program, EngineChoice};

/// The answers one ideal run of `calculation`'s program gives, with how often each came up. The
/// inputs are basis states, so one shot is enough: every shot would read the same bits.
fn ideal_answers(calculation: &Calculation) -> Vec<(Answer, f64)> {
    let compiled = compile(&calculation.program()).unwrap();
    let engine = Trajectories { shots: 1, seed: 7 };
    let outcomes = engine.outcomes(&Program::ideal(&compiled.circuit)).unwrap();
    calculation.answers(&outcomes, &compiled.bit_names)
}

#[test]
fn a_sum_is_two_whole_numbers_and_one_sign_with_or_without_spaces() {
    let read = |text: &str| parse(text).map(|c| (c.a, c.operation, c.b));
    assert_eq!(read("13 × 7"), Ok((13, Operation::Multiply, 7)));
    for text in ["13*7", "13 x 7", " 13 X 7 "] {
        assert_eq!(read(text), Ok((13, Operation::Multiply, 7)), "{text}");
    }
    assert_eq!(read("100/9"), Ok((100, Operation::Divide, 9)));
    assert_eq!(read("100 ÷ 9"), Ok((100, Operation::Divide, 9)));
    assert_eq!(read("3 - 5"), Ok((3, Operation::Subtract, 5)));
    assert_eq!(read("3 − 5"), Ok((3, Operation::Subtract, 5)));
    assert_eq!(read("3+5"), Ok((3, Operation::Add, 5)));
    assert_eq!(read("3 < 5"), Ok((3, Operation::Less, 5)));
    assert_eq!(read("3 > 5"), Ok((3, Operation::Greater, 5)));
    assert_eq!(read("4 = 4"), Ok((4, Operation::Equal, 4)));
    assert_eq!(read("4 == 4"), Ok((4, Operation::Equal, 4)));
    // What cannot be read says why.
    let why = |text: &str| parse(text).unwrap_err();
    for text in ["", "13", "13 ×", "× 7", "1 + 2 + 3", "a + 2", "2.5 + 1"] {
        assert!(why(text).contains("Write two whole numbers"), "{text}");
    }
    assert!(why("-3 + 2").contains("whole numbers from 0"));
    assert!(why("7 / 0").contains("Dividing by 0"));
    // Too large: 255 × 255 needs 8 + 8 + 16 = 32 qubits, and 200 / 9 needs 18.
    let message = why("255 × 255");
    assert!(message.contains("32 qubits"), "{message}");
    assert!(why("200 / 9").contains("18 qubits"));
    assert!(parse("255 + 255").is_ok());
}

#[test]
fn each_answer_register_is_just_long_enough_that_nothing_wraps() {
    let registers = |text: &str| parse(text).unwrap().registers();
    // 200 has 8 digits and 99 has 7: the sum, below 2⁹, gets 9 qubits.
    assert_eq!(registers("200 + 99"), [("a", 8), ("s", 9)]);
    // |3 − 5| < 2³, held with a sign in 4 qubits.
    assert_eq!(registers("3 − 5"), [("b", 3), ("s", 4)]);
    // 13·7 < 2⁴·2³.
    assert_eq!(registers("13 × 7"), [("a", 4), ("b", 3), ("p", 7)]);
    // 100 / 9: a quotient of 7 − 4 + 1 = 4 qubits, so that 9·2⁴ > 100; r of 4 + 4.
    assert_eq!(registers("100 / 9"), [("r", 8), ("d", 4), ("q", 4)]);
    // A divisor with more digits than the dividend: quotient 0, in one qubit.
    assert_eq!(registers("3 / 12"), [("r", 5), ("d", 4), ("q", 1)]);
    assert_eq!(
        registers("5 < 12"),
        [("a", 4), ("b", 4), ("c", 1), ("t", 1)]
    );
    assert_eq!(bits(0), 1);
    assert_eq!(bits(1), 1);
    assert_eq!(bits(255), 8);
    assert_eq!(bits(256), 9);
}

#[test]
fn an_answer_is_written_as_the_sum_would_be_said() {
    let says = |text: &str| {
        let calculation = parse(text).unwrap();
        calculation.says(calculation.expected())
    };
    assert_eq!(says("13 * 7"), "13 × 7 = 91");
    assert_eq!(says("3 - 5"), "3 − 5 = −2");
    assert_eq!(says("100 / 9"), "100 / 9 = 11 remainder 1");
    assert_eq!(says("5 < 12"), "5 < 12 is true");
    assert_eq!(says("5 = 12"), "5 = 12 is false");
}

#[test]
fn every_operation_on_every_pair_of_numbers_below_8_gives_the_classical_answer() {
    // On the ideal device, read back from the measured bits: one answer, the right one, every
    // time. Negative differences included (3 − 5 reads −2), and remainders.
    let operations = [
        Operation::Add,
        Operation::Subtract,
        Operation::Multiply,
        Operation::Divide,
        Operation::Less,
        Operation::Greater,
        Operation::Equal,
    ];
    for operation in operations {
        for a in 0..8u64 {
            for b in 0..8u64 {
                if operation == Operation::Divide && b == 0 {
                    continue;
                }
                let calculation = Calculation { a, operation, b };
                let answers = ideal_answers(&calculation);
                assert_eq!(answers, [(calculation.expected(), 1.0)], "{calculation}");
            }
        }
    }
}

#[test]
fn larger_sums_come_out_right_too() {
    for (text, answer) in [
        ("200 + 99", Answer::Number(299)),
        ("13 − 200", Answer::Number(-187)),
        ("13 × 7", Answer::Number(91)),
        (
            "100 / 9",
            Answer::Division {
                quotient: 11,
                remainder: 1,
            },
        ),
        ("100 < 99", Answer::Truth(false)),
    ] {
        let calculation = parse(text).unwrap();
        assert_eq!(calculation.expected(), answer, "{text}");
        assert_eq!(ideal_answers(&calculation), [(answer, 1.0)], "{text}");
    }
}

#[test]
fn the_program_describes_itself_and_costs_what_the_multiplier_s_derivation_counts() {
    let calculation = parse("13 × 7").unwrap();
    let program = calculation.program();
    let description = about(&program).unwrap();
    assert!(description.contains("13 × 7"), "{description}");
    assert!(description.contains("product = 91"), "{description}");
    // mul on 4- and 3-bit numbers into 7 qubits. For equal lengths n into 2n the library derives
    // 3n³ + 9n² − 2n; here, 13 × 13 (n = 4) must give 328, and set adds no two-qubit gate.
    let square = parse("13 × 13").unwrap().cost().unwrap();
    assert_eq!(square.two_qubit_gates, 3 * 64 + 9 * 16 - 2 * 4);
    assert_eq!(square.qubits, 16);
    assert_eq!(calculation.cost().unwrap().qubits, 14);
}

#[test]
fn on_the_chip_the_right_sum_comes_up_most_often_but_not_always() {
    // 2 + 3 on the lab's chip, exactly (5 qubits): gate errors, decay and misread bits make some
    // runs read another sum, but the right one stays far ahead.
    let calculation = parse("2 + 3").unwrap();
    let compiled = compile(&calculation.program()).unwrap();
    let report = run_program(
        &compiled,
        DevicePreset::Superconducting,
        EngineChoice::Exact,
        0,
    )
    .unwrap();
    let answers = calculation.answers(&report.outcomes, &report.bit_names);
    let (top, p) = answers[0];
    assert_eq!(top, Answer::Number(5));
    assert!(0.5 < p && p < 0.99, "right with p = {p}");
    let total: f64 = answers.iter().map(|(_, p)| p).sum();
    assert!((total - 1.0).abs() < 1e-9);
}
