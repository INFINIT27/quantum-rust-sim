//! Optimisation: making a circuit shorter without changing what it computes.
//!
//! Synthesis rewrites each gate on its own, so its output is full of waste where gates meet: a
//! Hadamard after a Hadamard, a turn about Z after another. Silicon tools sweep a netlist for the
//! same kind of waste (constant folding, removing double inversions). Three sweeps here:
//!
//! # Fusing runs of one-qubit gates
//!
//! A run of one-qubit gates on a qubit, with nothing else touching that qubit in between, is one
//! 2×2 unitary: their product. Euler angles (`synthesis.rs`) write any 2×2 unitary as at most three
//! turns, so a run of any length becomes at most three gates. The product is the same matrix, so
//! the circuit's unitary does not change. The fused run is written where the run ended, just before
//! the next instruction on its qubit; instructions on other qubits commute with it, so moving it
//! past them changes nothing. A run is replaced only if its rewrite is shorter.
//!
//! A gate under a condition, an `idle` (which stands for time on the chip) and anything that is
//! not a gate end a run.
//!
//! # Cancelling pairs
//!
//! `CZ`, `CNOT` and `SWAP` are their own inverses (`CZ·CZ = I`: `(−1)² = 1` on `|11⟩`; `CNOT·CNOT`
//! flips the target twice; two swaps put the states back). So the same one of these twice in a
//! row on the same qubits, with nothing on those qubits in between, is removed. (`CZ` is the same
//! whichever qubit is listed first; `CNOT` and `SWAP` only with the same control, and the same
//! pair.)
//!
//! # Fusing runs on a pair of qubits
//!
//! The same idea one size up. A run of gates that touch only qubits `p` and `q` (two-qubit gates
//! on the pair, one-qubit gates on either), with nothing else touching `p` or `q` in between, is
//! one 4×4 unitary, and any 4×4 unitary takes at most three entangling gates (`two_qubit.rs`).
//! A routed circuit is full of such runs: a `SWAP` (three `CNOT`s) next to the gate it made
//! possible, or a controlled phase's two `CNOT`s beside another's. The run is replaced by its
//! decomposition, in natives, if that has fewer two-qubit gates (or as many and fewer gates in
//! all). Like a one-qubit run, it is written where it ends, since instructions on other qubits
//! commute with it. A run with one two-qubit gate is left alone: it already has the fewest a gate
//! that entangles can have.
//!
//! # Repeating until nothing changes
//!
//! Removing gates can bring runs together, so the sweeps repeat until none finds anything. Each
//! pass that changes the circuit lowers its number of two-qubit gates or, with that the same, its
//! number of instructions, so this ends.

use std::collections::BTreeSet;

use crate::circuit::{Circuit, Gate, GateKind, Instruction};
use crate::error::Error;
use crate::linalg::Matrix;
use crate::transpile::synthesis::{natives_for, one_qubit_natives, Placed};
use crate::transpile::two_qubit::decompose;

/// `circuit` with its one-qubit runs fused into at most three native turns each, its
/// self-inverse pairs cancelled, and its runs on pairs of qubits rewritten with fewer entangling
/// gates, until nothing changes it. See the module documentation. The gates written are kinds in
/// `natives`, as the circuit's were.
pub fn optimize(circuit: &Circuit, natives: &BTreeSet<GateKind>) -> Result<Circuit, Error> {
    let mut current = circuit.clone();
    loop {
        let fused = fuse_runs(&current, natives)?;
        let cancelled = cancel_pairs(&fused)?;
        let paired = fuse_pairs(&cancelled, natives)?;
        if size(&paired) == size(&current) {
            return Ok(paired);
        }
        current = paired;
    }
}

/// A circuit's size for the optimiser: its two-qubit gates, then all its instructions.
fn size(circuit: &Circuit) -> (usize, usize) {
    let two = circuit
        .instructions()
        .iter()
        .filter(|i| {
            i.action().qubits().len() == 2 && matches!(i.action(), Instruction::Gate { .. })
        })
        .count();
    (two, circuit.instructions().len())
}

