//! Any two-qubit gate as one-qubit turns around a core of three numbers, and that core from at
//! most three `CNOT`s.
//!
//! # The idea
//!
//! A one-qubit turn on either qubit cannot entangle them, and a chip makes those cheaply. So what
//! makes a two-qubit gate costly is only how it entangles, and that turns out to be three numbers.
//! Every two-qubit unitary is
//!
//! ```text
//! U = e^(iφ)·(A₁ ⊗ B₁)·N(a, b, c)·(A₂ ⊗ B₂),      N(a, b, c) = exp(i(a·X⊗X + b·Y⊗Y + c·Z⊗Z))
//! ```
//!
//! with `A`, `B` one-qubit gates (applied first `A₂ ⊗ B₂`, last `A₁ ⊗ B₁`). Two gates with the
//! same `(a, b, c)` differ only by one-qubit turns, so they cost the same entangling gates, and
//! three `CNOT`s make any core. This is also called the KAK or Cartan decomposition. Below:
//! why the core is diagonal in the Bell states; a basis in which one-qubit gates are real; how
//! that finds `U`'s parts; and the core from `CNOT`s, with fewer for special cores.
//!
//! # The core is diagonal in the Bell states
//!
//! `X⊗X`, `Y⊗Y` and `Z⊗Z` commute: two different Paulis anticommute, and here they meet on both
//! qubits, so the two signs cancel. So `N` is the product of `exp(ia·X⊗X)`, `exp(ib·Y⊗Y)` and
//! `exp(ic·Z⊗Z)`, each `cos x·I + i·sin x·P⊗P` (as `(P⊗P)² = I`), and they share eigenvectors:
//! the Bell states. With `X|0⟩ = |1⟩`, `Y|0⟩ = i|1⟩`, `Y|1⟩ = −i|0⟩`, `Z|1⟩ = −|1⟩`:
//!
//! ```text
//!              X⊗X   Y⊗Y   Z⊗Z    N's phase
//! |00⟩ + |11⟩   +1    −1    +1     a − b + c
//! |00⟩ − |11⟩   −1    +1    +1    −a + b + c
//! |01⟩ + |10⟩   +1    +1    −1     a + b − c
//! |01⟩ − |10⟩   −1    −1    −1    −a − b − c
//! ```
//!
//! # A basis where one-qubit gates are real rotations
//!
//! The *magic basis* is the Bell states with chosen phases:
//!
//! ```text
//! Φ₁ = (|00⟩ + |11⟩)/√2    Φ₂ = i(|00⟩ − |11⟩)/√2    Φ₃ = i(|01⟩ + |10⟩)/√2    Φ₄ = (|01⟩ − |10⟩)/√2
//! ```
//!
//! and `M` the matrix with these as columns. `N` is diagonal in it (phases above, in that order).
//!
//! **Why `M†(A⊗B)M` is real** for `A, B` of determinant 1. Such a gate is
//! `A = [[α, −β̄], [β, ᾱ]]`, and multiplying out gives `Y·Ā·Y = A`: conjugating `A` and
//! sandwiching it in `Y`s gives it back. Define the map `T(v) = −(Y⊗Y)·v̄` on two-qubit states.
//! Then `T((A⊗B)v) = −(Y⊗Y)(Ā⊗B̄)v̄ = (YĀY ⊗ YB̄Y)·(−(Y⊗Y)v̄) = (A⊗B)·T(v)`, using `Y² = I`.
//! Each `Φₖ` is fixed by `T` (with `Y⊗Y|00⟩ = −|11⟩`, `Y⊗Y|01⟩ = |10⟩`, check each: the `i`s
//! and the minus sign are what the phases above are chosen for). So in coordinates on the `Φₖ`,
//! `T` is plain complex conjugation, and `A⊗B` commuting with it means its matrix `Q` there obeys
//! `Q·c̄ = conj(Q·c)` for every `c`: `Q` is real. Real and unitary is orthogonal, and its
//! determinant is `det(A)²·det(B)² = 1`. So local gates are rotations of four-dimensional space,
//! `SO(4)`.
//!
//! **And every rotation is a local gate.** Pairs `(A, B)` form a 6-dimensional group, `SO(4)` is
//! 6-dimensional too (one angle per pair of axes, `4·3/2`), and only `(±I, ±I)` map to the
//! identity. So the image is a 6-dimensional piece of `SO(4)` that is a group, and `SO(4)` is
//! connected: the image is all of it. A local gate is read back by `tensor_factors`.
//!
//! # Finding `U`'s parts
//!
//! In the magic basis, `U_B = M†UM` should be `K₁·D·K₂`, with `K₁, K₂` real rotations and `D`
//! diagonal. Since `K₁ᵀK₁ = I`, the product
//!
//! ```text
//! P = U_Bᵀ·U_B = K₂ᵀ·D²·K₂
//! ```
//!
//! does not depend on `K₁`. `P` is symmetric (`Pᵀ = P`) and unitary, so its real and imaginary
//! parts `R` and `J` are real symmetric, and they commute: `P̄·P = I` (as `P̄ = P†` for symmetric
//! `P`) reads `(R − iJ)(R + iJ) = R² + J² + i(RJ − JR) = I`, whose imaginary part is
//! `RJ − JR = 0`. So one real rotation `O` diagonalises both (`linalg::diagonalize_together`),
//! and `OᵀPO = D²`: `K₂ = Oᵀ`, made a rotation (determinant `+1`) by negating a column if needed.
//!
//! Then `D` takes a square root of each diagonal entry, and `K₁ = U_B·K₂ᵀ·D⁻¹`. It is orthogonal
//! (`K₁ᵀK₁ = D⁻¹K₂·P·K₂ᵀD⁻¹ = D⁻¹D²D⁻¹ = I`) and unitary; a unitary with `K₁ᵀ = K₁⁻¹ = K₁†` has
//! `K̄₁ = K₁`, so it is real. If its determinant is `−1`, negating one root of `D` flips it.
//!
//! Finally `D`'s phases `θₖ` must be `g + ` the core's four phases, for a global phase `g`. Four
//! equations, four unknowns: the core's phases add to zero, so `g = Σθ/4`, and adding pairs of
//! rows of the table,
//!
//! ```text
//! a = (θ₁ + θ₃ − θ₂ − θ₄)/4,    b = (θ₂ + θ₃ − θ₁ − θ₄)/4,    c = (θ₁ + θ₂ − θ₃ − θ₄)/4.
//! ```
//!
//! # The core from three `CNOT`s
//!
//! A `CNOT` (control first) moves Paulis about when it is on both sides, `C·P·C`: `X` on the
//! control becomes `X⊗X`, `Z` on the target becomes `Z⊗Z`, and `Z` on the control and `X` on the
//! target are left alone (each line: the gate's action on basis states). Since `Y = iXZ`:
//!
//! ```text
//! C·(X⊗X)·C = X⊗I,     C·(Z⊗Z)·C = I⊗Z,     C·(Y⊗Y)·C = (Y·Z)⊗(X·Y) = (iX)⊗(iZ) = −X⊗Z.
//! ```
//!
//! So `C·N·C = exp(ia·X⊗I)·exp(ic·I⊗Z)·exp(−ib·X⊗Z)`: two one-qubit turns, and one two-qubit
//! term left. A `CZ` on both sides turns `X⊗I` into `X⊗Z` (it puts a `Z` on the other qubit when
//! this one flips), so `exp(−ib·X⊗Z) = CZ·exp(−ib·X⊗I)·CZ`, and
//!
//! ```text
//! N = C · CZ · exp(−ib·X⊗I) · CZ · (exp(ia·X) ⊗ exp(ic·Z)) · C.
//! ```
//!
//! That is four, but the two on the left merge: `C·CZ = |0⟩⟨0|⊗I + |1⟩⟨1|⊗XZ`, and `XZ = −iY`,
//! so `C·CZ = (S†⊗I)·CY`, a controlled `Y` with a phase on the control. A controlled `Y` is one
//! `CNOT` (`S·X·S† = Y`, so `CY = (I⊗S)·C·(I⊗S†)`). Three in all. In circuit order, with
//! `exp(ix·X) = Rx(−2x)` and `exp(ix·Z) = Rz(−2x)`:
//!
//! ```text
//! CNOT · Rx(−2a) ⊗ Rz(−2c) · CZ · Rx(2b) ⊗ S† · CNOT · S† ⊗ S
//! ```
//!
//! # Fewer for special cores
//!
//! One-qubit turns change the coordinates without cost:
//!
//! - **By `π/2`:** `exp(i(π/2)·P⊗P) = i·P⊗P`, one-qubit Paulis, so each coordinate can be taken
//!   into `[−π/4, π/4]`, the rest moved into the one-qubit turns.
//! - **In any order:** `(S⊗S)` around `N` exchanges `a` and `b` (`S·X·S† = Y`, `S·Y·S† = −X`), and
//!   `(H⊗H)` exchanges `a` and `c` (`H·X·H = Z`, `H·Y·H = −Y`). These two make every order.
//!
//! Sorted so that `|b| ≤ |a| ≤ |c|`:
//!
//! - **`b = 0`:** the `CZ`s above are not needed: `N = C·(exp(ia·X) ⊗ exp(ic·Z))·C`, two.
//! - **`a = b = 0`, `c = ±π/4`:** `exp(±i(π/4)·Z⊗Z)` is a `CZ` up to turns about Z: `CZ` is
//!   `e^(iπ·xy)`, and `4xy = 1 − z₀ − z₁ + z₀z₁` for `z = 1 − 2x`. One.
//! - **All zero:** no entangling gate; the gate is a product of one-qubit gates.
//!
//! This is the most any gate needs: a gate that makes `b ≠ 0` takes three, as it is known two
//! `CNOT`s cannot do it (that part is not derived here; the tests show each count is reached).

