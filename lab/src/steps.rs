//! The state of the register between the columns of a diagram, so the lab can show what each step
//! did.
//!
//! # What "the state after a step" is
//!
//! Snapshot `k` is the state once every instruction in columns `0..k` has run: snapshot 0 is the
//! start, all qubits `|0⟩` and all bits 0, and snapshot `columns` is the end. A column's step goes
//! from snapshot `k` to snapshot `k + 1`.
//!
//! The instructions of columns `0..k` form a circuit of their own ([`partial_circuit`]), and
//! running it gives the snapshot. Two facts make that circuit the right one:
//!
//! - **Nothing it leaves out comes before anything it keeps.** An instruction's column is to the
//!   right of every earlier instruction it shares a wire with, a classical bit included
//!   (`crate::diagram`). So each kept instruction's predecessors on its wires are kept too.
//! - **The order among kept instructions does not matter beyond that.** Two instructions that
//!   share no wire, quantum or classical, act on separate parts of the register, so they commute.
//!
//! A custom gate's call is one item standing for all its instructions, so they are kept or left
//! out together: a step never stops halfway through a gate.
//!
//! The snapshot is the **density matrix** from the exact engine, not a single run. After a
//! measurement it is the average over the outcomes, weighted by their probabilities, and with a
//! `when` block each outcome has had its own corrections. That is the state as far as anyone who
//! has not looked at the bits can tell. The classical bits come from the same run, as the
//! probability that each reads 1.
//!
//! With a device, the partial circuit is laid out in time on its own, so qubits that are done
//! relax until its last instruction ends. That is when the snapshot is taken.
//!
//! # What is shown of a state
//!
//! For each qubit, its state alone: the 2×2 density matrix left when the others are traced out
//! (`Density::reduce_to`). Every such matrix can be written `ρ = (I + x·X + y·Y + z·Z)/2`, because
//! `I`, `X`, `Y`, `Z` span the 2×2 matrices and `ρ` is Hermitian with trace 1. Since `X`, `Y`, `Z`
//! have trace 0 and square to `I`, `Tr(ρX) = x`, and so on: the three numbers are the expectation
//! values `⟨X⟩`, `⟨Y⟩`, `⟨Z⟩`, the qubit's **Bloch vector**.
//!
//! - `P(1) = (1 − z)/2`, from `ρ₁₁ = (1 − z)/2`. A gate that only changes the phase (`Z`, `S`, `T`)
//!   leaves `z` alone and turns `(x, y)`: P(1) cannot show it, the Bloch vector does.
//! - The **purity** `Tr ρ² = (1 + x² + y² + z²)/2` is 1 for a pure state and ½ for a completely
//!   mixed one. A qubit of an entangled pair is mixed on its own even when the pair is pure, so a
//!   purity below 1 after a two-qubit gate is entanglement; after waiting on a device, it is noise.
//!
//! For the whole register, each basis state's probability, `ρₖₖ`, and while the register is pure
//! the amplitudes themselves, phases included ([`amplitudes`]).

use quantum_sim::{Circuit, Complex, Density, Exact, NoiseModel, Pauli, PauliProduct};

use crate::constants::{PURITY_TOLERANCE, STEP_BASIS_ROWS};
use crate::diagram::Diagram;

/// One qubit's state alone. See the module documentation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QubitView {
    /// The probability of reading 1.
    pub p_one: f64,
    /// `⟨X⟩`, `⟨Y⟩`, `⟨Z⟩`: the Bloch vector.
    pub bloch: [f64; 3],
    /// `Tr ρ²` of the qubit alone: 1 if pure, ½ if completely mixed.
    pub purity: f64,
}

/// One basis state of the register.
#[derive(Debug, Clone, PartialEq)]
pub struct BasisRow {
    /// The basis state, the first declared qubit first: `"01"` is the first qubit 0, the second 1.
    pub bits: String,
    /// Its probability.
    pub probability: f64,
    /// Its amplitude's phase in radians, relative to the largest amplitude's, if the register is
    /// pure; `None` for a mixed state, which has no single set of amplitudes.
    pub phase: Option<f64>,
}

/// The register between two steps.
#[derive(Debug, Clone, PartialEq)]
pub struct Snapshot {
    /// Each qubit alone, in qubit order.
    pub qubits: Vec<QubitView>,
    /// For each classical bit, the probability that it reads 1 (readout errors included).
    pub bits: Vec<f64>,
    /// The most likely basis states, at most `STEP_BASIS_ROWS`, most likely first.
    pub basis: Vec<BasisRow>,
    /// How many basis states with non-zero probability are not in `basis`.
    pub hidden: usize,
    /// `Tr ρ²` of the whole register.
    pub purity: f64,
}

