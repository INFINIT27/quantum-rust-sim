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

#[test]
#[ignore = "needs a GPU: cargo test -p quantum-gpu -- --ignored"]
fn a_state_cut_into_chunks_of_every_size_matches_the_cpu_kernels() {
    // Six qubits in chunks of 0 to 6 qubits: from 64 chunks of one amplitude (every qubit global,
    // so every member of a group in a chunk of its own) to one chunk (every qubit local). Every
    // gate on every qubit and ordered pair, every local state, and Pauli products whose flips and
    // signs fall on local qubits, global ones and both, against the CPU kernels.
    let gpu = gpu();
    let mut rng = ChaCha8Rng::seed_from_u64(3);
    let n = 6;
    let observables = [
        PauliProduct::new(&[(0, Pauli::X)]).unwrap(),
        PauliProduct::new(&[(5, Pauli::X)]).unwrap(),
        PauliProduct::z(5),
        PauliProduct::new(&[(1, Pauli::Y), (4, Pauli::Z)]).unwrap(),
        PauliProduct::new(&[(0, Pauli::Z), (3, Pauli::Y), (5, Pauli::X)]).unwrap(),
        PauliProduct::new(&[(1, Pauli::Y), (2, Pauli::X), (4, Pauli::Y), (5, Pauli::Y)]).unwrap(),
    ];
    for chunk_qubits in 0..=n {
        for qubits in targets(n) {
            let v = random_state(&mut rng, n);
            let m = random_matrix(&mut rng, 1 << qubits.len());
            let state = gpu.state_in_chunks(n, chunk_qubits).unwrap();
            assert_eq!(state.num_chunks(), 1 << (n - chunk_qubits));
            state.upload(&v);
            state.apply(&m, &qubits);
            let mut expected = v.clone();
            kernel::apply(&mut expected, &qubits, &m);
            let difference = max_difference(&state.download(), &expected);
            assert!(
                difference < F32_TOLERANCE,
                "chunks of {chunk_qubits}, {qubits:?}: {difference}"
            );
            let sigma = state.local_state(&qubits);
            let expected = kernel::local_state(&state.download(), &qubits);
            assert!(
                sigma.distance(&expected) < F32_TOLERANCE,
                "chunks of {chunk_qubits}, local state of {qubits:?}"
            );
        }
        let v = random_state(&mut rng, n);
        let state = gpu.state_in_chunks(n, chunk_qubits).unwrap();
        state.upload(&v);
        let cpu = State::from_amplitudes(v).unwrap();
        for o in &observables {
            let (ours, expected) = (state.expectation(o), cpu.expectation(o));
            assert!(
                (ours - expected).abs() < F32_TOLERANCE,
                "chunks of {chunk_qubits}, {o:?}: {ours} against {expected}"
            );
        }
    }
}

#[test]
#[ignore = "needs a GPU with 8 GiB free: cargo test --release -p quantum-gpu -- --ignored"]
fn thirty_qubits_fit_on_the_gpu_in_chunks() {
    // 30 qubits is 2³⁰ amplitudes, 8 GiB: more than one binding holds (2 GiB on an RTX 4070
    // SUPER), so the state is several chunks, and the top qubits are global. H on every qubit
    // makes every amplitude 2^(−15): ⟨X_q⟩ = 1 and ⟨Z_q⟩ = 0 on every qubit, local or global, and
    // the state of any two is a quarter in every entry, including two global qubits. A chunk left
    // out, or a global qubit's pairs mixed wrongly, would break these.
    let gpu = gpu();
    let n = 30;
    let state = gpu.state(n).unwrap();
    assert!(state.num_chunks() > 1, "one chunk binds all 30 qubits here");
    let top = n - 1;
    let hadamard = quantum_sim::Gate::H.matrix();
    for q in 0..n {
        state.apply(&hadamard, &[q]);
    }
    for q in [0, state.chunk_qubits() - 1, state.chunk_qubits(), top] {
        let x = state.expectation(&PauliProduct::new(&[(q, Pauli::X)]).unwrap());
        let z = state.expectation(&PauliProduct::z(q));
        assert!(
            (x - 1.0).abs() < 1e-4 && z.abs() < 1e-4,
            "qubit {q}: {x}, {z}"
        );
    }
    let xx = state.expectation(&PauliProduct::new(&[(0, Pauli::X), (top, Pauli::X)]).unwrap());
    assert!((xx - 1.0).abs() < 1e-4, "X₀X₂₉: {xx}");
    for pair in [[top, 0], [top, top - 1]] {
        let sigma = state.local_state(&pair);
        for r in 0..4 {
            for c in 0..4 {
                assert!(
                    (sigma.at(r, c) - Complex::new(0.25, 0.0)).norm() < 1e-4,
                    "{pair:?} ({r}, {c}): {}",
                    sigma.at(r, c)
                );
            }
        }
    }
    assert!(matches!(
        gpu.state(n + 1),
        Err(Error::TooManyQubits { limit: 30, .. })
    ));
}

