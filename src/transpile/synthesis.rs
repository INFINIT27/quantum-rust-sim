//! Synthesis: rewriting every gate in the few gates a chip runs natively.
//!
//! A silicon foundry offers a library of cells (NAND, NOR, flip-flops), and logic synthesis
//! rewrites a design in them. A quantum chip is the same: it is calibrated for a handful of
//! pulses, its *native gates*, typically a turn about Z, a turn about X, and one entangling gate
//! (`CZ` or `CNOT`). A program's Hadamards, controlled phases and swaps must be rewritten in those.
//! The device lists what it runs ([`crate::noise::Device::gates`]); this file rewrites the rest.
//!
//! Every rewrite is an identity between matrices, derived below, and may change the global phase
//! (which no measurement sees; see `unitary.rs`). A global phase on a conditioned gate is a phase
//! on one branch of the record, and branches with different records never interfere again, so
//! it is invisible there too.
//!
//! # Any one-qubit gate is three turns: Euler angles
//!
//! Every 2×2 unitary is `U = e^(iα)·Rz(φ)·Ry(θ)·Rz(λ)` for some angles. To find them, multiply out
//! (with `c = cos(θ/2)`, `s = sin(θ/2)`, and `Rz(a) = diag(e^(−ia/2), e^(ia/2))`):
//!
//! ```text
//! Rz(φ)·Ry(θ)·Rz(λ) = [ e^(−i(φ+λ)/2)·c   −e^(−i(φ−λ)/2)·s ]
//!                     [ e^( i(φ−λ)/2)·s    e^( i(φ+λ)/2)·c ]
//! ```
//!
//! Its determinant is `c² + s² = 1`. So first take out the global phase: `det(U) = e^(2iα)`, so
//! `α = arg(det U)/2`, and `V = e^(−iα)·U` has determinant 1. Then `V`'s first column is
//! `a = e^(−i(φ+λ)/2)·c` and `b = e^(i(φ−λ)/2)·s`, which give
//!
//! ```text
//! θ = 2·atan2(|b|, |a|),   φ = arg b − arg a,   λ = −arg a − arg b.
//! ```
//!
//! `α` is only known up to `π` (the square root of `det U` has two signs), which flips the signs of
//! `a` and `b` together: `arg a` and `arg b` both move by `π`, `φ` by `0` and `λ` by `−2π`, and
//! `Rz(λ − 2π) = −Rz(λ)`, a global phase. So either sign is right. When `θ` is `0` or `π`, one of
//! `a`, `b` is zero and its `arg` is meaningless; but it is multiplied by that zero, so any value
//! gives the same matrix (`arg 0` is taken as `0`).
//!
//! # A turn about one axis from turns about others
//!
//! Conjugating a turn turns its axis: `W·R_n(θ)·W† = R_(Wn)(θ)` where `W` turns vectors by its own
//! rotation. (The series of `exp` gives `W·e^A·W† = e^(W·A·W†)`, since `(WAW†)^k = W·A^k·W†`; and
//! `W·(n·σ)·W† = (Wn)·σ` is what it means for `W` to turn the Bloch vector.) Multiplying out
//! `Rx(γ)·Y·Rx(γ)† = cos γ·Y + sin γ·Z`, and `Rz(γ)·X·Rz(γ)† = cos γ·X + sin γ·Y`, so
//!
//! ```text
//! Rz(β) = Rx(π/2)·Ry(β)·Rx(−π/2),      Ry(β) = Rz(π/2)·Rx(β)·Rz(−π/2).
//! ```
//!
//! A chip with turns about Z and X thus makes any gate as `Rz(λ − π/2), Rx(θ), Rz(φ + π/2)` in
//! circuit order (the turns about Z next to each other add up).
//!
//! A gate that is already one turn about an axis the chip has is written as that one turn: the
//! Euler route would write `Rx(θ)` as `Rz(π)·Rx(−θ)·Rz(−π)`, which is the same matrix in three
//! gates. A turn `R_n(t)` has `|U₀₀| = cos(t/2)` and `|U₀₁| = sin(t/2)` for `n` = X or Y, so
//! `t = ±2·atan2(|U₀₁|, |U₀₀|)`; each sign is tried, and kept if it is `U` up to a global phase. An angle is taken into `(−π, π]`
//! (a whole turn, `R(2π) = −I`, is a global phase) and dropped if it is then smaller than
//! `SMALLEST_ANGLE_RAD`.
//!
//! # The two-qubit gates from one entangling gate
//!
//! - **`CNOT` from `CZ`:** `CZ = |0⟩⟨0|⊗I + |1⟩⟨1|⊗Z`, and `H·Z·H = X`, so a Hadamard on each
//!   side of the target turns it into `|0⟩⟨0|⊗I + |1⟩⟨1|⊗X = CNOT`. The same identity read the
//!   other way makes `CZ` from `CNOT`.
//! - **`CZ` from a controlled phase:** `CZ = ControlledPhase(π)`, since `e^(iπ) = −1`.
//! - **A controlled phase from `CNOT`s:** it multiplies `|x, y⟩` by `e^(iφ·xy)`, and for bits
//!   `2xy = x + y − (x ⊕ y)`. So `e^(iφxy) = e^(iφx/2)·e^(iφy/2)·e^(−iφ(x⊕y)/2)`: a `Phase(φ/2)` on
//!   each qubit, and `Phase(−φ/2)` on `x ⊕ y`, which a `CNOT` writes into the target and a second
//!   `CNOT` takes back out.
//! - **`SWAP` from three `CNOT`s:** `|a, b⟩ → |a, a⊕b⟩ → |b, a⊕b⟩ → |b, a⟩`, the middle one with
//!   the roles exchanged, since `a ⊕ (a ⊕ b) = b`.
//!
//! - **Any two-qubit unitary (`Unitary2`):** one-qubit gates around at most three `CNOT`s
//!   (`two_qubit.rs`, derived there), each then rewritten as above.

