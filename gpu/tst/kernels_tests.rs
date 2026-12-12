//! Tests for `kernels.rs`: each kernel against the library's CPU kernels on the same state, and
//! on a state large enough to use rows of workgroups. They need a GPU, so they are ignored by
//! default: `cargo test -p quantum-gpu -- --ignored`.

use quantum_sim::engine::{kernel, State};
use quantum_sim::Pauli;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

use super::*;

/// How far an `f32` result may be from the `f64` one, for numbers of size about one: a few
/// hundred roundings of `6·10⁻⁸`.
const F32_TOLERANCE: f64 = 2e-5;

fn gpu() -> Gpu {
    Gpu::new().expect("these tests need a GPU")
}

fn random_complex(rng: &mut ChaCha8Rng) -> Complex {
    Complex::new(rng.gen_range(-1.0..1.0), rng.gen_range(-1.0..1.0))
}

/// A normalised random state of `n` qubits.
fn random_state(rng: &mut ChaCha8Rng, n: usize) -> Vec<Complex> {
    let v: Vec<Complex> = (0..1 << n).map(|_| random_complex(rng)).collect();
    State::from_amplitudes(v).unwrap().amplitudes().to_vec()
}

/// A random matrix of `size` (not unitary: the kernels are linear in it, and a general matrix
/// tests every entry's place).
fn random_matrix(rng: &mut ChaCha8Rng, size: usize) -> Matrix {
    let mut m = Matrix::zeros(size);
    for r in 0..size {
        for c in 0..size {
            m.set(r, c, random_complex(rng) * 0.5);
        }
    }
    m
}

fn max_difference(a: &[Complex], b: &[Complex]) -> f64 {
    a.iter()
        .zip(b)
        .map(|(x, y)| (x - y).norm())
        .fold(0.0, f64::max)
}

fn targets(n: usize) -> Vec<Vec<usize>> {
    let singles = (0..n).map(|q| vec![q]);
    let pairs = (0..n).flat_map(|a| (0..n).filter(move |&b| b != a).map(move |b| vec![a, b]));
    singles.chain(pairs).collect()
}

#[test]
#[ignore = "needs a GPU: cargo test -p quantum-gpu -- --ignored"]
fn the_gpu_kernels_match_the_cpu_kernels_on_every_qubit_and_ordered_pair() {
    let gpu = gpu();
    let mut rng = ChaCha8Rng::seed_from_u64(1);
    let n = 6;
    for qubits in targets(n) {
        let v = random_state(&mut rng, n);
        let m = random_matrix(&mut rng, 1 << qubits.len());
        let state = gpu.state(n).unwrap();
        state.upload(&v);
        state.apply(&m, &qubits);
        let mut expected = v.clone();
        kernel::apply(&mut expected, &qubits, &m);
        let difference = max_difference(&state.download(), &expected);
        assert!(difference < F32_TOLERANCE, "{qubits:?}: {difference}");
    }
}

#[test]
#[ignore = "needs a GPU: cargo test -p quantum-gpu -- --ignored"]
fn local_states_and_expectations_on_the_gpu_match_the_cpu() {
    let gpu = gpu();
    let mut rng = ChaCha8Rng::seed_from_u64(2);
    let n = 6;
    let v = random_state(&mut rng, n);
    let state = gpu.state(n).unwrap();
    state.upload(&v);
    for qubits in targets(n) {
        let ours = state.local_state(&qubits);
        let expected = kernel::local_state(&v, &qubits);
        assert!(ours.distance(&expected) < F32_TOLERANCE, "{qubits:?}");
    }
    let cpu = State::from_amplitudes(v).unwrap();
    let observables = [
        PauliProduct::z(0),
        PauliProduct::new(&[(0, Pauli::X)]).unwrap(),
        PauliProduct::new(&[(1, Pauli::Y), (3, Pauli::Z)]).unwrap(),
        PauliProduct::new(&[(0, Pauli::Y), (2, Pauli::Y), (5, Pauli::X)]).unwrap(),
        PauliProduct::new(&[(1, Pauli::Y), (2, Pauli::X), (4, Pauli::Y), (5, Pauli::Y)]).unwrap(),
    ];
    for o in &observables {
        let (ours, expected) = (state.expectation(o), cpu.expectation(o));
        assert!(
            (ours - expected).abs() < F32_TOLERANCE,
            "{o:?}: {ours} against {expected}"
        );
    }
}

#[test]
#[ignore = "needs a GPU and 512 MiB of its memory: cargo test -p quantum-gpu -- --ignored"]
fn a_state_too_large_for_one_row_of_workgroups_is_still_covered_whole() {
    // 26 qubits: 2²⁵ pairs is 131 072 workgroups of 256, more than one row of 65 535 can hold, so
    // the dispatch uses rows. H on every qubit makes every amplitude 2^(−13): ⟨X_q⟩ = 1 and
    // ⟨Z_q⟩ = 0 for every qubit, and the state of any two qubits is a quarter in every entry.
    // A pair or a row left out would break all three.
    let gpu = gpu();
    let n = 26;
    let state = gpu.state(n).unwrap();
    let hadamard = quantum_sim::Gate::H.matrix();
    for q in 0..n {
        state.apply(&hadamard, &[q]);
    }
    for q in [0, 13, 25] {
        let x = state.expectation(&PauliProduct::new(&[(q, Pauli::X)]).unwrap());
        let z = state.expectation(&PauliProduct::z(q));
        assert!(
            (x - 1.0).abs() < 1e-4 && z.abs() < 1e-4,
            "qubit {q}: {x}, {z}"
        );
    }
    let sigma = state.local_state(&[25, 0]);
    for r in 0..4 {
        for c in 0..4 {
            assert!((sigma.at(r, c) - Complex::new(0.25, 0.0)).norm() < 1e-4);
        }
    }
}