use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2, FRAC_PI_4};

use crate::circuit::Gate;
use crate::constants::UNITARY_TOLERANCE;
use crate::error::Error;
use crate::linalg::{diagonalize_together, Complex, Matrix, ONE, ZERO};
use crate::transpile::constants::{CORE_ZERO_TOLERANCE_RAD, EIGENVALUE_TIE};

/// A gate on its qubits.
type Placed = (Gate, Vec<usize>);

/// A two-qubit gate's parts: `U = e^(iφ)·(last[0] ⊗ last[1])·N(a, b, c)·(first[0] ⊗ first[1])`.
/// See the module documentation.
#[derive(Clone, Debug)]
pub struct Parts {
    /// The one-qubit gates applied first, on the first qubit and on the second.
    pub first: [Matrix; 2],
    /// The core's coordinates `(a, b, c)`.
    pub core: [f64; 3],
    /// The one-qubit gates applied last.
    pub last: [Matrix; 2],
}

/// The magic basis: the Bell states with the phases of the module documentation, as columns.
pub fn magic_basis() -> Matrix {
    let r = Complex::new(FRAC_1_SQRT_2, 0.0);
    let i = Complex::new(0.0, FRAC_1_SQRT_2);
    Matrix::new([
        [r, i, ZERO, ZERO],
        [ZERO, ZERO, i, r],
        [ZERO, ZERO, i, -r],
        [r, -i, ZERO, ZERO],
    ])
}