use std::collections::BTreeSet;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

use crate::circuit::{Circuit, Gate, GateKind, Instruction};
use crate::error::Error;
use crate::linalg::{Complex, Matrix};
use crate::transpile::constants::{ONE_TURN_TOLERANCE, SMALLEST_ANGLE_RAD};
use crate::transpile::two_qubit;

/// A gate on its qubits.
pub(crate) type Placed = (Gate, Vec<usize>);

/// `circuit` with every gate a kind in `natives`. A gate already native is kept as it is; a
/// conditioned gate becomes its pieces, each under the same condition. Measurements, resets,
/// waits, syncs and idles are copied. Errors with [`Error::CannotSynthesize`] if the natives
/// cannot make a gate the circuit uses.
pub fn synthesize(circuit: &Circuit, natives: &BTreeSet<GateKind>) -> Result<Circuit, Error> {
    let mut out = Circuit::new(circuit.num_qubits(), circuit.num_bits());
    for instruction in circuit.instructions() {
        match instruction {
            Instruction::Gate { gate, qubits } => {
                for (gate, qubits) in rewrite(gate, qubits, natives)? {
                    out.gate(gate, &qubits)?;
                }
            }
            Instruction::When {
                condition,
                instruction: inner,
            } => match inner.as_ref() {
                Instruction::Gate { gate, qubits } => {
                    for (gate, qubits) in rewrite(gate, qubits, natives)? {
                        out.add(Instruction::When {
                            condition: condition.clone(),
                            instruction: Box::new(Instruction::Gate { gate, qubits }),
                        })?;
                    }
                }
                _ => {
                    out.add(instruction.clone())?;
                }
            },
            other => {
                out.add(other.clone())?;
            }
        }
    }
    Ok(out)
}

