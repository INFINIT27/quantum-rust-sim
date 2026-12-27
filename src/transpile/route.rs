//! Placement and routing: putting the program's qubits on the chip, and bringing qubits together
//! for every two-qubit gate.
//!
//! On silicon, placement puts each cell somewhere on the die and routing runs wires between them.
//! On a quantum chip nothing can be wired after the fact: a two-qubit gate works only between
//! qubits the chip couples ([`crate::transpile::Topology`]). So the program's qubits are first
//! *placed*, program qubit `i` on physical qubit `L[i]` (the *layout*), and where a gate needs two
//! qubits that are not neighbours, *routing* moves one of them with `SWAP`s until they are.
//!
//! # Why moving a state with swaps is allowed
//!
//! `SWAP` exchanges the states of two qubits exactly. After a `SWAP` on physical qubits `p` and `q`,
//! whatever program qubit was held on `p` is held on `q`, and the other way round: the layout
//! changes, the computation does not. Every later instruction is written on the qubits that now
//! hold its program qubits. So the routed circuit `V` and the program's unitary `U` satisfy
//! `V·P_start = P_end·U` (`unitary.rs`), and measured bits come out the same, since a measurement
//! reads whichever physical qubit holds its program qubit at that moment.
//!
//! A swap costs three `CNOT`s (`synthesis.rs`), each with its own error and time, so the fewer the
//! better.
//!
//! # Routing: along a shortest path, looking ahead
//!
//! The plain rule: for a gate on program qubits held `d` edges apart, swap the first one along a
//! shortest path (`topology.rs`) `d − 1` times; it is then next to the second, and the gate runs.
//! Fewer than `d − 1` swaps cannot do it, since each swap moves each state by one edge and so
//! shortens the distance by at most one. But which `d − 1` swaps is a free choice: either qubit may
//! move, along any shortest path, and the choice decides where everything stands for the gates that
//! follow.
//!
//! So routing chooses each swap with the next gates in view. A swap is a candidate if it moves
//! one of the gate's two qubits to a neighbour one step closer to the other; every candidate keeps
//! the count at `d − 1` for this gate. Each candidate is scored by where it leaves the next
//! `K = ROUTING_LOOKAHEAD_GATES` two-qubit gates:
//!
//! ```text
//! cost = Σ_{k=1..K} r^(k−1) · d(L[a_k], L[b_k]),     r = ROUTING_LOOKAHEAD_DECAY,
//! ```
//!
//! the distance of each later gate's qubits after the swap, the nearer gates counting more. The
//! cheapest candidate is taken (ties: the first qubit's moves before the second's, then the lowest
//! neighbour), and the next swap is chosen the same way until the qubits are neighbours. With
//! `K = 0` every candidate costs nothing and the first is taken: the plain rule, which
//! [`route_with`] keeps for comparison. On Grover's search on a line of five, looking ahead takes
//! the swaps from 70 to fewer (the test measures it).
//!
//! # Placement: greedy, by how often qubits interact
//!
//! With no swaps, a gate between `i` and `j` would need `d(L[i], L[j]) − 1` of them, so a good
//! layout makes `Σ w_ij·(d(L[i], L[j]) − 1)` small, `w_ij` counting the two-qubit gates between
//! `i` and `j`. Finding the best layout exactly means trying every one of the `m!` layouts (the
//! problem has no known fast exact algorithm), so placement is greedy:
//!
//! 1. Place one program qubit first, on the physical qubit with the most neighbours, where it has
//!    the most room for partners.
//! 2. Then repeatedly take the unplaced program qubit with the most gates to those already placed
//!    (ties: the most gates in all, then the lowest index), and put it on the free physical qubit
//!    that makes its own share of the sum, `Σ_placed w_ij·d(p, L[j])`, smallest (ties: the most
//!    neighbours, then the lowest index).
//!
//! Which program qubit goes first shapes everything after it, and there are only `n` choices,
//! so [`place`] tries each, routes the circuit from each layout, and keeps the one that needs the
//! fewest swaps (ties: the lowest first qubit). On three qubits that all interact (`a−b`, `b−c`,
//! `c−a`) on a line of three, starting from `a` puts `a` in the middle and costs two swaps;
//! starting from `b` puts `b` there and costs one.
//!
//! Every choice is a fixed rule on the circuit and the chip, so the same input always gives the
//! same layout.

use crate::circuit::{Circuit, Gate, Instruction};
use crate::error::Error;
use crate::transpile::constants::{ROUTING_LOOKAHEAD_DECAY, ROUTING_LOOKAHEAD_GATES};
use crate::transpile::topology::Topology;

