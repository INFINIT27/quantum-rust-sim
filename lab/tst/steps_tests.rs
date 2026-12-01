//! Tests for `steps.rs`: each kind of step changes the snapshot the way its closed form says.

use std::f64::consts::PI;

use quantum_sim::lang::compile;

use super::*;
use crate::device::DevicePreset;
use crate::examples::Example;

/// Every snapshot of `source`, ideal or on `device`.
fn steps_on(source: &str, device: DevicePreset) -> Vec<Snapshot> {
    let compiled = compile(source).unwrap();
    let diagram = Diagram::of(&compiled);
    let model = device.noise_model(compiled.circuit.num_qubits()).unwrap();
    snapshots(&compiled.circuit, &diagram, &model, || false)
        .unwrap()
        .unwrap()
}

fn steps(source: &str) -> Vec<Snapshot> {
    steps_on(source, DevicePreset::Ideal)
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-12
}

fn bloch_is(view: &QubitView, expected: [f64; 3]) -> bool {
    view.bloch.iter().zip(expected).all(|(&a, b)| close(a, b))
}

/// The difference of two phases, brought into `(−π, π]`.
fn phase_difference(a: f64, b: f64) -> f64 {
    let d = (a - b).rem_euclid(2.0 * PI);
    if d > PI {
        d - 2.0 * PI
    } else {
        d
    }
}

#[test]
fn there_is_a_snapshot_at_every_boundary_and_the_first_is_the_start() {
    let s = steps("qubit a, b\nbit m\na.h\na.cnot(b)\nb => m");
    assert_eq!(s.len(), 4, "three columns, four boundaries");
    for view in &s[0].qubits {
        assert!(
            close(view.p_one, 0.0) && bloch_is(view, [0.0, 0.0, 1.0]) && close(view.purity, 1.0)
        );
    }
    assert_eq!(s[0].bits, vec![0.0]);
    assert_eq!(s[0].basis.len(), 1);
    assert_eq!(s[0].basis[0].bits, "00");
}

#[test]
fn a_hadamard_moves_the_qubit_from_the_pole_to_the_equator() {
    // H|0⟩ = (|0⟩ + |1⟩)/√2: P(1) from 0 to ½, Bloch vector from +Z to +X, still pure.
    let s = steps("qubit a\na.h");
    let after = s[1].qubits[0];
    assert!(
        close(after.p_one, 0.5) && bloch_is(&after, [1.0, 0.0, 0.0]) && close(after.purity, 1.0)
    );
    let probabilities: Vec<f64> = s[1].basis.iter().map(|r| r.probability).collect();
    assert!(probabilities.iter().all(|&p| close(p, 0.5)));
    let phases: Vec<f64> = s[1].basis.iter().map(|r| r.phase.unwrap()).collect();
    assert!(close(phase_difference(phases[0], phases[1]), 0.0));
}

#[test]
fn a_phase_gate_turns_the_bloch_vector_and_leaves_p1_alone() {
    // Z|+⟩ = |−⟩ and S|+⟩ = (|0⟩ + i|1⟩)/√2: P(1) stays ½, the vector turns to −X and to +Y, and
    // the amplitudes' relative phase becomes π and π/2.
    let z = steps("qubit a\na.h.z");
    assert!(close(z[2].qubits[0].p_one, 0.5));
    assert!(bloch_is(&z[2].qubits[0], [-1.0, 0.0, 0.0]));
    let phase = |s: &Snapshot, bits: &str| {
        s.basis
            .iter()
            .find(|r| r.bits == bits)
            .unwrap()
            .phase
            .unwrap()
    };
    assert!(close(
        phase_difference(phase(&z[2], "1"), phase(&z[2], "0")).abs(),
        PI
    ));
    let s = steps("qubit a\na.h.s");
    assert!(bloch_is(&s[2].qubits[0], [0.0, 1.0, 0.0]));
    assert!(close(
        phase_difference(phase(&s[2], "1"), phase(&s[2], "0")),
        PI / 2.0
    ));
}

#[test]
fn entangling_leaves_each_qubit_mixed_and_the_pair_pure() {
    // (|00⟩ + |11⟩)/√2: each qubit alone is completely mixed (purity ½, no Bloch vector), while
    // the pair is pure.
    let s = steps("qubit a, b\na.h.cnot(b)");
    let bell = &s[2];
    for view in &bell.qubits {
        assert!(close(view.purity, 0.5) && bloch_is(view, [0.0, 0.0, 0.0]));
    }
    assert!(close(bell.purity, 1.0));
    let mut kets: Vec<&str> = bell.basis.iter().map(|r| r.bits.as_str()).collect();
    kets.sort();
    assert_eq!(kets, ["00", "11"]);
}