/// The Euler angles `(φ, θ, λ)` with `U = e^(iα)·Rz(φ)·Ry(θ)·Rz(λ)`. See the module
/// documentation.
pub fn euler_zyz(u: &Matrix) -> (f64, f64, f64) {
    let det = u.at(0, 0) * u.at(1, 1) - u.at(0, 1) * u.at(1, 0);
    let unphase = crate::linalg::cis(-det.arg() / 2.0);
    let (a, b) = (u.at(0, 0) * unphase, u.at(1, 0) * unphase);
    let theta = 2.0 * b.norm().atan2(a.norm());
    (b.arg() - a.arg(), theta, -a.arg() - b.arg())
}

/// `gate` on `qubits` in native gates.
fn rewrite(
    gate: &Gate,
    qubits: &[usize],
    natives: &BTreeSet<GateKind>,
) -> Result<Vec<Placed>, Error> {
    let kind = gate.kind();
    if natives.contains(&kind) || kind == GateKind::Idle {
        return Ok(vec![(gate.clone(), qubits.to_vec())]);
    }
    let cannot = || Error::CannotSynthesize(kind.name());
    match *qubits {
        [q] => one_qubit(&gate.matrix(), q, natives).ok_or_else(cannot),
        [a, b] => two_qubit(gate, a, b, natives).ok_or_else(cannot),
        _ => unreachable!("every gate acts on one or two qubits"),
    }
}

/// Any one-qubit unitary as natives: the whole matrix if the chip takes any matrix, else its Euler
/// turns. `None` if the natives cannot make it.
fn one_qubit(u: &Matrix, q: usize, natives: &BTreeSet<GateKind>) -> Option<Vec<Placed>> {
    if natives.contains(&GateKind::Unitary1) {
        return Some(vec![(Gate::Unitary1(u.clone()), vec![q])]);
    }
    for (kind, turn) in [
        (GateKind::Rx, Gate::Rx as fn(f64) -> Gate),
        (GateKind::Ry, Gate::Ry),
    ] {
        if natives.contains(&kind) {
            let t = 2.0 * u.at(0, 1).norm().atan2(u.at(0, 0).norm());
            for t in [t, -t] {
                if entry_distance(u, &turn(t).matrix()) < ONE_TURN_TOLERANCE {
                    return Some(z_or_one(turn(wrap(t)), q));
                }
            }
        }
    }
    let (phi, theta, lambda) = euler_zyz(u);
    let mut turns = z_turn(lambda, q, natives)?;
    turns.extend(y_turn(theta, q, natives)?);
    turns.extend(z_turn(phi, q, natives)?);
    Some(merge(turns))
}

/// The largest difference between an entry of `u` and of `v`, once `v` is given the global phase
/// that brings it closest: `max |u_ij − e^(iφ)·v_ij|`, with `e^(iφ) = Tr(v†u)/|Tr(v†u)|`.
///
/// Unlike [`phase_distance`](crate::transpile::unitary::phase_distance), which grows as the *square* of a difference (a turn off by `δ` is
/// about `δ²/8` away), this grows in proportion to it (about `δ/2`). That matters for a decision
/// on a threshold: rounding leaves the entries of a true match about `1e-16` apart, and the
/// squared measure then puts true matches within a few rounding steps of `0` while a mismatch of
/// `1e-8` lands at `1e-17`, below them. In proportion, rounding stays near `1e-16` and a mismatch
/// of `δ` stays at `δ/2`, so a tolerance between the two separates them on any machine. Infinite
/// if `Tr(v†u)` is zero (no phase brings them close).
fn entry_distance(u: &Matrix, v: &Matrix) -> f64 {
    let n = u.size();
    let mut overlap = Complex::new(0.0, 0.0);
    for r in 0..n {
        for c in 0..n {
            overlap += v.at(r, c).conj() * u.at(r, c);
        }
    }
    if overlap.norm() == 0.0 {
        return f64::INFINITY;
    }
    let phase = overlap / overlap.norm();
    let mut largest: f64 = 0.0;
    for r in 0..n {
        for c in 0..n {
            largest = largest.max((u.at(r, c) - phase * v.at(r, c)).norm());
        }
    }
    largest
}