/// The core `N(a, b, c) = exp(i(a·X⊗X + b·Y⊗Y + c·Z⊗Z))`, from its definition: a product of
/// `cos x·I + i·sin x·P⊗P`, one for each Pauli.
pub fn core(a: f64, b: f64, c: f64) -> Matrix {
    let turn = |x: f64, p: Gate| {
        let pp = p.matrix().kron(&p.matrix());
        &Matrix::identity(4).scaled(Complex::new(x.cos(), 0.0))
            + &pp.scaled(Complex::new(0.0, x.sin()))
    };
    &(&turn(a, Gate::X) * &turn(b, Gate::Y)) * &turn(c, Gate::Z)
}

/// The parts of a two-qubit unitary. See the module documentation. Errors if `u` is not 4×4 or
/// not unitary within `UNITARY_TOLERANCE`.
pub fn parts(u: &Matrix) -> Result<Parts, Error> {
    if u.size() != 4 {
        return Err(Error::WrongSize {
            expected: 4,
            given: u.size(),
        });
    }
    if !u.is_finite() {
        return Err(Error::NotFinite("two-qubit unitary"));
    }
    if !u.is_unitary(UNITARY_TOLERANCE) {
        return Err(Error::NotUnitary);
    }
    let m = magic_basis();
    let ub = &(&m.adjoint() * u) * &m;
    let p = &ub.transpose() * &ub;
    let part = |f: fn(Complex) -> f64| -> Vec<Vec<f64>> {
        (0..4)
            .map(|r| (0..4).map(|c| f(p.at(r, c))).collect())
            .collect()
    };
    let o = diagonalize_together(&part(|z| z.re), &part(|z| z.im), EIGENVALUE_TIE)?;
    let mut o = real_matrix(&o);
    if o.determinant().re < 0.0 {
        negate_column(&mut o, 0);
    }
    let squares = &(&o.transpose() * &p) * &o;
    let mut roots: Vec<Complex> = (0..4)
        .map(|k| {
            let z = squares.at(k, k);
            (z / z.norm()).sqrt()
        })
        .collect();
    let inverse_roots =
        |roots: &[Complex]| Matrix::diagonal(&roots.iter().map(|z| z.conj()).collect::<Vec<_>>());
    let mut k1 = &(&ub * &o) * &inverse_roots(&roots);
    if k1.determinant().re < 0.0 {
        roots[0] = -roots[0];
        negate_column(&mut k1, 0);
    }
    let theta: Vec<f64> = roots.iter().map(|z| z.arg()).collect();
    let local = |k: &Matrix| tensor_factors(&(&(&m * k) * &m.adjoint()));
    Ok(Parts {
        first: local(&o.transpose()),
        core: [
            (theta[0] + theta[2] - theta[1] - theta[3]) / 4.0,
            (theta[1] + theta[2] - theta[0] - theta[3]) / 4.0,
            (theta[0] + theta[1] - theta[2] - theta[3]) / 4.0,
        ],
        last: local(&k1),
    })
}

