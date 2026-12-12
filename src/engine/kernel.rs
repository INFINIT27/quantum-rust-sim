//! The inner loops: a 2×2 or 4×4 matrix applied to chosen qubits of a `2ⁿ`-long vector, and sums
//! over such a vector.
//!
//! Both engines are built on these. A pure state of `n` qubits is a vector of `2ⁿ` amplitudes; a
//! density matrix of `n` qubits is a vector of `4ⁿ` entries, which `density.rs` treats as a state
//! of `2n` qubits.
//!
//! # Applying a matrix
//!
//! A matrix on qubit `q` mixes each pair of amplitudes whose indices differ only in bit `q`. Cut
//! the vector into runs of `2^(q+1)`; in each run, the first half has bit `q` clear and the second
//! half has it set, and the pairs are entries at the same offset in the two halves. A matrix on two
//! qubits cuts twice, by the higher bit and then the lower, giving four matching slices. Taking the
//! slices with `split_at_mut` keeps the code safe and lets separate threads own separate slices.
//!
//! # Sums that do not depend on the thread count
//!
//! Floating-point addition is not associative, so a parallel sum normally depends on how the work
//! was divided, which depends on the number of threads. [`fixed_block_sum`] always divides the
//! terms into the same blocks of `BLOCK`, adds each block in order, then adds the block totals in
//! order. The result is the same on one thread or many, and whether or not the vector is large
//! enough to use threads at all. The trajectory engine's random choices depend on such sums, and a
//! run must depend only on its seed.

use rayon::prelude::*;

use crate::engine::constants::{BLOCK, PARALLEL_FROM_QUBITS};
use crate::linalg::{Complex, Matrix, ZERO};

/// Whether a vector of this length is worth splitting between threads.
fn worth_threads(len: usize) -> bool {
    len >= 1 << PARALLEL_FROM_QUBITS
}

/// Apply the 2×2 `m` to qubit `q` of `v`.
pub fn apply_one(v: &mut [Complex], q: usize, m: &Matrix) {
    let [m00, m01, m10, m11] = [m.at(0, 0), m.at(0, 1), m.at(1, 0), m.at(1, 1)];
    let half = 1usize << q;
    let pair = move |a: &mut Complex, b: &mut Complex| {
        let (x, y) = (*a, *b);
        *a = m00 * x + m01 * y;
        *b = m10 * x + m11 * y;
    };
    let threads = worth_threads(v.len());
    let run = move |run: &mut [Complex]| {
        let (low, high) = run.split_at_mut(half);
        if threads && half >= BLOCK {
            low.par_iter_mut()
                .zip(high.par_iter_mut())
                .with_min_len(BLOCK)
                .for_each(|(a, b)| pair(a, b));
        } else {
            low.iter_mut()
                .zip(high.iter_mut())
                .for_each(|(a, b)| pair(a, b));
        }
    };
    if threads {
        v.par_chunks_mut(2 * half)
            .with_min_len((BLOCK / (2 * half)).max(1))
            .for_each(run);
    } else {
        v.chunks_mut(2 * half).for_each(run);
    }
}

