//! How close a channel is to doing nothing: its average fidelity, and the Pauli twirl that keeps
//! it.
//!
//! # The average fidelity
//!
//! A gate should leave each state as the ideal gate makes it. Taking away the ideal part leaves a
//! channel `E` that ideally does nothing, and how well it does is `⟨ψ|E(ψψ†)|ψ⟩`, the probability
//! that the state survives a check of whether it is still `ψ`. Averaged over every pure state with
//! no direction preferred (the uniform average, invariant under every unitary), this is the
//! **average fidelity** `F̄`, the number a calibration reports a gate's error as, `1 − F̄`
//! ([`crate::noise::device`]).
//!
//! With `E(ρ) = Σₖ Kₖ ρ Kₖ†`, the integrand is `Σₖ |⟨ψ|Kₖ|ψ⟩|²`, and
//!
//! ```text
//! |⟨ψ|K|ψ⟩|² = Σ_{ijkl} ψᵢ* K_ij ψⱼ · ψₖ K_kl* ψₗ*
//! ```
//!
//! so the average needs the fourth moments `E[ψᵢ* ψⱼ ψₖ ψₗ*]` of a uniformly random state of
//! `d` levels. Two symmetries of the uniform average fix them.
//!
//! - **Phases.** Multiplying one component by `e^(iφ)` is a unitary, so it changes no average. A
//!   moment survives only if every component's phase cancels: the starred indices `{i, l}` must
//!   equal the unstarred `{j, k}`. That leaves `A = E|ψᵢ|⁴` and, for `i ≠ k`,
//!   `B = E[|ψᵢ|²|ψₖ|²]`, the same for every `i` and `k` since swapping components is a unitary too.
//! - **Mixing two components.** `φ = (ψᵢ + ψₖ)/√2` is a component of a rotated state, so
//!   `E|φ|⁴ = A`. Writing `a = ψᵢ`, `b = ψₖ`: `|a + b|² = |a|² + |b|² + 2·Re(a b*)`, and squaring and
//!   averaging (the terms odd in `a b*` vanish by the phase symmetry, and `E[Re(a b*)²] = B/2`, half
//!   of `|a b*|²` since `cos²` of a uniform phase averages to `½`) gives
//!   `4A = A + A + 2B + 4·B/2`, so `A = 2B`.
//!
//! The norm closes it: `1 = E(Σᵢ|ψᵢ|²)² = d·A + d(d − 1)·B = B·d(d + 1)`, so
//!
//! ```text
//! B = 1/(d(d + 1)),     A = 2/(d(d + 1))
//! ```
//!
//! The surviving terms of `|⟨ψ|K|ψ⟩|²` are `i = j, k = l` (giving `K_ii K_kk*`), `i = k, j = l`
//! (giving `|K_ij|²`), and both at once (`|K_ii|²`, counted in each, with weight `A = 2B`, so the
//! double count is exactly right):
//!
//! ```text
//! E|⟨ψ|K|ψ⟩|² = B·(|Tr K|² + Tr(K†K))
//! ```
//!
//! Summing over the operators, with `Σₖ Kₖ†Kₖ = I` so that `Σₖ Tr(Kₖ†Kₖ) = d`:
//!
//! ```text
//! F̄ = (Σₖ |Tr Kₖ|² + d) / (d(d + 1))
//! ```
//!
//! Only the traces matter: how much of each operator is "do nothing". For depolarizing noise this
//! gives `1 − p(d − 1)/d`, as `noise/device.rs` found by a different route.
//!
//! # The Pauli twirl
//!
//! A coherent error, such as a small unwanted rotation, is a unitary `U`. Its **Pauli twirl** is the
//! average of `P·E(PρP)·P` over all `4ⁿ` Pauli products `P`: the error sandwiched between a random
//! Pauli and its undoing. Write each operator in the Pauli basis, `K = Σ_Q c_Q·Q` with
//! `c_Q = Tr(Q K)/d` (the products are Hermitian and `Tr(Q Q') = d` if `Q = Q'`, else 0). Then
//!
//! ```text
//! P·K(PρP)K†·P = Σ_{Q,Q'} c_Q c_Q'* · (PQP) ρ (PQ'P) = Σ_{Q,Q'} c_Q c_Q'* · s_P(Q) s_P(Q') · Q ρ Q'
//! ```
//!
//! where `PQP = s_P(Q)·Q` with `s = ±1` as `P` commutes or anticommutes with `Q`. The product
//! `s_P(Q)·s_P(Q')` is the sign `P` gives `QQ'`, which is a phase times a product `R`, not the
//! identity when `Q ≠ Q'`; and half of all `P` anticommute with any such `R`
//! (`Channel::depolarizing`'s derivation). So the average over `P` keeps only `Q = Q'`:
//!
//! ```text
//! twirl(E)(ρ) = Σ_Q w_Q · Q ρ Q,     w_Q = Σₖ |Tr(Q Kₖ)|² / d²
//! ```
//!
//! a Pauli channel: each `Q` applied with probability `w_Q` (they add up to `Σₖ Tr(Kₖ†Kₖ)/d = 1`).
//! The twirl keeps the average fidelity, since `F̄` depends only on `Σₖ |Tr Kₖ|² = d²·w_I`. A
//! rotation `Rz(θ) = cos(θ/2)·I − i·sin(θ/2)·Z` twirls to a phase flip with probability
//! `sin²(θ/2)`.
//!
//! What it loses is how errors add up. Two rotations by `θ` make one by `2θ`: amplitudes add, so
//! after `N` the infidelity `(d/(d+1))·sin²(Nθ/2)` grows as `N²` while `Nθ` is small. Two phase
//! flips with probability `p` flip with probability `2p(1 − p)`: probabilities add, and after `N`
//! the flip probability is `(1 − (1 − 2p)^N)/2`, growing as `N`. A model that replaces coherent
//! errors by their twirl therefore underestimates repeated, aligned errors, by a factor of about
//! `N` (`coherent_errors_add_in_amplitude_and_twirled_ones_in_probability`).
//!
//! # How likely a whole run is to have no error
//!
//! The twirl's weight on doing nothing, `w_I = Σₖ |Tr Kₖ|²/d²`, is the probability that the twirled
//! channel applies no error at all. (It is also fixed by `F̄`: from the formula above,
//! `F̄ = (d·w_I + 1)/(d + 1)`.) Twirl every channel of a program and treat each as an independent
//! event: the run is error-free with probability
//!
//! ```text
//! P(no error) = Π_channels w_I · Π_measurements (1 − (f₀ + f₁)/2)
//! ```
//!
//! the last factor the chance a measurement reads its bit right, averaged over the bit being `0`
//! or `1` (`f₀`, `f₁` the readout's flip probabilities). This is what a chip's calibration numbers
//! predict, and the estimate hardware papers compare against (an *estimated success
//! probability*). A run with no error gives the ideal answer, but a run with errors can too (a
//! phase flip just before a measurement changes nothing it reads, and two flips can cancel), so for
//! a circuit with one right answer `P(no error)` is about the probability of reading it, usually a
//! little below. What it leaves out:
//!
//! - **Errors that are not Pauli events.** Relaxation pulls a qubit towards `|0⟩`; its twirl is a
//!   Pauli channel with the same `w_I`, but the real channel's effect depends on the state.
//! - **Coherent errors adding in amplitude** (above): their twirl adds them in probability.
//! - **Instructions under a condition**, whose noise only sometimes happens: they are left out.
//!
//! Noise on a qubit that no gate, measurement or reset ever touches is left out too: nothing
//! couples it to the qubits that are read, so no error of its can reach an outcome. (A chip larger
//! than the program has such spare qubits, idling and relaxing all the while.)

