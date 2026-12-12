//! Tests for `kernel.rs`: the in-place kernels agree with full matrices, on small states and on
//! states large enough to use threads, and the fixed-block sums do not depend on the thread count.

use super::*;
use crate::support::{
    full_operator, max_difference, random_amplitudes, random_unitary_one, random_unitary_two, rng,
    times,
};

#[test]
fn one_qubit_kernel_matches_the_full_operator_on_every_qubit() {
    let mut r = rng(1);
    for q in 0..4 {
        let m = random_unitary_one(&mut r);
        let v = random_amplitudes(&mut r, 4);
        let mut ours = v.clone();
        apply_one(&mut ours, q, &m);
        assert!(max_difference(&ours, &times(&full_operator(&m, &[q], 4), &v)) < 1e-14);
    }
}

#[test]
fn two_qubit_kernel_matches_the_full_operator_on_every_ordered_pair() {
    let mut r = rng(2);
    for a in 0..4 {
        for b in (0..4).filter(|&b| b != a) {
            let m = random_unitary_two(&mut r);
            let v = random_amplitudes(&mut r, 4);
            let mut ours = v.clone();
            apply_two(&mut ours, a, b, &m);
            let reference = times(&full_operator(&m, &[a, b], 4), &v);
            assert!(max_difference(&ours, &reference) < 1e-14, "qubits {a}, {b}");
        }
    }
}

/// A plain loop, no slices: the reference for states too large for a full matrix.
fn plain_two(v: &[Complex], a: usize, b: usize, m: &Matrix) -> Vec<Complex> {
    let mut out = v.to_vec();
    let (ma, mb) = (1usize << a, 1usize << b);
    for i in (0..v.len()).filter(|i| i & ma == 0 && i & mb == 0) {
        let idx = [i, i | mb, i | ma, i | ma | mb];
        for (x, &target) in idx.iter().enumerate() {
            out[target] = (0..4).map(|y| m.at(x, y) * v[idx[y]]).sum();
        }
    }
    out
}

#[test]
fn the_threaded_path_gives_the_same_amplitudes() {
    let mut r = rng(3);
    let n = PARALLEL_FROM_QUBITS + 1;
    let v = random_amplitudes(&mut r, n);
    let m2 = random_unitary_two(&mut r);
    for (a, b) in [(0, 1), (n - 1, n - 2), (2, n - 1), (n - 3, 0)] {
        let mut ours = v.clone();
        apply_two(&mut ours, a, b, &m2);
        assert!(
            max_difference(&ours, &plain_two(&v, a, b, &m2)) < 1e-14,
            "{a}, {b}"
        );
    }
    let m1 = random_unitary_one(&mut r);
    for q in [0, n / 2, n - 1] {
        let mut ours = v.clone();
        apply_one(&mut ours, q, &m1);
        // A one-qubit matrix is a two-qubit one with the identity on a spare qubit.
        let spare = if q == 0 { 1 } else { 0 };
        let padded = Matrix::identity(2).kron(&m1);
        assert!(max_difference(&ours, &plain_two(&v, spare, q, &padded)) < 1e-14);
    }
}

#[test]
fn the_local_state_matches_its_definition() {
    // Every qubit and every ordered pair of five: one-qubit and two-qubit cases are written
    // separately in the kernel, and the pair's order decides which bit is the more significant.
    let n = 5;
    let v = random_amplitudes(&mut rng(4), n);
    let singles = (0..n).map(|q| vec![q]);
    let pairs = (0..n).flat_map(|a| (0..n).filter(move |&b| b != a).map(move |b| vec![a, b]));
    for qubits in singles.chain(pairs) {
        let sigma = local_state(&v, &qubits);
        let value = |i: usize| qubits.iter().fold(0, |acc, &q| (acc << 1) | ((i >> q) & 1));
        let rest = |i: usize| qubits.iter().fold(i, |acc, &q| acc & !(1 << q));
        for x in 0..sigma.size() {
            for y in 0..sigma.size() {
                let mut expected = ZERO;
                for i in (0..1 << n).filter(|&i| value(i) == x) {
                    for j in (0..1 << n).filter(|&j| value(j) == y && rest(j) == rest(i)) {
                        expected += v[i] * v[j].conj();
                    }
                }
                assert!((sigma.at(x, y) - expected).norm() < 1e-15, "{qubits:?}");
            }
        }
    }
}

#[test]
fn fixed_block_sums_are_the_same_on_any_number_of_threads() {
    let v = random_amplitudes(&mut rng(5), PARALLEL_FROM_QUBITS + 2);
    let sum = || fixed_block_sum(v.len(), 0.0, |a, b| a + b, |k| v[k].re * (k as f64).sin());
    let on = |threads| {
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap()
            .install(sum)
    };
    assert_eq!(on(1).to_bits(), on(7).to_bits());
}

#[test]
fn with_zero_at_skips_the_bit() {
    let got: Vec<usize> = (0..5).map(|k| with_zero_at(k, 1)).collect();
    assert_eq!(got, vec![0, 1, 4, 5, 8]);
}
