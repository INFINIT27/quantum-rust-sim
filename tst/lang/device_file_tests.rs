//! Tests for `device_file.rs`: a file gives the device built by hand with the same numbers, a
//! frequency plan gives the device built from physics, units and dimensions are checked, and every
//! error points at its place in the text.

use std::collections::HashMap;
use std::f64::consts::PI;

use super::*;
use crate::engine::{Engine, Exact};
use crate::lang::compile;
use crate::noise::{Coupling, NoiseModel, QubitPhysics};

/// The example from the module documentation.
const CHIP: &str = "\
# A three-qubit chip.
measure 1us                    # how long a measurement takes
reset 500ns                    # how long a reset takes

qubit 0..3 {                   # the same settings for qubits 0, 1 and 2
    t1 100us; t2 80us
    temperature 50mK; frequency 5GHz
    readout 2%, 4%             # misread a 0 as 1, and a 1 as 0
    reset_error 1%
}

gate one_qubit { time 30ns; error 0.1% }
gate x { time 20ns }                              # x on its own: faster, and no error
gate cnot, cz { time 300ns; error 1% published }  # a published figure, relaxation included

link 0, 1 { zz 50kHz }         # a two-qubit gate may join 0 and 1; they couple at 50 kHz
link 1, 2                      # linked, with no coupling
";

/// The error a device file gives: line, column, message.
fn error(source: &str) -> (usize, usize, String) {
    match read_device(source) {
        Err(Error::Program {
            line,
            column,
            message,
        }) => (line, column, message),
        other => panic!("expected an error with its place, got {other:?}"),
    }
}

/// Asserts that `source` fails at `line` and `column` with a message containing `part`.
fn fails_at(source: &str, line: usize, column: usize, part: &str) {
    let (l, c, message) = error(source);
    assert_eq!((l, c), (line, column), "{message}");
    assert!(message.contains(part), "`{message}` does not say `{part}`");
}

#[test]
fn a_device_file_gives_the_device_built_by_hand() {
    // Each number as the file states it: a value with a unit is divided by its count per SI
    // unit (`100us` is 100/10⁶ s) or multiplied by its size (`5GHz` is 5·10⁹ Hz), as written here.
    let population = excited_population(5.0 * 1e9, 50.0 / 1e3).unwrap();
    let relaxation = Relaxation::new(100.0 / 1e6, 80.0 / 1e6, population).unwrap();
    let qubit = QubitSpec {
        relaxation,
        readout: ReadoutError::new(2.0 / 100.0, 4.0 / 100.0).unwrap(),
        reset_error: 1.0 / 100.0,
    };
    let mut gates = HashMap::new();
    for kind in GateKind::ALL.iter().filter(|k| k.qubits() == 1) {
        gates.insert(
            *kind,
            GateSpec {
                seconds: 30.0 / 1e9,
                infidelity: 0.1 / 100.0,
            },
        );
    }
    gates.insert(
        GateKind::X,
        GateSpec {
            seconds: 20.0 / 1e9,
            infidelity: 0.0,
        },
    );
    let cnot = GateSpec::from_published(300.0 / 1e9, 1.0 / 100.0, &[relaxation; 2]).unwrap();
    gates.insert(GateKind::Cnot, cnot);
    gates.insert(GateKind::Cz, cnot);
    let device = Device {
        qubits: vec![qubit.clone(), qubit.clone(), qubit],
        gates,
        links: vec![
            Link {
                a: 0,
                b: 1,
                zz_rad_per_s: 2.0 * PI * (50.0 * 1e3),
            },
            Link {
                a: 1,
                b: 2,
                zz_rad_per_s: 0.0,
            },
        ],
        measure_seconds: 1.0 / 1e6,
        reset_seconds: 500.0 / 1e9,
    };
    assert_eq!(read_device(CHIP).unwrap(), device);
}