/// `A` and `B` with `A ⊗ B = g`, for `g` a product of one-qubit gates (each up to a sign, which
/// cancels in the product).
///
/// The entries of `A ⊗ B` are `g[2i + k][2j + l] = A_ij·B_kl`, so each 2×2 block `(i, j)` is
/// `A_ij·B`. The largest block, divided by the square root of its determinant (`A_ij²·det B`),
/// is `±B` with determinant 1; then `A_ij = Tr(B†·block_ij)/2`, as `B†B = I`.
pub fn tensor_factors(g: &Matrix) -> [Matrix; 2] {
    let block = |i: usize, j: usize| {
        Matrix::new([
            [g.at(2 * i, 2 * j), g.at(2 * i, 2 * j + 1)],
            [g.at(2 * i + 1, 2 * j), g.at(2 * i + 1, 2 * j + 1)],
        ])
    };
    let weight = |i: usize, j: usize| {
        block(i, j)
            .entries()
            .iter()
            .map(|z| z.norm_sqr())
            .sum::<f64>()
    };
    let (i, j) = [(0, 0), (0, 1), (1, 0), (1, 1)]
        .into_iter()
        .max_by(|&(a, b), &(c, d)| weight(a, b).total_cmp(&weight(c, d)))
        .expect("four blocks");
    let largest = block(i, j);
    let b = largest.scaled(ONE / largest.determinant().sqrt());
    let mut a = Matrix::zeros(2);
    for r in 0..2 {
        for c in 0..2 {
            a.set(r, c, (&b.adjoint() * &block(r, c)).trace() / 2.0);
        }
    }
    [a, b]
}

/// How many entangling gates (`CNOT` or `CZ`) the core of `u` needs: 0 to 3. See the module
/// documentation. Errors as [`parts`] does.
pub fn entangling_gates_needed(u: &Matrix) -> Result<usize, Error> {
    let (coordinates, _, _) = canonical(parts(u)?.core);
    Ok(core_gates(coordinates, 0, 1)
        .iter()
        .filter(|(_, q)| q.len() == 2)
        .count())
}

/// `u` on `[q0, q1]` (`q0` the first, more significant qubit of `u`) as one-qubit `Unitary1`
/// gates, `CNOT`s and `CZ`s, with as few of the two-qubit ones as its core allows, in circuit
/// order. Equal to `u` up to a global phase. Errors as [`parts`] does.
pub fn decompose(u: &Matrix, q0: usize, q1: usize) -> Result<Vec<Placed>, Error> {
    let parts = parts(u)?;
    let (coordinates, frame, shift) = canonical(parts.core);
    // N(core) = F·N(sorted)·F†·Λ, so U ∝ (last·F)·N(sorted)·(F†·Λ·first) on each qubit.
    let into = &frame.adjoint() * &shift;
    let mut out = Vec::new();
    for (k, q) in [q0, q1].into_iter().enumerate() {
        out.push((Gate::Unitary1(&into * &parts.first[k]), vec![q]));
    }
    out.extend(core_gates(coordinates, q0, q1));
    for (k, q) in [q0, q1].into_iter().enumerate() {
        out.push((Gate::Unitary1(&parts.last[k] * &frame), vec![q]));
    }
    Ok(out)
}