/// Apply the 4×4 `m` to qubits `a` and `b` of `v`, `a` being the more significant bit of the
/// matrix's index.
pub fn apply_two(v: &mut [Complex], a: usize, b: usize, m: &Matrix) {
    let (hi, lo) = if a > b { (a, b) } else { (b, a) };
    // The matrix with its rows and columns in (bit hi, bit lo) order, index 2·h + l.
    let from_hl = |x: usize| {
        let (h, l) = (x >> 1, x & 1);
        if a == hi {
            2 * h + l
        } else {
            2 * l + h
        }
    };
    let mut p = [[ZERO; 4]; 4];
    for (x, row) in p.iter_mut().enumerate() {
        for (y, entry) in row.iter_mut().enumerate() {
            *entry = m.at(from_hl(x), from_hl(y));
        }
    }
    let quad = move |s: [&mut Complex; 4]| {
        let x = [*s[0], *s[1], *s[2], *s[3]];
        for (r, out) in s.into_iter().enumerate() {
            *out = p[r][0] * x[0] + p[r][1] * x[1] + p[r][2] * x[2] + p[r][3] * x[3];
        }
    };
    let (half_hi, half_lo) = (1usize << hi, 1usize << lo);
    // Two runs of the low bit, one from each half of a run of the high bit: slices (h, l).
    let pair_of_runs = move |(r0, r1): (&mut [Complex], &mut [Complex])| {
        let (s00, s01) = r0.split_at_mut(half_lo);
        let (s10, s11) = r1.split_at_mut(half_lo);
        for i in 0..half_lo {
            quad([&mut s00[i], &mut s01[i], &mut s10[i], &mut s11[i]]);
        }
    };
    let threads = worth_threads(v.len());
    let run = move |run: &mut [Complex]| {
        let (h0, h1) = run.split_at_mut(half_hi);
        if threads {
            h0.par_chunks_mut(2 * half_lo)
                .zip(h1.par_chunks_mut(2 * half_lo))
                .with_min_len((BLOCK / (2 * half_lo)).max(1))
                .for_each(pair_of_runs);
        } else {
            h0.chunks_mut(2 * half_lo)
                .zip(h1.chunks_mut(2 * half_lo))
                .for_each(pair_of_runs);
        }
    };
    if threads {
        v.par_chunks_mut(2 * half_hi).for_each(run);
    } else {
        v.chunks_mut(2 * half_hi).for_each(run);
    }
}

/// Apply `m` (2×2 or 4×4) to `qubits` (one or two) of `v`.
pub fn apply(v: &mut [Complex], qubits: &[usize], m: &Matrix) {
    match *qubits {
        [q] => apply_one(v, q, m),
        [a, b] => apply_two(v, a, b, m),
        _ => unreachable!("every operation acts on one or two qubits, checked when built"),
    }
}

/// `term(0) + term(1) + … + term(count − 1)`, added in fixed blocks so the result does not depend
/// on the thread count. See the module documentation.
pub fn fixed_block_sum<T, F, A>(count: usize, zero: T, add: A, term: F) -> T
where
    T: Copy + Send + Sync,
    F: Fn(usize) -> T + Sync,
    A: Fn(T, T) -> T + Sync,
{
    let block_total = |b: usize| {
        let end = ((b + 1) * BLOCK).min(count);
        (b * BLOCK..end).fold(zero, |s, k| add(s, term(k)))
    };
    let blocks = count.div_ceil(BLOCK);
    let totals: Vec<T> = if worth_threads(count) {
        (0..blocks).into_par_iter().map(block_total).collect()
    } else {
        (0..blocks).map(block_total).collect()
    };
    totals.into_iter().fold(zero, &add)
}

/// The `k`-th index whose bit `bit` is clear: `k` with a zero inserted at `bit`.
pub fn with_zero_at(k: usize, bit: usize) -> usize {
    ((k >> bit) << (bit + 1)) | (k & ((1 << bit) - 1))
}

/// The state of one or two `qubits` alone, from the pure state `v`: the 2×2 or 4×4 matrix
/// `σ[x][y] = Σ_rest v(x, rest)·v(y, rest)*`, where `x` and `y` run over the values of the chosen
/// qubits (the first listed the more significant bit) and `rest` over those of all others.
///
/// # Why it is written twice
///
/// The trajectory engine calls this before every measurement and every state-dependent noise step,
/// so it is one of the two passes over the state that dominate a run (the other being
/// [`apply`]). A version general over the number of qubits has to work out, for each term, which
/// indices belong to it, and carries a 16-entry sum even for one qubit. Written for one qubit and
/// for two, each term reads its two or four amplitudes at fixed offsets from a base index, and
/// adds up only what it needs.
///
/// `σ` is Hermitian (`σ[y][x] = σ[x][y]*`, from swapping `x` and `y` in the sum), so only the
/// diagonal and the entries above it are summed: 3 numbers of 4 for one qubit, 10 of 16 for two.
/// The diagonal entries `Σ|v|²` are real, so they are summed as real numbers.
pub fn local_state(v: &[Complex], qubits: &[usize]) -> Matrix {
    match *qubits {
        [q] => local_state_one(v, q),
        [a, b] => local_state_two(v, a, b),
        _ => unreachable!("every operation acts on one or two qubits, checked when built"),
    }
}

