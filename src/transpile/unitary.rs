//! Equivalence checking: is the circuit a back-end wrote the same computation as the one it was
//! given?
//!
//! A chip designer proves that the gates a synthesis tool produced compute the same function as
//! the design it started from. A circuit of gates has a function too, its unitary `U`: column `k`
//! of `U` is the state the circuit makes from the basis state `|k⟩`. Two gate circuits do the same
//! thing to every input exactly when their unitaries agree, up to a global phase.
//!
//! # The whole unitary, one column at a time
//!
//! Running the circuit on `|k⟩` with the engine's kernel gives column `k`, so `2ⁿ` runs give `U`.
//! That route shares nothing with how the back-end rewrote the circuit; the tests check it against
//! a product of full operators built entry by entry as well.
//!
//! # Equal up to a global phase
//!
//! `e^(iφ)·|ψ⟩` and `|ψ⟩` give the same probabilities for every measurement (the Born rule takes
//! `|amplitude|²`), so `V = e^(iφ)·U` is the same computation as `U`. The rewrites of a back-end
//! change global phases freely (`Phase(φ) = e^(iφ/2)·Rz(φ)`), so equivalence must not see them.
//!
//! Treat matrices as vectors of their `D²` entries, with inner product
//! `⟨U, V⟩ = Σ conj(U_rc)·V_rc = Tr(U†V)`. A unitary's columns are unit vectors, so
//! `⟨U, U⟩ = Tr(U†U) = Tr(I) = D`: each unitary has length `√D`. The Cauchy–Schwarz inequality
//! says `|⟨U, V⟩| ≤ |U|·|V| = D`, with equality exactly when one is a multiple of the other,
//! `V = c·U`; and since both are unitary, `|c| = 1`, a phase. So
//!
//! ```text
//! phase_distance(U, V) = 1 − |Tr(U†V)| / D
//! ```
//!
//! is zero exactly when `V` is `U` times a phase, and grows as they differ. It sees no global
//! phase, since `|Tr(U†·e^(iφ)V)| = |Tr(U†V)|`.
//!
//! # A layout is a permutation
//!
//! A back-end puts program qubit `i` on physical qubit `L[i]`, and routing changes `L` as it goes.
//! The permutation `P_L` moves bit `i` of a basis index to bit `L[i]`. A routed circuit `V` that is
//! right satisfies `V·P_start = P_end·U`: start from the program's state placed by the first
//! layout, run the routed circuit, and the result is the program's result placed by the last
//! layout. [`layout_permutation`] builds `P_L`, so a test checks exactly that.

use crate::circuit::{Circuit, Instruction};
use crate::engine::kernel;
use crate::error::Error;
use crate::linalg::{Complex, Matrix, ONE, ZERO};
use crate::transpile::constants::MAX_UNITARY_QUBITS;

/// The unitary of a circuit of gates: column `k` is the state the circuit makes from `|k⟩`. Errors
/// if the circuit holds anything but gates (a measurement, reset, wait, sync or condition has no
/// unitary), or has more than `MAX_UNITARY_QUBITS` qubits.
pub fn circuit_unitary(circuit: &Circuit) -> Result<Matrix, Error> {
    let n = circuit.num_qubits();
    if n > MAX_UNITARY_QUBITS {
        return Err(Error::TooManyQubits {
            requested: n,
            limit: MAX_UNITARY_QUBITS,
        });
    }
    let mut gates = Vec::new();
    for instruction in circuit.instructions() {
        match instruction {
            Instruction::Gate { gate, qubits } => gates.push((gate.matrix(), qubits.as_slice())),
            // A barrier changes timing only; it does nothing to the state.
            Instruction::Sync { .. } => {}
            other => return Err(Error::NotAGate(other.name())),
        }
    }
    let size = 1usize << n;
    let mut u = Matrix::zeros(size);
    let mut column = vec![ZERO; size];
    for k in 0..size {
        column.fill(ZERO);
        column[k] = ONE;
        for (m, qubits) in &gates {
            kernel::apply(&mut column, qubits, m);
        }
        for (r, &amplitude) in column.iter().enumerate() {
            u.set(r, k, amplitude);
        }
    }
    Ok(u)
}

/// `1 − |Tr(U†V)|/D`: zero exactly when `V` is `U` times a global phase. See the module
/// documentation. Panics if the sizes differ.
pub fn phase_distance(u: &Matrix, v: &Matrix) -> f64 {
    assert_eq!(u.size(), v.size(), "matrices of different sizes");
    let overlap: Complex = u
        .entries()
        .iter()
        .zip(v.entries())
        .map(|(a, b)| a.conj() * b)
        .sum();
    1.0 - overlap.norm() / u.size() as f64
}

/// The permutation `P_L` that moves bit `i` of a basis index to bit `layout[i]`: the program's
/// basis state `|x⟩` placed on the chip. `layout` must be a permutation of `0..layout.len()`.
pub fn layout_permutation(layout: &[usize]) -> Matrix {
    let size = 1usize << layout.len();
    let mut p = Matrix::zeros(size);
    for x in 0..size {
        let y = layout
            .iter()
            .enumerate()
            .fold(0, |y, (i, &l)| y | (((x >> i) & 1) << l));
        p.set(y, x, ONE);
    }
    p
}

#[cfg(test)]
#[path = "../../tst/transpile/unitary_tests.rs"]
mod tests;