/// `RY(θ)` with `sin²(θ/2) = p`: on `|0⟩`, a qubit that reads 1 with probability `p`.
fn turn_to(p: f64) -> Matrix {
    quantum_sim::Gate::Ry(2.0 * p.sqrt().asin()).matrix()
}

#[test]
#[ignore = "needs a GPU: cargo test -p quantum-gpu -- --ignored"]
fn decisions_on_the_gpu_follow_their_draws_and_renormalise_the_state() {
    // A qubit that reads 1 with probability 0.3, on three qubits, whole and cut into chunks of
    // one qubit (so qubit 2 is global), the other two in an even superposition so every chunk
    // holds part of the state (each amplitude a half of the qubit's own). Each choice `decide`
    // makes, with draws on either side of its threshold, against the state and record worked out
    // by hand.
    let gpu = gpu();
    let n = 3;
    let readout = ReadoutError::new(0.1, 0.1).unwrap();
    let (gamma, other) = (0.5, 0.2);
    let damping = |g: f64| {
        let mut k0 = Matrix::identity(2);
        k0.set(1, 1, Complex::new((1.0 - g).sqrt(), 0.0));
        let mut k1 = Matrix::zeros(2);
        k1.set(0, 1, Complex::new(g.sqrt(), 0.0));
        [k0, k1]
    };
    let (first, second) = (damping(other), damping(gamma));
    // Twice the amplitude at `i`: the other qubits' superposition halves every amplitude.
    let at_index = |state: &GpuState, i: usize| state.download()[i] * 2.0;
    for chunk_qubits in [n, 1] {
        for q in [0, 2] {
            let one = 1 << q;
            let fresh = || {
                let state = gpu.state_in_chunks(n, chunk_qubits).unwrap();
                state.apply(&turn_to(0.3), &[q]);
                for other in (0..n).filter(|&o| o != q) {
                    state.apply(&quantum_sim::Gate::H.matrix(), &[other]);
                }
                state
            };
            // A measurement: 1 when u < 0.3, then recorded wrongly when v < 0.1; the kept
            // amplitude renormalised to 1.
            for (u, truth) in [(0.29, true), (0.31, false)] {
                for (v, wrong) in [(0.05, true), (0.5, false)] {
                    let state = fresh();
                    state.measure(q, 5, [u, v], Some(readout));
                    assert_eq!(state.record(), u64::from(truth ^ wrong) << 5, "{u}, {v}");
                    let kept = if truth { one } else { 0 };
                    assert!((at_index(&state, kept) - Complex::new(1.0, 0.0)).norm() < 1e-5);
                }
            }
            // A reset: |0⟩ either way, the record untouched.
            for u in [0.29, 0.31] {
                let state = fresh();
                state.reset(q, u);
                assert_eq!(state.record(), 0);
                assert!((at_index(&state, 0) - Complex::new(1.0, 0.0)).norm() < 1e-5);
            }
            // Damping by γ = 0.5, the second of two channels loaded: K₁ (decay) with weight
            // γ·0.3 = 0.15, so u above 0.85 decays to |0⟩, and below it K₀ leaves
            // (cos, √(1 − γ)·sin)/√0.85.
            let state = fresh();
            let at = state.load_operators(&[&first, &second]);
            assert_eq!(at, [(0, 2), (2, 2)]);
            state.apply_one_of(at[1], &[q], 0.86);
            assert!((at_index(&state, 0) - Complex::new(1.0, 0.0)).norm() < 1e-5);
            let state = fresh();
            state.load_operators(&[&first, &second]);
            state.apply_one_of(at[1], &[q], 0.84);
            let norm = 0.85f64.sqrt();
            let (c, s) = (0.7f64.sqrt() / norm, (0.5f64 * 0.3).sqrt() / norm);
            assert!((at_index(&state, 0) - Complex::new(c, 0.0)).norm() < 1e-5);
            assert!((at_index(&state, one) - Complex::new(s, 0.0)).norm() < 1e-5);
        }
    }
}
