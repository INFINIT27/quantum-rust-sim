//! Tests for `fitting.rs`.

use quantum_sim::{Engine, Exact, Program};

use super::*;
use crate::examples::Example;
use crate::lab::{run_program, EngineChoice, Lab};

#[test]
fn only_the_chip_in_a_line_fits_programs() {
    let compiled = lang::compile(Example::Bell.source()).unwrap();
    assert_eq!(fit(&compiled, DevicePreset::Ideal), Ok(None));
    assert_eq!(fit(&compiled, DevicePreset::Superconducting), Ok(None));
    assert!(fit(&compiled, DevicePreset::Line).unwrap().is_some());
}

#[test]
fn the_fitted_circuit_computes_what_the_program_does() {
    // Grover's search: every pair of its four qubits interacts, so the line needs swaps.
    let compiled = lang::compile(Example::Grover.source()).unwrap();
    let fit = fit(&compiled, DevicePreset::Line).unwrap().unwrap();
    assert!(fit.transpiled.swaps > 0);
    let before = Exact.outcomes(&Program::ideal(&compiled.circuit)).unwrap();
    let after = Exact
        .outcomes(&Program::ideal(&fit.transpiled.circuit))
        .unwrap();
    for outcome in 0..16 {
        assert!((before.probability(outcome) - after.probability(outcome)).abs() < 1e-10);
    }
    // Each wire is a physical qubit named with the program qubit it starts with.
    for (name, &p) in compiled.qubit_names.iter().zip(&fit.transpiled.start) {
        assert_eq!(fit.diagram.wires[p], format!("Q{p}: {name}"));
    }
    assert_eq!(fit.diagram.num_qubits, compiled.circuit.num_qubits());
    assert!(
        fit.predicted > 0.0 && fit.predicted < 0.1,
        "{}",
        fit.predicted
    );
}

#[test]
fn a_run_on_the_line_runs_the_fitted_circuit_and_says_what_it_cost() {
    let compiled = lang::compile(Example::Bell.source()).unwrap();
    let report = run_program(&compiled, DevicePreset::Line, EngineChoice::Exact, 1).unwrap();
    assert!(
        report.summary.contains("Fitted to the line"),
        "{}",
        report.summary
    );
    // Still mostly 00 and 11, with the chip's noise.
    let p = report.outcomes.probability(0) + report.outcomes.probability(3);
    assert!(p > 0.85 && p < 1.0, "{p}");
    // The lab fits on every edit, and its step view, which follows the program as written, says
    // it does not apply.
    let mut lab = Lab::new();
    lab.set_device(DevicePreset::Line);
    assert!(matches!(lab.fit(), Some(Ok(_))));
    assert!(!lab.show_fitted());
    lab.set_show_fitted(true);
    assert!(lab.show_fitted());
    assert!(matches!(lab.steps(), Some(Err(_))));
    lab.set_device(DevicePreset::Superconducting);
    assert!(lab.fit().is_none() && !lab.show_fitted());
}