/// The circuit of every instruction placed in columns `0..k` of `diagram`, which was laid out from
/// `circuit`. See the module documentation for why it is the state after `k` columns.
pub fn partial_circuit(circuit: &Circuit, diagram: &Diagram, k: usize) -> Circuit {
    let mut partial = Circuit::new(circuit.num_qubits(), circuit.num_bits());
    for item in diagram.items.iter().filter(|item| item.column < k) {
        for instruction in &circuit.instructions()[item.instructions.clone()] {
            partial
                .add(instruction.clone())
                .expect("a subset of a checked circuit's instructions is checked");
        }
    }
    partial
}

/// The amplitudes of a pure density matrix, up to the global phase, which nothing can observe.
///
/// A pure state has `ρ = |ψ⟩⟨ψ|`, so `ρᵢⱼ = ψᵢ·ψⱼ*`. Take `j` with the largest `ρⱼⱼ = |ψⱼ|²`,
/// which is not zero because the diagonal adds up to 1. Then
///
/// ```text
/// ρᵢⱼ / √ρⱼⱼ = ψᵢ·ψⱼ* / |ψⱼ| = ψᵢ·e^(−i·arg ψⱼ)
/// ```
///
/// which is `ψ` multiplied by one phase, `e^(−i·arg ψⱼ)`: the same state, written so that its
/// largest amplitude is real and positive. Only a pure state has amplitudes; for a mixed one the
/// formula gives a vector that does not describe it.
pub fn amplitudes(rho: &Density) -> Vec<Complex> {
    let size = rho.size();
    let j = (0..size)
        .max_by(|&a, &b| rho.at(a, a).re.total_cmp(&rho.at(b, b).re))
        .unwrap_or(0);
    let scale = rho.at(j, j).re.sqrt();
    (0..size).map(|i| rho.at(i, j) / scale).collect()
}

/// What `rho` and the bits' probabilities `bits` look like. See the module documentation.
pub fn view(rho: &Density, bits: Vec<f64>) -> Snapshot {
    let n = rho.num_qubits();
    let qubits = (0..n)
        .map(|q| {
            let along = |pauli| {
                rho.expectation(&PauliProduct::new(&[(q, pauli)]).expect("a qubit of the register"))
            };
            QubitView {
                p_one: rho.probability_of_one(q),
                bloch: [along(Pauli::X), along(Pauli::Y), along(Pauli::Z)],
                purity: rho.reduce_to(&[q]).purity(),
            }
        })
        .collect();
    let purity = rho.purity();
    let pure = (purity - 1.0).abs() < PURITY_TOLERANCE;
    let amplitudes = pure.then(|| amplitudes(rho));
    let mut basis: Vec<BasisRow> = rho
        .probabilities()
        .into_iter()
        .enumerate()
        .filter(|&(_, p)| p > PURITY_TOLERANCE)
        .map(|(k, probability)| BasisRow {
            bits: (0..n)
                .map(|q| if (k >> q) & 1 == 1 { '1' } else { '0' })
                .collect(),
            probability,
            phase: amplitudes.as_ref().map(|a| a[k].arg()),
        })
        .collect();
    basis.sort_by(|a, b| b.probability.total_cmp(&a.probability));
    let hidden = basis.len().saturating_sub(STEP_BASIS_ROWS);
    basis.truncate(STEP_BASIS_ROWS);
    Snapshot {
        qubits,
        bits,
        basis,
        hidden,
        purity,
    }
}

/// Every snapshot of `circuit` laid out as `diagram`, run with `model`: `diagram.columns + 1` of
/// them, from the start to the end. Errors, as a message, if the exact engine refuses a partial
/// circuit; stops early, with `None`, as soon as `stop` returns true.
pub fn snapshots(
    circuit: &Circuit,
    diagram: &Diagram,
    model: &NoiseModel,
    stop: impl Fn() -> bool,
) -> Option<Result<Vec<Snapshot>, String>> {
    let mut all = Vec::with_capacity(diagram.columns + 1);
    for k in 0..=diagram.columns {
        if stop() {
            return None;
        }
        let partial = partial_circuit(circuit, diagram, k);
        let run = match model.compile(&partial).and_then(|p| Exact.run(&p)) {
            Ok(run) => run,
            Err(error) => return Some(Err(error.to_string())),
        };
        let bits = (0..circuit.num_bits())
            .map(|b| run.outcomes.probability_bit_is_one(b))
            .collect();
        all.push(view(&run.state, bits));
    }
    Some(Ok(all))
}

#[cfg(test)]
#[path = "../tst/steps_tests.rs"]
mod tests;