/// Each run on a pair of qubits replaced by its decomposition, where that has fewer two-qubit
/// gates. See the module documentation.
pub fn fuse_pairs(circuit: &Circuit, natives: &BTreeSet<GateKind>) -> Result<Circuit, Error> {
    let n = circuit.num_qubits();
    let mut out = Circuit::new(n, circuit.num_bits());
    // The run each qubit is in, by its pair (lower qubit first), and each open run's gates.
    let mut owner: Vec<Option<(usize, usize)>> = vec![None; n];
    let mut runs: std::collections::BTreeMap<(usize, usize), Vec<Placed>> = Default::default();
    let close = |pair: Option<(usize, usize)>,
                 owner: &mut Vec<Option<(usize, usize)>>,
                 runs: &mut std::collections::BTreeMap<(usize, usize), Vec<Placed>>,
                 out: &mut Circuit|
     -> Result<(), Error> {
        let Some(pair) = pair else { return Ok(()) };
        owner[pair.0] = None;
        owner[pair.1] = None;
        let run = runs.remove(&pair).unwrap_or_default();
        for (gate, qubits) in rewrite_run(run, pair, natives)? {
            out.gate(gate, &qubits)?;
        }
        Ok(())
    };
    for instruction in circuit.instructions() {
        if let Instruction::Gate { gate, qubits } = instruction {
            if gate.kind() != GateKind::Idle {
                match qubits[..] {
                    [a, b] => {
                        let pair = (a.min(b), a.max(b));
                        if owner[a] != Some(pair) || owner[b] != Some(pair) {
                            close(owner[a], &mut owner, &mut runs, &mut out)?;
                            close(owner[b], &mut owner, &mut runs, &mut out)?;
                            owner[a] = Some(pair);
                            owner[b] = Some(pair);
                        }
                        runs.entry(pair)
                            .or_default()
                            .push((gate.clone(), qubits.clone()));
                        continue;
                    }
                    [q] => {
                        if let Some(pair) = owner[q] {
                            runs.entry(pair)
                                .or_default()
                                .push((gate.clone(), qubits.clone()));
                            continue;
                        }
                    }
                    _ => {}
                }
            }
        }
        // Anything else ends the runs of its qubits (a sync with no qubits listed, all of them).
        let touched = match instruction.qubits() {
            q if q.is_empty() => (0..n).collect(),
            q => q,
        };
        for q in touched {
            close(owner[q], &mut owner, &mut runs, &mut out)?;
        }
        out.add(instruction.clone())?;
    }
    let open: Vec<(usize, usize)> = runs.keys().copied().collect();
    for pair in open {
        close(Some(pair), &mut owner, &mut runs, &mut out)?;
    }
    Ok(out)
}

/// A run on `pair`: its decomposition in natives if that has fewer two-qubit gates (or as many
/// and fewer in all), else the run as it was.
fn rewrite_run(
    run: Vec<Placed>,
    (p, q): (usize, usize),
    natives: &BTreeSet<GateKind>,
) -> Result<Vec<Placed>, Error> {
    let two = |gates: &[Placed]| gates.iter().filter(|(_, qs)| qs.len() == 2).count();
    if two(&run) < 2 {
        return Ok(run);
    }
    // The run's 4×4 unitary, `p` the more significant qubit; later gates multiply from the left.
    let swap = Gate::Swap.matrix();
    let mut product = Matrix::identity(4);
    for (gate, qubits) in &run {
        let m = gate.matrix();
        let full = match qubits[..] {
            [a] if a == p => m.kron(&Matrix::identity(2)),
            [_] => Matrix::identity(2).kron(&m),
            [a, _] if a == p => m,
            _ => &(&swap * &m) * &swap,
        };
        product = &full * &product;
    }
    let Some(rewritten) = natives_for(&decompose(&product, p, q)?, natives) else {
        return Ok(run);
    };
    let better = (two(&rewritten), rewritten.len()) < (two(&run), run.len());
    Ok(if better { rewritten } else { run })
}

