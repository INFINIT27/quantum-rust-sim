//! Tests for `fidelity.rs`: the average fidelity against the average over random states, the
//! Pauli twirl keeping it, and coherent errors adding up faster than their twirl.

use rand::Rng;
use rand_chacha::ChaCha8Rng;

use super::*;
use crate::circuit::Gate;
use crate::linalg::{Complex, Matrix, Pauli};
use crate::noise::Relaxation;
use crate::support::{apply_operators, outer, random_unitary_one, random_unitary_two, rng, times};

/// How many standard errors a sampled average may be from the formula: below one in a million,
/// and the seeds are fixed.
const SIGMAS: f64 = 5.0;

/// A pure state drawn uniformly, with no direction preferred: `d` independent complex Gaussians,
/// normalised. A unitary maps independent standard Gaussians to independent standard Gaussians
/// (their joint density depends only on `Σ|zᵢ|²`, which a unitary keeps), so the direction is
/// uniform. Each Gaussian comes from two uniform draws by the Box–Muller transform.
fn uniform_state(rng: &mut ChaCha8Rng, d: usize) -> Vec<Complex> {
    let mut gaussian = || {
        let (u, v): (f64, f64) = (1.0 - rng.gen::<f64>(), rng.gen::<f64>());
        (-2.0 * u.ln()).sqrt() * (std::f64::consts::TAU * v).cos()
    };
    let z: Vec<Complex> = (0..d)
        .map(|_| Complex::new(gaussian(), gaussian()))
        .collect();
    let norm = z.iter().map(|x| x.norm_sqr()).sum::<f64>().sqrt();
    z.into_iter().map(|x| x / norm).collect()
}

/// `Σₖ |⟨ψ|Kₖ|ψ⟩|²`: the probability that `ψ` survives the channel, the quantity averaged.
fn survival(operators: &[Matrix], psi: &[Complex]) -> f64 {
    operators
        .iter()
        .map(|k| {
            let kpsi = times(k, psi);
            psi.iter()
                .zip(&kpsi)
                .map(|(a, b)| a.conj() * b)
                .sum::<Complex>()
                .norm_sqr()
        })
        .sum()
}

/// The total weight a mixture gives the unitary `u`.
fn weight_of(channel: &Channel, u: &Matrix) -> f64 {
    match channel.form() {
        crate::noise::Form::Mixture {
            weights, unitaries, ..
        } => weights
            .iter()
            .zip(unitaries)
            .filter(|(_, x)| x.distance(u) < 1e-12)
            .map(|(w, _)| w)
            .sum(),
        crate::noise::Form::Kraus(_) => panic!("a twirl is a mixture"),
    }
}

#[test]
fn the_average_fidelity_is_the_average_over_uniformly_random_states() {
    let mut r = rng(31);
    let channels = [
        Relaxation::new(30e-6, 20e-6, 0.05)
            .unwrap()
            .over(10e-6)
            .unwrap(),
        Channel::depolarizing(2, 0.3).unwrap(),
        Channel::unitary(random_unitary_one(&mut r)).unwrap(),
        Channel::unitary(random_unitary_two(&mut r)).unwrap(),
        Channel::zz_coupling(2.0 * std::f64::consts::PI * 1e6, 150e-9).unwrap(),
    ];
    let samples = 20_000;
    for channel in &channels {
        let operators = channel.operators();
        let d = operators[0].size();
        let values: Vec<f64> = (0..samples)
            .map(|_| survival(&operators, &uniform_state(&mut r, d)))
            .collect();
        let n = samples as f64;
        let mean = values.iter().sum::<f64>() / n;
        let variance = values.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1.0);
        let error = (variance / n).sqrt();
        // Plus rounding: depolarizing noise treats every state alike, so its spread is zero.
        let formula = average_fidelity(channel);
        assert!(
            (mean - formula).abs() <= SIGMAS * error + 1e-12,
            "{d} levels: sampled {mean} ± {error}, formula {formula}"
        );
    }
}