/// [`local_state`] for one qubit `q`: with `v0 = v(base)` and `v1 = v(base + 2^q)` over every base
/// whose bit `q` is clear, `σ = [[Σ|v0|², Σ v0·v1*], [·, Σ|v1|²]]`.
fn local_state_one(v: &[Complex], q: usize) -> Matrix {
    let mask = 1usize << q;
    // (Σ|v0|², Σ|v1|², Σ v0·v1*)
    let (p0, p1, c) = fixed_block_sum(
        v.len() >> 1,
        (0.0, 0.0, ZERO),
        |s, t| (s.0 + t.0, s.1 + t.1, s.2 + t.2),
        |k| {
            let base = with_zero_at(k, q);
            let (v0, v1) = (v[base], v[base | mask]);
            (v0.norm_sqr(), v1.norm_sqr(), v0 * v1.conj())
        },
    );
    let mut m = Matrix::zeros(2);
    m.set(0, 0, Complex::new(p0, 0.0));
    m.set(1, 1, Complex::new(p1, 0.0));
    m.set(0, 1, c);
    m.set(1, 0, c.conj());
    m
}

/// [`local_state`] for two qubits, `a` the more significant bit of `x` and `y`: the four
/// amplitudes of each base sit at `base`, `base + 2^b`, `base + 2^a` and `base + 2^a + 2^b`, which
/// are `x = 0, 1, 2, 3`.
fn local_state_two(v: &[Complex], a: usize, b: usize) -> Matrix {
    let (lo, hi) = if a < b { (a, b) } else { (b, a) };
    let offsets = [0, 1usize << b, 1usize << a, (1usize << a) | (1usize << b)];
    // The upper triangle, row by row: (0,0) (0,1) (0,2) (0,3) (1,1) (1,2) (1,3) (2,2) (2,3) (3,3).
    const PAIRS: [(usize, usize); 10] = [
        (0, 0),
        (0, 1),
        (0, 2),
        (0, 3),
        (1, 1),
        (1, 2),
        (1, 3),
        (2, 2),
        (2, 3),
        (3, 3),
    ];
    let totals = fixed_block_sum(
        v.len() >> 2,
        [ZERO; 10],
        |mut s, t| {
            for (x, y) in s.iter_mut().zip(t) {
                *x += y;
            }
            s
        },
        |k| {
            // Insert the zero at the lower bit first, so the higher bit's position is unchanged.
            let base = with_zero_at(with_zero_at(k, lo), hi);
            let w = offsets.map(|o| v[base | o]);
            PAIRS.map(|(x, y)| w[x] * w[y].conj())
        },
    );
    let mut m = Matrix::zeros(4);
    for ((x, y), total) in PAIRS.into_iter().zip(totals) {
        m.set(x, y, total);
        m.set(y, x, total.conj());
    }
    m
}

/// Multiply every entry of `v` by `s`.
pub fn scale(v: &mut [Complex], s: f64) {
    if worth_threads(v.len()) {
        v.par_iter_mut().with_min_len(BLOCK).for_each(|z| *z *= s);
    } else {
        v.iter_mut().for_each(|z| *z *= s);
    }
}

#[cfg(test)]
#[path = "../../tst/engine/kernel_tests.rs"]
mod tests;
