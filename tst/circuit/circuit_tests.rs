//! Tests for `circuit.rs`: instructions are checked when added.

use super::*;
use crate::circuit::Condition;

#[test]
fn valid_instructions_are_kept_in_order() {
    let mut c = Circuit::new(2, 2);
    c.h(0).unwrap().cnot(0, 1).unwrap().measure_all().unwrap();
    assert_eq!(c.instructions().len(), 4);
    assert_eq!(
        c.instructions()[1],
        Instruction::Gate {
            gate: Gate::Cnot,
            qubits: vec![0, 1]
        }
    );
    assert_eq!(
        c.instructions()[3],
        Instruction::Measure { qubit: 1, bit: 1 }
    );
}

#[test]
fn out_of_range_indices_are_rejected() {
    let mut c = Circuit::new(2, 1);
    assert_eq!(
        c.x(2).unwrap_err(),
        Error::QubitOutOfRange {
            qubit: 2,
            num_qubits: 2
        }
    );
    assert_eq!(
        c.measure(0, 1).unwrap_err(),
        Error::BitOutOfRange {
            bit: 1,
            num_bits: 1
        }
    );
    assert!(matches!(
        c.measure_all(),
        Err(Error::BitOutOfRange { bit: 1, .. })
    ));
}

#[test]
fn malformed_instructions_are_rejected_and_leave_the_circuit_unchanged() {
    let mut c = Circuit::new(3, 0);
    c.h(0).unwrap();
    let before = c.clone();
    assert_eq!(c.cnot(1, 1).unwrap_err(), Error::RepeatedQubit(1));
    assert_eq!(
        c.gate(Gate::H, &[0, 1]).unwrap_err(),
        Error::WrongQubitCount {
            expected: 1,
            given: 2
        }
    );
    assert_eq!(c.rx(f64::NAN, 0).unwrap_err(), Error::NotFinite("angle"));
    assert_eq!(c.sync(&[0, 2, 0]).unwrap_err(), Error::RepeatedQubit(0));
    assert!(c.wait(0, -1e-9).is_err());
    assert_eq!(
        c.wait(0, f64::INFINITY).unwrap_err(),
        Error::NotFinite("seconds")
    );
    assert_eq!(c, before);
}

#[test]
fn a_conditioned_instruction_is_checked_like_its_inner_one() {
    let mut c = Circuit::new(2, 2);
    let x1 = Instruction::Gate {
        gate: Gate::X,
        qubits: vec![1],
    };
    c.when(Condition::is_one(0), x1.clone()).unwrap();
    c.when(Condition::is_zero(1), Instruction::Reset { qubit: 0 })
        .unwrap();
    c.when(
        Condition::is_one(0),
        Instruction::Measure { qubit: 1, bit: 1 },
    )
    .unwrap();
    assert_eq!(c.instructions()[0].action(), &x1);
    assert_eq!(c.instructions()[0].condition(), Some(&Condition::is_one(0)));
    assert_eq!(c.instructions()[2].bit_written(), Some(1));
    assert_eq!(c.instructions()[0].qubits(), vec![1]);

    let before = c.clone();
    assert_eq!(
        c.when(Condition::is_one(2), x1.clone()).unwrap_err(),
        Error::BitOutOfRange {
            bit: 2,
            num_bits: 2
        }
    );
    assert!(matches!(
        c.when(
            Condition::is_one(0),
            Instruction::Gate {
                gate: Gate::X,
                qubits: vec![5]
            }
        ),
        Err(Error::QubitOutOfRange { qubit: 5, .. })
    ));
    assert_eq!(
        c.when(
            Condition::is_one(0),
            Instruction::Wait {
                qubit: 0,
                seconds: 1e-9
            }
        )
        .unwrap_err(),
        Error::CannotCondition("wait")
    );
    let nested = Instruction::When {
        condition: Condition::is_one(1),
        instruction: Box::new(x1),
    };
    assert_eq!(
        c.when(Condition::is_one(0), nested).unwrap_err(),
        Error::CannotCondition("when")
    );
    assert_eq!(c, before);
}