#[test]
fn a_frequency_plan_gives_the_device_built_from_physics() {
    let file = "\
qubit 0 { t1 80us; t2 60us; temperature 20mK; frequency 5GHz;    anharmonicity -300MHz }
qubit 1 { t1 80us; t2 60us; temperature 20mK; frequency 5.15GHz; anharmonicity -300MHz }
gate cnot { time 300ns; error 1% }
link 0, 1 { exchange 5MHz }
";
    let physics = |frequency_hz| QubitPhysics {
        frequency_hz,
        anharmonicity_hz: -(300.0 * 1e6),
        temperature_k: 20.0 / 1e3,
        t1_s: 80.0 / 1e6,
        t2_s: 60.0 / 1e6,
        readout: ReadoutError::perfect(),
        reset_error: 0.0,
    };
    let gates = HashMap::from([(
        GateKind::Cnot,
        GateSpec {
            seconds: 300.0 / 1e9,
            infidelity: 1.0 / 100.0,
        },
    )]);
    let device = Device::from_physics(
        &[physics(5.0 * 1e9), physics(5.15 * 1e9)],
        &[Coupling {
            a: 0,
            b: 1,
            exchange_hz: 5.0 * 1e6,
        }],
        gates,
        0.0,
        0.0,
    )
    .unwrap();
    assert_eq!(read_device(file).unwrap(), device);
    // The coupling is not zero: it came from the levels, through perturbation theory.
    assert!(device.links[0].zz_rad_per_s.abs() > 0.0);
}

#[test]
fn dimensions_multiply_by_adding_their_powers_and_add_only_when_equal() {
    // 100 µs written three ways: a time, a time in other units, and one over a frequency
    // (s⁰ over s⁻¹ is s¹).
    let t1 = |value: &str| {
        let device = read_device(&format!("qubit 0 {{ t1 {value} }}")).unwrap();
        device.qubits[0].relaxation.t1_s()
    };
    assert_eq!(t1("100us"), 100.0 / 1e6);
    assert!((t1("0.1ms") - 1e-4).abs() < 1e-20);
    assert!((t1("1/10kHz") - 1e-4).abs() < 1e-20);
    assert!((t1("2 * 50µs") - 1e-4).abs() < 1e-20);

    fails_at("qubit 0 { t1 5GHz }", 1, 14, "this is a frequency");
    fails_at(
        "qubit 0 { t1 1us + 5GHz }",
        1,
        18,
        "a time and a frequency cannot be added",
    );
    // A time times a frequency is a plain number: the number of cycles in that time.
    fails_at("qubit 0 { t1 2us * 3MHz }", 1, 14, "this is a plain number");
    fails_at(
        "qubit 0 {}; gate x { time 1us / 1K }",
        1,
        27,
        "a quantity in s^1·K^-1",
    );
    fails_at(
        "qubit 0 {}; gate x { time (1us)^2 }",
        1,
        32,
        "a power takes plain numbers",
    );
    fails_at("qubit 0 { t1 100sec }", 1, 14, "`sec` is not a unit");
    fails_at("qubit 0 { reset_error (1/2) % 3 }", 1, 29, "no remainder");
}

#[test]
fn a_setting_left_out_is_the_ideal_value() {
    let device = read_device("qubit 0 {}\nqubit 1 { t1 100us }\ngate h {}").unwrap();
    assert_eq!(device.qubits[0].relaxation, Relaxation::none());
    assert_eq!(device.qubits[0].readout, ReadoutError::perfect());
    assert_eq!(device.qubits[0].reset_error, 0.0);
    // Only T1 given: T2 is 2·T1, no dephasing beyond what decay causes.
    let r = device.qubits[1].relaxation;
    assert_eq!((r.t1_s(), r.t2_s()), (1e-4, 2e-4));
    assert_eq!(
        device.gates[&GateKind::H],
        GateSpec {
            seconds: 0.0,
            infidelity: 0.0
        }
    );
    assert!(device.links.is_empty());
    assert_eq!((device.measure_seconds, device.reset_seconds), (0.0, 0.0));
}