/// A circuit rewritten for the chip's wiring.
#[derive(Clone, Debug, PartialEq)]
pub struct Routed {
    /// The circuit on the chip's physical qubits, every two-qubit gate between neighbours.
    pub circuit: Circuit,
    /// Where each program qubit started: program qubit `i` on physical qubit `start[i]`. Its length
    /// is the chip's qubit count; the entries past the program's qubits are the chip's spare
    /// qubits, which start in `|0⟩` like any other.
    pub start: Vec<usize>,
    /// Where each program qubit ended, after the swaps.
    pub end: Vec<usize>,
    /// How many swaps routing added.
    pub swaps: usize,
}

/// The layout of `circuit` on `topology` that needs the fewest swaps among the greedy layouts
/// from each first qubit: a permutation of the chip's qubits, entry `i` the physical qubit for
/// program qubit `i`. See the module documentation. Errors if the circuit has more qubits than
/// the chip, or a gate joins qubits the chip does not connect.
pub fn place(circuit: &Circuit, topology: &Topology) -> Result<Vec<usize>, Error> {
    let (n, m) = (circuit.num_qubits(), topology.num_qubits());
    if n > m {
        return Err(Error::QubitOutOfRange {
            qubit: n - 1,
            num_qubits: m,
        });
    }
    let mut best: Option<(usize, Vec<usize>)> = None;
    for first in 0..n.max(1) {
        let layout = greedy_layout(circuit, topology, first);
        let swaps = route(circuit, topology, &layout)?.swaps;
        if best.as_ref().is_none_or(|(fewest, _)| swaps < *fewest) {
            best = Some((swaps, layout));
        }
    }
    Ok(best.expect("at least one layout was tried").1)
}

/// The greedy layout starting with program qubit `first`. See the module documentation.
pub fn greedy_layout(circuit: &Circuit, topology: &Topology, first: usize) -> Vec<usize> {
    let m = topology.num_qubits();
    let mut weight = vec![vec![0usize; m]; m];
    for instruction in circuit.instructions() {
        if let Instruction::Gate { qubits, .. } = instruction.action() {
            if let [a, b] = qubits[..] {
                weight[a][b] += 1;
                weight[b][a] += 1;
            }
        }
    }
    let total: Vec<usize> = weight.iter().map(|row| row.iter().sum()).collect();
    let degree = |p: usize| topology.neighbours(p).len();
    let distance = |p: usize, q: usize| topology.distance(p, q).unwrap_or(m);

    let mut layout: Vec<Option<usize>> = vec![None; m];
    let mut used = vec![false; m];
    for _ in 0..m {
        // The next program qubit: `first` to begin with, then most gates to those placed, then
        // most gates, then lowest index.
        let next = if layout.iter().all(Option::is_none) {
            first
        } else {
            (0..m)
                .filter(|&i| layout[i].is_none())
                .max_by_key(|&i| {
                    let to_placed: usize = (0..m)
                        .filter(|&j| layout[j].is_some())
                        .map(|j| weight[i][j])
                        .sum();
                    (to_placed, total[i], std::cmp::Reverse(i))
                })
                .expect("a qubit is left to place")
        };
        // Its physical qubit: least distance to its placed partners, then most neighbours, then
        // lowest index.
        let spot = (0..m)
            .filter(|&p| !used[p])
            .min_by_key(|&p| {
                let cost: usize = (0..m)
                    .filter_map(|j| layout[j].map(|q| weight[next][j] * distance(p, q)))
                    .sum();
                (cost, std::cmp::Reverse(degree(p)), p)
            })
            .expect("a physical qubit is free");
        layout[next] = Some(spot);
        used[spot] = true;
    }
    layout.into_iter().map(|p| p.expect("all placed")).collect()
}

/// `circuit` on the chip, starting from `start` (a permutation of the chip's qubits, as from
/// [`place`]), with swaps inserted so every two-qubit gate joins neighbours, each chosen looking
/// `ROUTING_LOOKAHEAD_GATES` gates ahead. See the module documentation. Errors if a gate's qubits
/// have no path between them.
pub fn route(circuit: &Circuit, topology: &Topology, start: &[usize]) -> Result<Routed, Error> {
    route_with(circuit, topology, start, ROUTING_LOOKAHEAD_GATES)
}