#[test]
fn depolarizing_noise_has_the_infidelity_it_was_converted_from() {
    // The same 1 − p(d − 1)/d that `noise/device.rs` derives from the depolarizing map itself.
    for (qubits, d) in [(1, 2.0), (2, 4.0)] {
        for p in [0.0, 0.01, 0.4, 1.0] {
            let f = average_fidelity(&Channel::depolarizing(qubits, p).unwrap());
            assert!((f - (1.0 - p * (d - 1.0) / d)).abs() < 1e-14);
        }
    }
}

#[test]
fn twirling_a_rotation_gives_a_phase_flip_with_the_same_average_fidelity() {
    // Rz(θ) = cos(θ/2)·I − i·sin(θ/2)·Z twirls to Z with probability sin²(θ/2); the coupling
    // exp(−i(ζt/4)·Z⊗Z) twirls to Z⊗Z with probability sin²(ζt/4). The twirl keeps F̄.
    let theta = 0.3;
    let rotation = Channel::unitary(Gate::Rz(theta).matrix()).unwrap();
    let twirled = pauli_twirl(&rotation);
    let p = (theta / 2.0).sin().powi(2);
    assert!((weight_of(&twirled, &Pauli::Z.matrix()) - p).abs() < 1e-14);
    assert!((weight_of(&twirled, &Pauli::I.matrix()) - (1.0 - p)).abs() < 1e-14);
    assert!((average_fidelity(&twirled) - average_fidelity(&rotation)).abs() < 1e-14);

    let (zeta, t) = (2.0 * std::f64::consts::PI * 200e3, 1e-6);
    let coupling = Channel::zz_coupling(zeta, t).unwrap();
    let twirled = pauli_twirl(&coupling);
    let zz = Pauli::Z.matrix().kron(&Pauli::Z.matrix());
    assert!((weight_of(&twirled, &zz) - (zeta * t / 4.0).sin().powi(2)).abs() < 1e-14);
    assert!((average_fidelity(&twirled) - average_fidelity(&coupling)).abs() < 1e-14);

    // Any channel, relaxation included: the twirl keeps F̄, and Pauli noise is its own twirl.
    let relax = Relaxation::new(30e-6, 20e-6, 0.05)
        .unwrap()
        .over(10e-6)
        .unwrap();
    assert!((average_fidelity(&pauli_twirl(&relax)) - average_fidelity(&relax)).abs() < 1e-14);
    let pauli = Channel::pauli(0.01, 0.02, 0.03).unwrap();
    let again = pauli_twirl(&pauli);
    for (u, w) in Pauli::ALL.iter().zip([0.94, 0.01, 0.02, 0.03]) {
        assert!((weight_of(&again, &u.matrix()) - w).abs() < 1e-14);
    }
}

#[test]
fn coherent_errors_add_in_amplitude_and_twirled_ones_in_probability() {
    // The same small rotation N times, against its twirl N times. Coherent: Rz(Nθ), infidelity
    // (2/3)·sin²(Nθ/2), growing as N². Twirled: a flip probability (1 − (1 − 2p)^N)/2 with
    // p = sin²(θ/2), infidelity (2/3) of it, growing as N. They start equal and the ratio grows
    // about as N.
    let theta = 0.02;
    let step = Channel::unitary(Gate::Rz(theta).matrix()).unwrap();
    let twirled_step = pauli_twirl(&step);
    let p = (theta / 2.0).sin().powi(2);
    let (mut coherent, mut twirled) = (step.clone(), twirled_step.clone());
    for n in 1..=10 {
        if n > 1 {
            coherent = coherent.then(&step).unwrap();
            twirled = twirled.then(&twirled_step).unwrap();
        }
        let ic = 1.0 - average_fidelity(&coherent);
        let it = 1.0 - average_fidelity(&twirled);
        let nf = n as f64;
        assert!((ic - 2.0 / 3.0 * (nf * theta / 2.0).sin().powi(2)).abs() < 1e-14);
        assert!((it - 2.0 / 3.0 * (1.0 - (1.0 - 2.0 * p).powi(n)) / 2.0).abs() < 1e-14);
        assert!(
            (ic / it / nf - 1.0).abs() < 0.01,
            "N = {n}: ratio {}",
            ic / it
        );
    }
}

