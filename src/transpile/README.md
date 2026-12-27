# `src/transpile/` — the back-end: fitting a circuit to a chip

> **Purpose:** Turning a circuit that uses any gate between any qubits into one a given device can
> run (its native gates, between coupled qubits only), and proving the two compute the same thing.
> **Edit here to:** change placement, routing, synthesis or optimisation; add a chip shape; check
> equivalence of circuits.
> **Not here:** the gates and circuits themselves, in [`../circuit/`](../circuit/README.md); the
> device's numbers, in [`../noise/`](../noise/README.md) (`device.rs`); running the result, in
> [`../engine/`](../engine/README.md).

These are the steps a chip designer's tools take for silicon, done for a quantum chip:

| Silicon | Here | File |
| --- | --- | --- |
| The die's wiring | The chip's coupling graph, distances and shortest paths | `topology.rs` |
| Placement | Which physical qubit holds each program qubit | `route.rs` |
| Routing | `SWAP`s inserted so every two-qubit gate joins neighbours | `route.rs` |
| Logic synthesis into a cell library | Every gate rewritten in the device's native gates | `synthesis.rs` |
| Netlist optimisation | Runs of one-qubit gates fused, pairs that undo each other removed, runs on a pair of qubits rebuilt with fewer entangling gates | `optimize.rs`, `two_qubit.rs` |
| Equivalence checking | The result's unitary against the original's, up to a global phase and the change of layout | `unitary.rs` |

## What lives here

| File | Job |
| --- | --- |
| `mod.rs` | `transpile(circuit, device)`: place, route, synthesise, optimise; `Transpiled` with the layouts, the swaps, and `Counts` (one- and two-qubit gates, depth) before and after; `natives(device)`; `Topology::of_device`. |
| `constants.rs` | The tunable values below. |
| `topology.rs` | `line`, `ring`, `grid`; `Topology`: neighbours, distance and a shortest path between every pair, by breadth-first search. |
| `route.rs` | `place` (greedy, by how often qubits interact, from the best first qubit) and `route` (each swap brings a gate's qubits one step closer, chosen by where it leaves the next gates); `route_with` sets how far it looks, `0` the plain rule. Why moving a state with swaps leaves the computation alone, and why a gate needs at least `d − 1` swaps. |
| `synthesis.rs` | `synthesize`, `euler_zyz`. Any one-qubit gate as `Rz·Ry·Rz` (Euler angles, derived), or as one turn if it is one about an axis the chip has; a turn about one axis from turns about the others; `CNOT`, `CZ`, controlled phase and `SWAP` from one entangling gate; any two-qubit unitary through `two_qubit.rs`. |
| `two_qubit.rs` | `parts`, `decompose`, `entangling_gates_needed`, `core`, `magic_basis`, `tensor_factors`. Any two-qubit gate as one-qubit gates around a core `N(a, b, c) = exp(i(a·X⊗X + b·Y⊗Y + c·Z⊗Z))` (the KAK decomposition), derived: the Bell states with chosen phases (the magic basis), where one-qubit gates are real rotations; `UᵀU` diagonalised to find the parts; the core from three `CNOT`s, two if one coordinate is zero, one for a `CNOT`'s, none for a product of one-qubit gates. |
| `optimize.rs` | `optimize`, `fuse_runs`, `cancel_pairs`, `fuse_pairs`. |
| `unitary.rs` | `circuit_unitary`, `phase_distance` (`1 − |Tr(U†V)|/D`, zero exactly for a global phase, by Cauchy–Schwarz), `layout_permutation`. |

## Constants

| Constant | Value | Why |
| --- | --- | --- |
| `MAX_UNITARY_QUBITS` | 10 | A whole unitary is `4ⁿ` entries; equivalence is a check on small circuits. |
| `SMALLEST_ANGLE_RAD` | `1e-12` | Far above the rounding of Euler angles, far below any turn a program means: smaller turns are dropped rather than put on the chip. |
| `ONE_TURN_TOLERANCE` | `1e-12` | How close a gate's entries must be to one turn about X or Y, once the global phase is removed, to be written as it: true turns come out within `1e-15` on any machine, other gates `1e-3` or more away. |
| `ROUTING_LOOKAHEAD_GATES` | 20 | The next gates routing weighs; the twentieth counts a millionth of the first. |
| `ROUTING_LOOKAHEAD_DECAY` | 0.5 | Each further gate counts half as much, so the next gate outweighs all the rest together. |
| `EIGENVALUE_TIE` | `1e-8` | Eigenvalues of `Re(UᵀU)` this close count as one: the eigenvectors' error (`1e-16/δ`) and lumping's (`δ`) balance near `√1e-16`. |
| `CORE_ZERO_TOLERANCE_RAD` | `1e-10` | A core coordinate this small is dropped to save entangling gates: true zeros come out right to `1e-14`, and dropping changes the gate by at most this much. |

## Sources

Nothing new is cited. Synthesis rests on the rotation gates of [`../circuit/`](../circuit/README.md)
(the Schrödinger equation); equivalence on the Born rule (a global phase changes no probability);
the rest is linear algebra and graph search, derived in the doc comments.

## Rules

- Every rewrite is an identity between matrices, derived where it is made, and checked by
  comparing unitaries in the tests.
- Every choice (placement, the path a swap takes) is a fixed rule on the circuit and the chip, so
  the same input always gives the same output.
- This layer sits above `engine` (it builds unitaries with the engine's kernel) and `noise` (it
  reads a `Device`); nothing below reads it.

## Limits

- **Routing is greedy.** Each swap is the best for the next twenty gates, never undone and never
  more than a gate's distance needs; a search over sequences of swaps could find fewer. Grover's
  search for 11 among 16 on a line of five takes 46 swaps (70 by the plain rule).
- **Runs are fused only on one pair at a time.** A run ends where a gate joins one of its qubits
  to a third; rewriting three qubits at once (a Toffoli's six `CNOT`s, say) would need a
  decomposition of `8×8` unitaries. Fusing pairs takes Grover's search on a line of five from 280
  `CZ`s to 246, and the ripple adder on a line from 95 to 80.

## Tests

[`../../tst/transpile/`](../../tst/transpile/README.md): every step against the unitary of the
circuit it started from, and the whole pipeline against the exact engine's outcomes.

## Adding a file here

A new step takes a circuit and returns one that computes the same thing (or says what it changed,
as routing's layouts do), with a test comparing unitaries.