/// Each run of one-qubit gates on a qubit replaced by its product's Euler turns, if shorter.
pub fn fuse_runs(circuit: &Circuit, natives: &BTreeSet<GateKind>) -> Result<Circuit, Error> {
    let n = circuit.num_qubits();
    let mut out = Circuit::new(n, circuit.num_bits());
    // The run waiting on each qubit: its gates, in order.
    let mut runs: Vec<Vec<Gate>> = vec![Vec::new(); n];
    for instruction in circuit.instructions() {
        if let Instruction::Gate { gate, qubits } = instruction {
            if let [q] = qubits[..] {
                if gate.kind() != GateKind::Idle {
                    runs[q].push(gate.clone());
                    continue;
                }
            }
        }
        for q in instruction.qubits() {
            flush(&mut out, q, std::mem::take(&mut runs[q]), natives)?;
        }
        out.add(instruction.clone())?;
    }
    for (q, run) in runs.into_iter().enumerate() {
        flush(&mut out, q, run, natives)?;
    }
    Ok(out)
}

/// Write `run` on `q`: its product's turns if fewer, else the run as it was.
fn flush(
    out: &mut Circuit,
    q: usize,
    run: Vec<Gate>,
    natives: &BTreeSet<GateKind>,
) -> Result<(), Error> {
    if run.is_empty() {
        return Ok(());
    }
    // Later gates multiply from the left.
    let product = run
        .iter()
        .fold(Matrix::identity(2), |u, gate| &gate.matrix() * &u);
    let gates = match one_qubit_natives(&product, natives) {
        Some(fused) if fused.len() < run.len() => fused,
        _ => run,
    };
    for gate in gates {
        out.gate(gate, &[q])?;
    }
    Ok(())
}

/// Back-to-back pairs of the same self-inverse two-qubit gate removed. See the module
/// documentation.
pub fn cancel_pairs(circuit: &Circuit) -> Result<Circuit, Error> {
    let instructions = circuit.instructions();
    let mut keep = vec![true; instructions.len()];
    // The last kept instruction on each qubit, by index.
    let mut last: Vec<Option<usize>> = vec![None; circuit.num_qubits()];
    for (i, instruction) in instructions.iter().enumerate() {
        let qubits = instruction.qubits();
        if let Instruction::Gate { gate, .. } = instruction {
            if let [a, b] = qubits[..] {
                if let (Some(j), Some(k)) = (last[a], last[b]) {
                    if j == k && undoes(&instructions[j], gate, &qubits) {
                        keep[i] = false;
                        keep[j] = false;
                        // What came before the pair on each qubit is now last again; finding it
                        // would mean a search back, so the next pass will see it instead.
                        last[a] = None;
                        last[b] = None;
                        continue;
                    }
                }
            }
        }
        for q in qubits {
            last[q] = Some(i);
        }
    }
    let mut out = Circuit::new(circuit.num_qubits(), circuit.num_bits());
    for (instruction, kept) in instructions.iter().zip(keep) {
        if kept {
            out.add(instruction.clone())?;
        }
    }
    Ok(out)
}

/// Whether `earlier`, an unconditioned instruction, is `gate` on `qubits` again in a way that
/// undoes it.
fn undoes(earlier: &Instruction, gate: &Gate, qubits: &[usize]) -> bool {
    let Instruction::Gate {
        gate: before,
        qubits: before_qubits,
    } = earlier
    else {
        return false;
    };
    let same_order = before_qubits.as_slice() == qubits;
    let either_order =
        same_order || (before_qubits[0] == qubits[1] && before_qubits[1] == qubits[0]);
    match (before, gate) {
        (Gate::Cz, Gate::Cz) | (Gate::Swap, Gate::Swap) => either_order,
        (Gate::Cnot, Gate::Cnot) => same_order,
        _ => false,
    }
}

#[cfg(test)]
#[path = "../../tst/transpile/optimize_tests.rs"]
mod tests;