#[test]
fn one_channel_then_another_is_the_second_applied_to_the_first() {
    let mut r = rng(32);
    let rho = outer(&crate::support::random_amplitudes(&mut r, 1));
    let a = Relaxation::new(30e-6, 20e-6, 0.05)
        .unwrap()
        .over(10e-6)
        .unwrap();
    let b = Channel::unitary(random_unitary_one(&mut r)).unwrap();
    let c = Channel::pauli(0.1, 0.0, 0.2).unwrap();
    for (first, second) in [(&a, &b), (&b, &c), (&c, &b), (&c, &a)] {
        let both = first.then(second).unwrap();
        assert!(both.preserves_probability(1e-12));
        let expected = apply_operators(
            &second.operators(),
            &apply_operators(&first.operators(), &rho),
        );
        assert!(apply_operators(&both.operators(), &rho).distance(&expected) < 1e-14);
    }
    // Two mixtures stay a mixture.
    assert!(matches!(
        b.then(&c).unwrap().form(),
        crate::noise::Form::Mixture { .. }
    ));
    assert!(a.then(&Channel::depolarizing(2, 0.1).unwrap()).is_err());
}

#[test]
fn the_weight_on_doing_nothing_fixes_the_average_fidelity() {
    // Depolarizing noise replaces the state with probability p, and I is one of the d² Paulis it
    // averages over: no error with probability 1 − p(1 − 1/d²).
    for (qubits, p) in [(1, 0.03), (2, 0.05)] {
        let channel = Channel::depolarizing(qubits, p).unwrap();
        let d = (1usize << qubits) as f64;
        let w = error_free_probability(&channel);
        assert!((w - (1.0 - p * (1.0 - 1.0 / (d * d)))).abs() < 1e-14);
        assert!((average_fidelity(&channel) - (d * w + 1.0) / (d + 1.0)).abs() < 1e-14);
    }
    // A turn by θ twirls to a phase flip with probability sin²(θ/2): no error cos²(θ/2).
    let theta = 0.3;
    let turn = Channel::unitary(Gate::Rz(theta).matrix()).unwrap();
    assert!((error_free_probability(&turn) - (theta / 2.0).cos().powi(2)).abs() < 1e-14);
}

#[test]
fn a_run_with_no_error_is_a_product_and_is_a_little_below_the_right_answer() {
    use crate::circuit::Circuit;
    use crate::engine::{Engine, Exact};
    use crate::noise::{NoiseModel, ReadoutError};
    // X, then a bit flip of probability p after each of n further X gates, then a misreading
    // measurement: n + 1 independent chances of error.
    // The readout errs the same way from 0 and from 1, so its averaged factor is exact here.
    let (p, n, f0, f1) = (0.02, 7, 0.02, 0.02);
    let mut model = NoiseModel::none();
    model
        .after_gate(crate::circuit::GateKind::X, Channel::bit_flip(p).unwrap())
        .unwrap()
        .readout(0, ReadoutError::new(f0, f1).unwrap());
    let mut c = Circuit::new(1, 1);
    for _ in 0..n {
        c.x(0).unwrap();
    }
    c.measure(0, 0).unwrap();
    let program = model.compile(&c).unwrap();
    let predicted = no_error_probability(&program);
    assert!((predicted - (1.0 - p).powi(n) * (1.0 - (f0 + f1) / 2.0)).abs() < 1e-14);
    // The right answer (n odd: 1) is read when the flips come in even numbers and the readout is
    // right, or in odd numbers and it is wrong: more often than no error at all, but only by
    // second-order terms (two flips cancelling).
    let right = Exact.outcomes(&program).unwrap().probability(1);
    let even = (1.0 + (1.0 - 2.0 * p).powi(n)) / 2.0;
    assert!((right - (even * (1.0 - f1) + (1.0 - even) * f0)).abs() < 1e-12);
    assert!(right > predicted);
    assert!(right - predicted < 0.01);
    // A second qubit that nothing touches may idle and relax as it likes: it changes nothing.
    let mut wide = Circuit::new(2, 1);
    for instruction in c.instructions() {
        wide.add(instruction.clone()).unwrap();
    }
    let mut program = model.compile(&wide).unwrap();
    program.ops.push(crate::noise::Op::Noise {
        channel: Channel::depolarizing(1, 0.5).unwrap(),
        qubits: vec![1],
    });
    assert!((no_error_probability(&program) - predicted).abs() < 1e-14);
}