/// The core's coordinates, each taken into `[−π/4, π/4]` and sorted to `|b| ≤ |a| ≤ |c|`, with the
/// one-qubit gates that do it, the same on both qubits: `N(core) = (F⊗F)·N(sorted)·(F⊗F)†·(Λ⊗Λ)`,
/// returned as `(sorted, F, Λ)`, up to a global phase. See the module documentation.
fn canonical(core: [f64; 3]) -> ([f64; 3], Matrix, Matrix) {
    let paulis = [Gate::X.matrix(), Gate::Y.matrix(), Gate::Z.matrix()];
    let mut v = core;
    let mut shift = Matrix::identity(2);
    for k in 0..3 {
        let turns = (v[k] / FRAC_PI_2).round();
        v[k] -= turns * FRAC_PI_2;
        // N(x + m·π/2) = N(x)·(i·P⊗P)^m: P on each qubit when m is odd.
        if (turns as i64).rem_euclid(2) == 1 {
            shift = &shift * &paulis[k];
        }
    }
    // N(v) = (G⊗G)·N(v with i and j exchanged)·(G⊗G)†, for each exchange's G.
    let (s, h) = (Gate::S.matrix(), Gate::H.matrix());
    let exchange_ab = s.clone();
    let exchange_ac = h.clone();
    let exchange_bc = &(&s * &h) * &s;
    let mut frame = Matrix::identity(2);
    let mut exchange = |v: &mut [f64; 3], i: usize, j: usize| {
        v.swap(i, j);
        let g = match (i, j) {
            (0, 1) => &exchange_ab,
            (0, 2) => &exchange_ac,
            _ => &exchange_bc,
        };
        frame = &frame * g;
    };
    let smallest = (0..3)
        .min_by(|&i, &j| v[i].abs().total_cmp(&v[j].abs()))
        .expect("three coordinates");
    match smallest {
        0 => exchange(&mut v, 0, 1),
        2 => exchange(&mut v, 1, 2),
        _ => {}
    }
    if v[0].abs() > v[2].abs() {
        exchange(&mut v, 0, 2);
    }
    (v, frame, shift)
}

/// The gates of `N(a, b, c)` on `[q0, q1]`, for sorted coordinates, in circuit order. See the
/// module documentation.
fn core_gates([a, b, c]: [f64; 3], q0: usize, q1: usize) -> Vec<Placed> {
    let zero = |x: f64| x.abs() < CORE_ZERO_TOLERANCE_RAD;
    let on = |gate: Gate, q: usize| (gate, vec![q]);
    let both = |gate: Gate| (gate, vec![q0, q1]);
    if zero(c) {
        Vec::new()
    } else if zero(a) && zero(b) && zero(c.abs() - FRAC_PI_4) {
        // exp(±i(π/4)·Z⊗Z) = e^(∓iπ/4)·(Rz(∓π/2) ⊗ Rz(∓π/2))·CZ.
        let turn = -FRAC_PI_2 * c.signum();
        vec![
            both(Gate::Cz),
            on(Gate::Rz(turn), q0),
            on(Gate::Rz(turn), q1),
        ]
    } else if zero(b) {
        vec![
            both(Gate::Cnot),
            on(Gate::Rx(-2.0 * a), q0),
            on(Gate::Rz(-2.0 * c), q1),
            both(Gate::Cnot),
        ]
    } else {
        vec![
            both(Gate::Cnot),
            on(Gate::Rx(-2.0 * a), q0),
            on(Gate::Rz(-2.0 * c), q1),
            both(Gate::Cz),
            on(Gate::Rx(2.0 * b), q0),
            on(Gate::SInverse, q1),
            both(Gate::Cnot),
            on(Gate::S, q1),
            on(Gate::SInverse, q0),
        ]
    }
}

/// A real matrix, row by row, as a `Matrix`.
fn real_matrix(rows: &[Vec<f64>]) -> Matrix {
    let mut m = Matrix::zeros(rows.len());
    for (r, row) in rows.iter().enumerate() {
        for (c, x) in row.iter().enumerate() {
            m.set(r, c, Complex::new(*x, 0.0));
        }
    }
    m
}

/// Column `c` of `m` negated.
fn negate_column(m: &mut Matrix, c: usize) {
    for r in 0..m.size() {
        let v = m.at(r, c);
        m.set(r, c, -v);
    }
}

#[cfg(test)]
#[path = "../../tst/transpile/two_qubit_tests.rs"]
mod tests;