/// Any one-qubit unitary as native gates, without its qubit; `None` if the natives cannot make
/// it. Used by the optimiser to rewrite a fused run.
pub(crate) fn one_qubit_natives(u: &Matrix, natives: &BTreeSet<GateKind>) -> Option<Vec<Gate>> {
    one_qubit(u, 0, natives).map(|gates| gates.into_iter().map(|(g, _)| g).collect())
}

/// `gate` on `q`, or nothing if it turns by less than `SMALLEST_ANGLE_RAD`.
fn z_or_one(gate: Gate, q: usize) -> Vec<Placed> {
    match gate {
        Gate::Rx(t) | Gate::Ry(t) if t.abs() < SMALLEST_ANGLE_RAD => Vec::new(),
        gate => vec![(gate, vec![q])],
    }
}

/// A turn about Z by `angle` on `q`, as natives. See the module documentation.
fn z_turn(angle: f64, q: usize, natives: &BTreeSet<GateKind>) -> Option<Vec<Placed>> {
    let angle = wrap(angle);
    if angle.abs() < SMALLEST_ANGLE_RAD {
        return Some(Vec::new());
    }
    let has = |k| natives.contains(&k);
    let gates = if has(GateKind::Rz) {
        vec![Gate::Rz(angle)]
    } else if has(GateKind::Phase) {
        // `Phase(β) = e^(iβ/2)·Rz(β)`: the same turn, up to a global phase.
        vec![Gate::Phase(angle)]
    } else if has(GateKind::Rotation) {
        vec![Gate::Rotation {
            axis: [0.0, 0.0, 1.0],
            angle,
        }]
    } else if has(GateKind::Unitary1) {
        vec![Gate::Unitary1(Gate::Rz(angle).matrix())]
    } else if has(GateKind::Rx) && has(GateKind::Ry) {
        vec![Gate::Rx(-FRAC_PI_2), Gate::Ry(angle), Gate::Rx(FRAC_PI_2)]
    } else {
        return None;
    };
    Some(gates.into_iter().map(|g| (g, vec![q])).collect())
}

/// A turn about Y by `angle` on `q`, as natives. See the module documentation.
fn y_turn(angle: f64, q: usize, natives: &BTreeSet<GateKind>) -> Option<Vec<Placed>> {
    let angle = wrap(angle);
    if angle.abs() < SMALLEST_ANGLE_RAD {
        return Some(Vec::new());
    }
    let has = |k| natives.contains(&k);
    if has(GateKind::Ry) {
        return Some(vec![(Gate::Ry(angle), vec![q])]);
    }
    if has(GateKind::Rotation) {
        let gate = Gate::Rotation {
            axis: [0.0, 1.0, 0.0],
            angle,
        };
        return Some(vec![(gate, vec![q])]);
    }
    if has(GateKind::Rx) {
        // `z_turn` never needs a turn about Y here: without `Ry` its last branch does not apply.
        let mut turns = z_turn(-FRAC_PI_2, q, natives)?;
        turns.push((Gate::Rx(angle), vec![q]));
        turns.extend(z_turn(FRAC_PI_2, q, natives)?);
        return Some(turns);
    }
    None
}

