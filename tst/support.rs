//! Helpers the unit tests share: seeded random states and unitaries, full `2ⁿ×2ⁿ` operators built
//! entry by entry, and a numerical integrator of the master equation.
//!
//! These are the independent references: none of them uses the kernels or the closed forms under
//! test. Compiled only for tests (`#[cfg(test)] mod support` in `lib.rs`).

use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

use crate::circuit::Gate;
use crate::linalg::{cis, Complex, Matrix, I};

/// A generator with a fixed seed, so a test's random inputs never change.
pub fn rng(seed: u64) -> ChaCha8Rng {
    ChaCha8Rng::seed_from_u64(seed)
}

/// A normalised random vector of `2ⁿ` amplitudes.
pub fn random_amplitudes(rng: &mut ChaCha8Rng, num_qubits: usize) -> Vec<Complex> {
    let v: Vec<Complex> = (0..1usize << num_qubits)
        .map(|_| Complex::new(rng.gen::<f64>() - 0.5, rng.gen::<f64>() - 0.5))
        .collect();
    let norm = v.iter().map(|z| z.norm_sqr()).sum::<f64>().sqrt();
    v.into_iter().map(|z| z / norm).collect()
}

/// A random single-qubit unitary: a rotation about a random axis by a random angle, times a random
/// global phase.
pub fn random_unitary_one(rng: &mut ChaCha8Rng) -> Matrix {
    let axis = [
        rng.gen::<f64>() - 0.5,
        rng.gen::<f64>() - 0.5,
        rng.gen::<f64>() - 0.5,
    ];
    let angle = rng.gen::<f64>() * std::f64::consts::TAU;
    let phase = cis(rng.gen::<f64>() * std::f64::consts::TAU);
    Gate::rotation(axis, angle).unwrap().matrix().scaled(phase)
}

/// A random entangling two-qubit unitary: random single-qubit layers around a `CNOT`.
pub fn random_unitary_two(rng: &mut ChaCha8Rng) -> Matrix {
    let mut layer = || random_unitary_one(rng).kron(&random_unitary_one(rng));
    let (a, b) = (layer(), layer());
    &(&a * &Gate::Cnot.matrix()) * &b
}

/// The full operator of `m` on `qubits` of an `n`-qubit register, entry by entry:
/// `⟨i|O|j⟩ = m[sub(i)][sub(j)]` when `i` and `j` agree on every other qubit, else zero, with
/// `sub(i)` the target qubits' bits of `i`, the first listed the most significant.
pub fn full_operator(m: &Matrix, qubits: &[usize], num_qubits: usize) -> Matrix {
    let size = 1usize << num_qubits;
    let targets: usize = qubits.iter().map(|q| 1usize << q).sum();
    let sub = |i: usize| qubits.iter().fold(0, |acc, &q| (acc << 1) | ((i >> q) & 1));
    let mut full = Matrix::zeros(size);
    for i in 0..size {
        for j in 0..size {
            if i & !targets == j & !targets {
                full.set(i, j, m.at(sub(i), sub(j)));
            }
        }
    }
    full
}

/// `M·v`.
pub fn times(m: &Matrix, v: &[Complex]) -> Vec<Complex> {
    (0..m.size())
        .map(|i| (0..m.size()).map(|j| m.at(i, j) * v[j]).sum())
        .collect()
}

/// `|v⟩⟨v|`.
pub fn outer(v: &[Complex]) -> Matrix {
    let mut m = Matrix::zeros(v.len());
    for (i, a) in v.iter().enumerate() {
        for (j, b) in v.iter().enumerate() {
            m.set(i, j, a * b.conj());
        }
    }
    m
}

/// `Σ KρK†` with full matrices.
pub fn apply_operators(operators: &[Matrix], rho: &Matrix) -> Matrix {
    operators.iter().fold(Matrix::zeros(rho.size()), |s, k| {
        &s + &(&(k * rho) * &k.adjoint())
    })
}

/// The largest difference between two vectors.
pub fn max_difference(a: &[Complex], b: &[Complex]) -> f64 {
    a.iter()
        .zip(b)
        .map(|(x, y)| (x - y).norm())
        .fold(0.0, f64::max)
}

/// `exp(A)` by its Taylor series, for small matrices of modest norm: the reference for matrices
/// derived in closed form from `exp(−iHt)`.
pub fn exp(a: &Matrix) -> Matrix {
    let mut sum = Matrix::identity(a.size());
    let mut term = Matrix::identity(a.size());
    for k in 1..60 {
        term = (&term * a).scaled(Complex::new(1.0 / k as f64, 0.0));
        sum = &sum + &term;
    }
    sum
}

/// Integrate the master equation `dρ/dt = −i[H, ρ] + Σ (LρL† − ½(L†Lρ + ρL†L))` (with `H` in
/// angular frequency, `ħ = 1`) over `seconds`, in `steps` classical fourth-order Runge–Kutta steps.
/// A numerical reference with no closed form in it.
pub fn integrate_master_equation(
    h: &Matrix,
    jumps: &[Matrix],
    rho: &Matrix,
    seconds: f64,
    steps: usize,
) -> Matrix {
    let minus_i = -I;
    let derivative = |r: &Matrix| -> Matrix {
        let commutator = &(h * r) + &(r * h).scaled(Complex::new(-1.0, 0.0));
        let mut d = commutator.scaled(minus_i);
        for l in jumps {
            let ld = l.adjoint();
            let ldl = &ld * l;
            let jump = &(l * r) * &ld;
            let anti = (&(&ldl * r) + &(r * &ldl)).scaled(Complex::new(-0.5, 0.0));
            d = &(&d + &jump) + &anti;
        }
        d
    };
    let dt = seconds / steps as f64;
    let step = |r: &Matrix, d: &Matrix, f: f64| r + &d.scaled(Complex::new(f * dt, 0.0));
    let mut r = rho.clone();
    for _ in 0..steps {
        let k1 = derivative(&r);
        let k2 = derivative(&step(&r, &k1, 0.5));
        let k3 = derivative(&step(&r, &k2, 0.5));
        let k4 = derivative(&step(&r, &k3, 1.0));
        let sum = &(&k1 + &k2.scaled(Complex::new(2.0, 0.0)))
            + &(&k3.scaled(Complex::new(2.0, 0.0)) + &k4);
        r = &r + &sum.scaled(Complex::new(dt / 6.0, 0.0));
    }
    r
}

/// A random unitary of any size with no structure: random complex entries made orthonormal
/// column by column (Gram–Schmidt: subtract from each column its projections on the ones before,
/// then scale it to length 1).
pub fn random_unitary(rng: &mut ChaCha8Rng, size: usize) -> Matrix {
    let mut columns: Vec<Vec<Complex>> = Vec::new();
    for _ in 0..size {
        let mut v: Vec<Complex> = (0..size)
            .map(|_| Complex::new(rng.gen::<f64>() - 0.5, rng.gen::<f64>() - 0.5))
            .collect();
        for u in &columns {
            let overlap: Complex = u.iter().zip(&v).map(|(a, b)| a.conj() * b).sum();
            for (x, y) in v.iter_mut().zip(u) {
                *x -= overlap * y;
            }
        }
        let norm = v.iter().map(|z| z.norm_sqr()).sum::<f64>().sqrt();
        columns.push(v.into_iter().map(|z| z / norm).collect());
    }
    let mut m = Matrix::zeros(size);
    for (c, column) in columns.iter().enumerate() {
        for (r, z) in column.iter().enumerate() {
            m.set(r, c, *z);
        }
    }
    m
}