use crate::noise::channel::{pauli_products, Channel};
use crate::noise::model::{Op, Program};

/// The average fidelity `F̄ = (Σₖ |Tr Kₖ|² + d)/(d(d + 1))` of `channel` against doing nothing.
/// Derived in the module documentation.
pub fn average_fidelity(channel: &Channel) -> f64 {
    let operators = channel.operators();
    let d = operators[0].size() as f64;
    let traces: f64 = operators.iter().map(|k| k.trace().norm_sqr()).sum();
    (traces + d) / (d * (d + 1.0))
}

/// The Pauli twirl of `channel`: the Pauli channel applying each product `Q` with probability
/// `Σₖ |Tr(Q Kₖ)|²/d²`. Derived in the module documentation.
pub fn pauli_twirl(channel: &Channel) -> Channel {
    let operators = channel.operators();
    let d = operators[0].size();
    let products = pauli_products(channel.qubits());
    let weights: Vec<f64> = products
        .iter()
        .map(|q| {
            operators
                .iter()
                .map(|k| (q * k).trace().norm_sqr())
                .sum::<f64>()
                / (d * d) as f64
        })
        .collect();
    Channel::mixture(&weights, products)
        .expect("the weights add up to Σ Tr(K†K)/d = 1 for a channel that exists")
}

/// The probability that the Pauli twirl of `channel` applies no error: `w_I = Σₖ |Tr Kₖ|²/d²`.
/// Derived in the module documentation.
pub fn error_free_probability(channel: &Channel) -> f64 {
    let operators = channel.operators();
    let d = operators[0].size() as f64;
    operators.iter().map(|k| k.trace().norm_sqr()).sum::<f64>() / (d * d)
}

/// The probability that a run of `program` has no error: every channel's twirl applies none, and
/// every measurement reads its bit right. Instructions under a condition are left out. Derived in
/// the module documentation.
pub fn no_error_probability(program: &Program) -> f64 {
    let mut used = vec![false; program.num_qubits];
    for op in &program.ops {
        match op.split_conditions().1 {
            Op::Gate { qubits, .. } => qubits.iter().for_each(|&q| used[q] = true),
            Op::Measure { qubit, .. } | Op::Reset { qubit } => used[*qubit] = true,
            _ => {}
        }
    }
    program
        .ops
        .iter()
        .map(|op| match op {
            Op::Noise { channel, qubits } if qubits.iter().any(|&q| used[q]) => {
                error_free_probability(channel)
            }
            Op::Noise { .. } => 1.0,
            Op::Measure { qubit, .. } => {
                program.readout[*qubit].map_or(1.0, |r| 1.0 - (r.flip(false) + r.flip(true)) / 2.0)
            }
            Op::Gate { .. } | Op::Reset { .. } | Op::When { .. } => 1.0,
        })
        .product()
}

#[cfg(test)]
#[path = "../../tst/noise/fidelity_tests.rs"]
mod tests;