#[test]
fn a_published_error_is_converted_only_where_it_is_well_defined() {
    // Converted with the qubits' relaxation, it is smaller than the published figure. (At 1%
    // it would be refused: relaxation alone over 400 ns at these T1 and T2 is 1.1%.)
    let device = read_device(
        "qubit 0..2 { t1 50us; t2 40us }\ngate cnot { time 400ns; error 2% published }",
    )
    .unwrap();
    let r = device.qubits[0].relaxation;
    let expected = GateSpec::from_published(400.0 / 1e9, 2.0 / 100.0, &[r, r]).unwrap();
    assert_eq!(device.gates[&GateKind::Cnot], expected);
    // About 1.1% of the 2% is relaxation during the 400 ns; the rest is the gate itself.
    assert!(expected.infidelity < 0.01);

    // Qubits with different T1: one error for every qubit cannot be converted.
    fails_at(
        "qubit 0 { t1 50us }\nqubit 1 { t1 60us }\ngate cnot { error 1% published }",
        3,
        22,
        "every qubit must share T1 and T2",
    );
    // A published figure below what relaxation alone explains.
    fails_at(
        "qubit 0 { t1 10us; t2 10us }\ngate x { time 1us; error 0.01% published }",
        2,
        20,
        "the published error",
    );
    fails_at(
        "qubit 0 {}\ngate x { time 1ns published }",
        2,
        19,
        "does not go after `time`",
    );
}

#[test]
fn every_error_points_at_its_place() {
    fails_at("", 1, 1, "at least one qubit");
    fails_at("qbit 0 {}", 1, 1, "`qbit` is not an item");
    fails_at(
        "qubit 0 { t3 1us }",
        1,
        11,
        "`t3` is not a setting of a qubit",
    );
    fails_at("qubit 0 { t1 1us; t1 2us }", 1, 19, "`t1` is given twice");
    fails_at("qubit 0 {}\nqubit 2 {}", 2, 7, "qubit 1 is missing");
    fails_at(
        "qubit 0..2 {}\nqubit 1 {}",
        2,
        7,
        "qubit 1 is described twice",
    );
    fails_at("qubit 1.5 {}", 1, 7, "a whole number");
    fails_at("qubit 0 {}\nlink 0, 1", 2, 9, "qubit 1 is not described");
    fails_at("qubit 0..2 {}\nlink 1, 1", 2, 9, "two different qubits");
    fails_at("qubit 0..2 {}\nlink 0, 1\nlink 1, 0", 3, 1, "linked twice");
    fails_at(
        "qubit 0..2 { frequency 5GHz }\nlink 0, 1 { exchange 5MHz }",
        2,
        13,
        "qubit 0 has no `anharmonicity`",
    );
    fails_at("qubit 0 {}\ngate cnott {}", 2, 6, "`cnott` is not a gate");
    fails_at(
        "qubit 0 {}\ngate x {}\ngate x {}",
        3,
        6,
        "gate `x` is given twice",
    );
    fails_at(
        "qubit 0 { temperature 50mK }",
        1,
        11,
        "needs the qubit's `frequency`",
    );
    fails_at("qubit 0 { readout 2% }", 1, 11, "takes two values");
    fails_at("qubit 0 { readout 2%, 140% }", 1, 11, "readout");
    fails_at("qubit 0 { t1 10us; t2 30us }", 1, 20, "the relaxation");
    fails_at("qubit 0 {}\ngate x { error 60% }", 2, 16, "from 0 to 0.5");
    fails_at("qubit 0 { t1 1us", 1, 17, "`}` to close the block");
    fails_at(
        "qubit 0 {}\nmeasure 1us\nmeasure 2us",
        3,
        1,
        "`measure` is given twice",
    );
    fails_at("qubit 0 {}\nreset -1us", 2, 7, "cannot be negative");
}

#[test]
fn a_program_runs_on_the_device_its_file_describes() {
    // An excited qubit left alone for one T1 keeps its excitation with probability 1/e.
    let device = read_device("qubit 0 { t1 100us }\ngate x {}").unwrap();
    let compiled = compile("qubit a\nbit m\na.x.wait(100us) => m").unwrap();
    let program = NoiseModel::for_device(device)
        .unwrap()
        .compile(&compiled.circuit)
        .unwrap();
    let p1 = Exact.outcomes(&program).unwrap().probability(1);
    assert!((p1 - (-1.0f64).exp()).abs() < 1e-12, "{p1}");
}
