# `tst/transpile/` — tests for the back-end

> **Purpose:** Unit tests for [`../../src/transpile/`](../../src/transpile/README.md).
> **Edit here to:** test placement, routing, synthesis, optimisation or the equivalence check.
> **Not here:** the code under test, in [`../../src/transpile/`](../../src/transpile/README.md).

Every rewrite is checked the same way: the unitary of the circuit it produced against the unitary
of the circuit it was given, by `phase_distance`, which is zero exactly when they differ by a
global phase. Where measurements are involved, the exact engine's outcomes before and after.

| File | Job |
| --- | --- |
| `unitary_tests.rs` | A circuit's unitary equals the product of its gates' full operators built entry by entry; a global phase is invisible and a phase on one qubit, or a small turn (`1 − cos(ε/2)`), is not; only gates have a unitary; a layout's permutation moves each bit where it says, so a placed gate is the gate on the placed qubits. |
| `topology_tests.rs` | Breadth-first distances on a line, a ring (the shorter way round) and a grid (the Manhattan distance); every shortest path is a chain of neighbours as long as the distance; separate pieces are not connected; bad edges refused. |
| `synthesis_tests.rs` | Euler angles rebuild 200 random gates and the edge cases (`θ = 0`, `θ = π`); a gate that is one turn about X (`Rz(π)·Rx(θ)·Rz(−π) = Rx(−θ)`, and `X`) written as that one turn; a turn about one axis between quarter turns about another is a turn about the third; every gate the language makes, in five native sets, keeps its unitary and uses only natives; with `Rz` and `Rx` any one-qubit gate is at most three turns, and `T` one; a native gate is kept and a conditioned gate becomes conditioned pieces; natives that cannot make a gate say which. |
| `route_tests.rs` | A routed circuit is the program with its qubits moved (`V·P_start = P_end·U`) on a line, a ring and a grid, from the plain and the placed layout; every two-qubit gate after routing joins neighbours; looking ahead saves at least a quarter of the swaps on Grover on a line of five, and a single gate still costs `d − 1`; a gate `d` apart on a line costs `d − 1` swaps; placement puts qubits that interact side by side; teleportation across a line reads the same bits after routing and delivers its state. |
| `optimize_tests.rs` | Optimising keeps the unitary of random circuits and leaves no qubit four one-qubit gates in a row; a run of six gates becomes at most three turns, and `H·H` nothing; a self-inverse pair is cancelled only when nothing comes between; measurements, conditions and idles end a run. A swap then a `CNOT` (four `CZ`s) becomes two, two controlled phases (four) become two, and random circuits with `CZ` or `CNOT` natives never gain an entangling gate and keep their unitary; a measurement or a gate to a third qubit ends a run on a pair. |
| `two_qubit_tests.rs` | In the magic basis, random one-qubit gates of determinant 1 are real with determinant 1, and the core is diagonal with the phases of the table; 300 random two-qubit unitaries, products of one-qubit gates, cores whose `UᵀU` repeats a real part, and named gates (`CNOT` both ways, `CZ`, controlled phases, `SWAP`, `SWAP` then `CNOT`, the `iSWAP` core) rebuilt from their parts and from their circuits, on the qubits either way round; three `CNOT`s make 200 random cores, two when `b = 0`, one `CZ` for `c = ±π/4`; each gate's count of entangling gates: 0, 1 (`CNOT`, `CZ`, a `CNOT` between random turns), 2 (controlled phases, `SWAP` then `CNOT`, `iSWAP`), 3 (`SWAP`, random gates); non-unitary or wrong-sized input refused. |
| `transpile_tests.rs` | Grover's search fitted to a line of six that runs only `Rz`, `Rx` and `CZ` uses only those, between neighbours, and finds 11 with the same probability (0.9613); a GHZ star on a line adds at most three two-qubit gates per swap, and none on a chip joined all to all; the depth counts gates that run side by side once. |

## Shown to bite

2026-12-26, each break made on purpose and undone:

- `λ = −arg a + arg b` in place of `−arg a − arg b`: `euler_angles_rebuild_every_one_qubit_gate`
  fails.
- `Phase(+φ/2)` in place of `Phase(−φ/2)` on `x ⊕ y` in the controlled phase:
  `every_gate_in_every_native_set_keeps_its_unitary_and_uses_only_natives` fails.
- The layout not updated after a swap: `a_routed_circuit_is_the_program_with_its_qubits_moved`
  fails.
- One swap too few on each path: `after_routing_every_two_qubit_gate_joins_neighbours` fails.
- A fused run multiplied in the wrong order:
  `optimising_keeps_the_unitary_and_leaves_at_most_three_turns_in_a_row` fails.
- `CNOT`s cancelled in either order: `a_gate_twice_is_cancelled_only_when_nothing_comes_between`
  fails.
- `Re Tr(U†V)` in place of `|Tr(U†V)|`: `a_global_phase_is_invisible_and_any_other_difference_is_not`
  fails.
- Routing's look-ahead cost multiplied by zero (the plain rule):
  `looking_ahead_saves_swaps_on_grover_and_never_costs_more_on_a_gate` fails, 70 swaps both
  ways.
- Only `+t` tried for a single turn:
  `a_gate_that_is_one_turn_the_chip_has_is_written_as_that_turn` fails.

2026-12-27, the two-qubit decomposition:

- A phase of the magic basis changed (`i` to `−i` in `Φ₃`): the magic-basis, rebuild and count
  tests fail.
- `K₁`'s determinant not made `+1`: the rebuild and count tests fail (`SWAP` first).
- `Rx(−2b)` in place of `Rx(2b)` in the three-`CNOT` core: `three_cnots_make_any_core` fails.
- `H` in place of `S` for exchanging `a` and `b`: the rebuild test fails. (`S†` in place of `S`
  passes, rightly: it exchanges them too.)
- Equal eigenvalues of `Re(UᵀU)` not grouped: the rebuild test fails on the cores whose doubled
  phases pair up as `±φ`. (It passed until those gates had determinant 1: a global phase turns
  every eigenvalue and parts the pairs.)
- A run's gate on its qubits in reverse order taken as if in order: the pair-fusion test fails
  with `CNOT` natives (with only `CZ`, which is the same either way, it passed).

No constants. Wired in by `#[path]` stubs (see [`../README.md`](../README.md)); a new file here
mirrors a new file in `src/transpile/`.