/// A two-qubit gate on `[a, b]` as natives, or `None` if they cannot make it. See the module
/// documentation for each identity.
fn two_qubit(gate: &Gate, a: usize, b: usize, natives: &BTreeSet<GateKind>) -> Option<Vec<Placed>> {
    let has = |k| natives.contains(&k);
    let mut out = Vec::new();
    match gate {
        Gate::Cnot => {
            if !has(GateKind::Cz) && !has(GateKind::ControlledPhase) {
                return None;
            }
            out.extend(one_qubit(&Gate::H.matrix(), b, natives)?);
            out.extend(two_qubit_or_native(&Gate::Cz, a, b, natives)?);
            out.extend(one_qubit(&Gate::H.matrix(), b, natives)?);
        }
        Gate::Cz => {
            if has(GateKind::ControlledPhase) {
                out.push((Gate::ControlledPhase(PI), vec![a, b]));
            } else if has(GateKind::Cnot) {
                out.extend(one_qubit(&Gate::H.matrix(), b, natives)?);
                out.push((Gate::Cnot, vec![a, b]));
                out.extend(one_qubit(&Gate::H.matrix(), b, natives)?);
            } else {
                return None;
            }
        }
        Gate::ControlledPhase(phi) => {
            out.extend(cnot(a, b, natives)?);
            out.extend(z_turn(-phi / 2.0, b, natives)?);
            out.extend(cnot(a, b, natives)?);
            out.extend(z_turn(phi / 2.0, a, natives)?);
            out.extend(z_turn(phi / 2.0, b, natives)?);
        }
        Gate::Swap => {
            out.extend(cnot(a, b, natives)?);
            out.extend(cnot(b, a, natives)?);
            out.extend(cnot(a, b, natives)?);
        }
        Gate::Unitary2(u) => {
            out.extend(natives_for(&two_qubit::decompose(u, a, b).ok()?, natives)?);
        }
        _ => return None,
    }
    Some(merge(out))
}

/// Gates of any kinds rewritten as natives, in order; `None` if the natives cannot make one.
pub(crate) fn natives_for(gates: &[Placed], natives: &BTreeSet<GateKind>) -> Option<Vec<Placed>> {
    let mut out = Vec::new();
    for (gate, qubits) in gates {
        out.extend(rewrite(gate, qubits, natives).ok()?);
    }
    Some(merge(out))
}

/// `gate` on `[a, b]`, kept if native, else rewritten.
fn two_qubit_or_native(
    gate: &Gate,
    a: usize,
    b: usize,
    natives: &BTreeSet<GateKind>,
) -> Option<Vec<Placed>> {
    if natives.contains(&gate.kind()) {
        Some(vec![(gate.clone(), vec![a, b])])
    } else {
        two_qubit(gate, a, b, natives)
    }
}

/// `CNOT` on `[control, target]` as natives.
fn cnot(control: usize, target: usize, natives: &BTreeSet<GateKind>) -> Option<Vec<Placed>> {
    two_qubit_or_native(&Gate::Cnot, control, target, natives)
}

/// Back-to-back turns about the same axis on the same qubit added into one, and any that come to
/// nothing dropped: `R(a)·R(b) = R(a + b)` for one axis, since the generators commute.
fn merge(gates: Vec<Placed>) -> Vec<Placed> {
    let mut out: Vec<Placed> = Vec::new();
    for (gate, qubits) in gates {
        if let Some((last, last_qubits)) = out.last_mut() {
            if *last_qubits == qubits {
                if let Some(sum) = added(last, &gate) {
                    if sum.abs() < SMALLEST_ANGLE_RAD {
                        out.pop();
                    } else {
                        set_angle(last, sum);
                    }
                    continue;
                }
            }
        }
        out.push((gate, qubits));
    }
    out
}

/// The wrapped total angle of two turns about the same axis, or `None` if they are not.
fn added(a: &Gate, b: &Gate) -> Option<f64> {
    let sum = match (a, b) {
        (Gate::Rz(x), Gate::Rz(y))
        | (Gate::Rx(x), Gate::Rx(y))
        | (Gate::Ry(x), Gate::Ry(y))
        | (Gate::Phase(x), Gate::Phase(y)) => x + y,
        _ => return None,
    };
    Some(wrap(sum))
}

/// Set the angle of a turn.
fn set_angle(gate: &mut Gate, angle: f64) {
    if let Gate::Rz(x) | Gate::Rx(x) | Gate::Ry(x) | Gate::Phase(x) = gate {
        *x = angle;
    }
}

/// `angle` taken into `[−π, π]` by whole turns, each a global phase.
fn wrap(angle: f64) -> f64 {
    angle - TAU * (angle / TAU).round()
}

#[cfg(test)]
#[path = "../../tst/transpile/synthesis_tests.rs"]
mod tests;