#[test]
fn a_measurement_fills_its_bit_and_takes_the_phase_away() {
    // Measuring |+⟩ leaves |0⟩ or |1⟩, half the time each: P(1) stays ½, ⟨X⟩ falls from 1 to 0,
    // the register is mixed, so no phases are shown, and the bit reads 1 half the time.
    let s = steps("qubit a\nbit m\na.h => m");
    let measured = &s[2];
    assert!(close(measured.qubits[0].p_one, 0.5));
    assert!(bloch_is(&measured.qubits[0], [0.0, 0.0, 0.0]));
    assert!(close(measured.purity, 0.5));
    assert!(measured.basis.iter().all(|r| r.phase.is_none()));
    assert!(close(s[1].bits[0], 0.0) && close(measured.bits[0], 0.5));
}

#[test]
fn teleportation_delivers_the_state_to_the_receiver_before_it_is_read() {
    // Ry(2π/3)|0⟩ has Bloch vector (sin 2π/3, 0, cos 2π/3). Once the corrections have run, `c`
    // holds it, pure. The last column then measures `c`: P(1) stays 3/4 and ⟨X⟩ is lost.
    let s = steps(Example::Teleport.source());
    let theta = 2.0 * PI / 3.0;
    let corrected = s[s.len() - 2].qubits[2];
    assert!(bloch_is(&corrected, [theta.sin(), 0.0, theta.cos()]));
    assert!(close(corrected.p_one, 0.75) && close(corrected.purity, 1.0));
    let read = s[s.len() - 1].qubits[2];
    assert!(close(read.p_one, 0.75) && bloch_is(&read, [0.0, 0.0, theta.cos()]));
}

#[test]
fn on_the_chip_waiting_shows_as_decay_across_its_step() {
    // X, then 100 µs of waiting with T1 = 100 µs: P(1) falls to about 1/e.
    let s = steps_on("qubit a\na.x.wait(100us)", DevicePreset::Superconducting);
    let (excited, waited) = (s[1].qubits[0].p_one, s[2].qubits[0].p_one);
    assert!(excited > 0.99, "{excited}");
    assert!((waited - (-1.0f64).exp()).abs() < 0.01, "{waited}");
}

#[test]
fn amplitudes_are_the_state_up_to_its_global_phase() {
    // Ry(1)|0⟩ = cos(½)|0⟩ + sin(½)|1⟩, real, with the larger amplitude already positive.
    let compiled = compile("qubit a\na.ry(1)").unwrap();
    let program = quantum_sim::Program::ideal(&compiled.circuit);
    let rho = Exact.run(&program).unwrap().state;
    let a = amplitudes(&rho);
    assert!(close(a[0].re, 0.5f64.cos()) && close(a[1].re, 0.5f64.sin()));
    assert!(close(a[0].im, 0.0) && close(a[1].im, 0.0));
}

#[test]
fn the_partial_circuit_keeps_the_columns_before_the_boundary() {
    let compiled = compile(Example::Ghz.source()).unwrap();
    let diagram = Diagram::of(&compiled);
    assert!(partial_circuit(&compiled.circuit, &diagram, 0)
        .instructions()
        .is_empty());
    assert_eq!(
        partial_circuit(&compiled.circuit, &diagram, diagram.columns),
        compiled.circuit
    );
    assert_eq!(
        partial_circuit(&compiled.circuit, &diagram, 1).instructions(),
        &compiled.circuit.instructions()[..1],
        "only the H"
    );
}

#[test]
fn a_stopped_job_gives_nothing() {
    let compiled = compile("qubit a\na.h").unwrap();
    let diagram = Diagram::of(&compiled);
    assert!(snapshots(&compiled.circuit, &diagram, &NoiseModel::none(), || true).is_none());
}

#[test]
fn a_custom_gate_is_one_step_from_before_to_after_the_whole_gate() {
    // `swap_by_cnots` is three CNOTs. Stepping over its box goes from |10⟩ straight to |01⟩, with
    // no snapshot of the halfway state |11⟩ that the CNOTs pass through.
    let source = "gate swap_by_cnots(a, b) { a.cnot(b); b.cnot(a); a.cnot(b) }\n\
                  qubit p, q\np.x\np.swap_by_cnots(q)";
    let s = steps(source);
    assert_eq!(s.len(), 3, "start, after X, after the whole gate");
    assert!(close(s[1].qubits[0].p_one, 1.0) && close(s[1].qubits[1].p_one, 0.0));
    assert!(close(s[2].qubits[0].p_one, 0.0) && close(s[2].qubits[1].p_one, 1.0));
    let compiled = compile(source).unwrap();
    let diagram = Diagram::of(&compiled);
    assert_eq!(
        partial_circuit(&compiled.circuit, &diagram, 1).instructions(),
        &compiled.circuit.instructions()[..1],
        "the gate's instructions are kept or left out together"
    );
}
