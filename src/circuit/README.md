# `src/circuit/` — gates, circuits, and timing

> **Purpose:** What the language compiles into: the gate set, each matrix derived from the
> Schrödinger equation; the checked `Circuit` of instructions (gate, measure, reset, wait, sync,
> and `when` for classical feedback); and the layout of a circuit in time.
> **Edit here to:** add a gate or an instruction, change how instructions are laid out in time.
> **Not here:** noise, and how time becomes noise, in [`../noise/`](../noise/README.md). Running a
> circuit, in [`../engine/`](../engine/README.md).

## What lives here

| File | Job |
| --- | --- |
| `mod.rs` | Declares the layer and exports its types. |
| `gate.rs` | `Gate` and `GateKind`: Paulis, `H`, `S`, `T` and inverses, `Phase(φ)`, rotations about X, Y, Z or any axis, `CNOT`, `CZ`, `ControlledPhase(φ)`, `SWAP`, and any 1- or 2-qubit unitary. The rotation's closed form is derived from the Schrödinger equation in the module doc. |
| `circuit.rs` | `Instruction` (gate, measure, reset, wait, sync, and `When`: a gate, measurement or reset run only if classical bits read given values) and `Circuit`, which checks every instruction as it is added. |
| `condition.rs` | `Condition`: terms `bit = value` that must all hold, read from the recorded bits; what classical feedback is. |
| `timing.rs` | `lay_out`: each instruction starts once its qubits are free, and once the classical bits it reads or writes are ready; `Sync` aligns. |

No `constants.rs`: the unitarity tolerance is shared (`../constants.rs`).

## Sources

The Schrödinger equation: E. Schrödinger, "Quantisierung als Eigenwertproblem", *Annalen der
Physik* 79, 361–376 (1926), doi:10.1002/andp.19263840404 (Wiley numbers the volume 384).

## Rules

- **Our conventions,** each reasoned in the code: qubit 0 is the least significant bit of a basis
  index (adding a qubit only adds a higher bit); a multi-qubit matrix lists its first qubit as the
  high bit; a controlled gate lists its control first; rotations are `exp(−i(θ/2)·n·σ)`, the
  evolution under a field along `n`.
- **A `Circuit` that exists is valid:** indices in range, distinct qubits per gate, finite angles
  and waits, unitaries checked when built.
- A circuit is the ideal computation; noise is added when it is compiled.

## Tests

`../../tst/circuit/`: every gate unitary; each rotation against the series for its exponential;
the fixed gates' defining relations; two-qubit gates on basis states; checks on instructions; and
the time layout.

## Adding a file here

Anything about the ideal circuit: a new instruction, or a transformation of circuits (later,
rewriting into a device's own gates). Nothing that knows about noise.