/// [`route`], looking `lookahead` two-qubit gates ahead; `0` is the plain rule.
pub fn route_with(
    circuit: &Circuit,
    topology: &Topology,
    start: &[usize],
    lookahead: usize,
) -> Result<Routed, Error> {
    let m = topology.num_qubits();
    // Every two-qubit gate's program qubits, in order: the gates routing looks ahead to.
    let pairs: Vec<(usize, usize)> = circuit
        .instructions()
        .iter()
        .filter_map(|instruction| match instruction.action() {
            Instruction::Gate { qubits, .. } if qubits.len() == 2 => Some((qubits[0], qubits[1])),
            _ => None,
        })
        .collect();
    let mut front = 0;
    let mut layout = start.to_vec();
    // The program qubit held on each physical qubit.
    let mut held = vec![0; m];
    for (i, &p) in layout.iter().enumerate() {
        held[p] = i;
    }
    let mut out = Circuit::new(m, circuit.num_bits());
    let mut swaps = 0;
    for instruction in circuit.instructions() {
        if let Instruction::Gate { qubits, .. } = instruction.action() {
            if let [a, b] = qubits[..] {
                front += 1;
                let ahead = &pairs[front..(front + lookahead).min(pairs.len())];
                let distance = |p: usize, q: usize| topology.distance(p, q);
                let mut d = distance(layout[a], layout[b])
                    .ok_or(Error::NotConnected(layout[a], layout[b]))?;
                while d > 1 {
                    let (p, q) = best_swap(topology, &layout, &held, a, b, d, ahead);
                    out.gate(Gate::Swap, &[p, q])?;
                    swaps += 1;
                    held.swap(p, q);
                    layout[held[p]] = p;
                    layout[held[q]] = q;
                    d -= 1;
                }
            }
        }
        out.add(relabel(instruction, &layout))?;
    }
    Ok(Routed {
        circuit: out,
        start: start.to_vec(),
        end: layout,
        swaps,
    })
}

/// The swap that brings program qubits `a` and `b`, `d` apart, one step closer and leaves the
/// gates `ahead` closest. See the module documentation.
fn best_swap(
    topology: &Topology,
    layout: &[usize],
    held: &[usize],
    a: usize,
    b: usize,
    d: usize,
    ahead: &[(usize, usize)],
) -> (usize, usize) {
    let far = topology.num_qubits();
    let distance = |p: usize, q: usize| topology.distance(p, q).unwrap_or(far);
    let mut best: Option<(f64, (usize, usize))> = None;
    for (mover, other) in [(a, b), (b, a)] {
        let from = layout[mover];
        for &to in topology.neighbours(from) {
            if distance(to, layout[other]) != d - 1 {
                continue;
            }
            // Where each program qubit would stand after swapping `from` and `to`.
            let (i, j) = (held[from], held[to]);
            let place = |k: usize| {
                if k == i {
                    to
                } else if k == j {
                    from
                } else {
                    layout[k]
                }
            };
            let (cost, _) = ahead.iter().fold((0.0, 1.0), |(sum, weight), &(x, y)| {
                (
                    sum + weight * distance(place(x), place(y)) as f64,
                    weight * ROUTING_LOOKAHEAD_DECAY,
                )
            });
            if best.is_none_or(|(lowest, _)| cost < lowest) {
                best = Some((cost, (from, to)));
            }
        }
    }
    best.expect("a qubit d > 1 away has a neighbour one step closer")
        .1
}

/// `instruction` with each program qubit `i` replaced by the physical qubit `layout[i]`.
fn relabel(instruction: &Instruction, layout: &[usize]) -> Instruction {
    match instruction {
        Instruction::Gate { gate, qubits } => Instruction::Gate {
            gate: gate.clone(),
            qubits: qubits.iter().map(|&q| layout[q]).collect(),
        },
        Instruction::Measure { qubit, bit } => Instruction::Measure {
            qubit: layout[*qubit],
            bit: *bit,
        },
        Instruction::Reset { qubit } => Instruction::Reset {
            qubit: layout[*qubit],
        },
        Instruction::Wait { qubit, seconds } => Instruction::Wait {
            qubit: layout[*qubit],
            seconds: *seconds,
        },
        Instruction::Sync { qubits } => Instruction::Sync {
            qubits: qubits.iter().map(|&q| layout[q]).collect(),
        },
        Instruction::When {
            condition,
            instruction,
        } => Instruction::When {
            condition: condition.clone(),
            instruction: Box::new(relabel(instruction, layout)),
        },
    }
}

#[cfg(test)]
#[path = "../../tst/transpile/route_tests.rs"]
mod tests;
