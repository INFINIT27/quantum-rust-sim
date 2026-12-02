# `lab/src/examples/` — the lab's example programs

> **Purpose:** The programs the lab's "Load an example" list offers, in the `quantum-sim`
> language.
> **Edit here to:** add or change an example.
> **Not here:** the list and the code that compiles these into the binary, in `../examples.rs`;
> the language, in [`../../../src/lang/`](../../../src/lang/README.md).

Each file is a program with comments saying what it shows and what result to expect, ideal and on
the chip. They are compiled into the binary with `include_str!`, so nothing is read at run time.

| File | Job |
| --- | --- |
| `bell.qsim` | Two entangled qubits: `00` or `11`, half the time each. |
| `teleport.qsim` | Teleportation with corrections as classical feedback (`when`): `out` reads 1 three times in four. |
| `active_reset.qsim` | Measure and flip back; on the chip, a misread leaves the qubit at 1. |
| `ghz.qsim` | Five qubits entangled together, using a register. |
| `ramsey.qsim` | Loss of phase over 80 µs (`T2`) on the chip. |
| `bernstein_vazirani.qsim` | A hidden 4-bit string found in one query. |
| `grover.qsim` | Grover's search for `w = 11` among 16, derived as two reflections making a turn by `2θ`, `sin θ = 1/4`. An oracle and a diffusion, each built on `cccphase` (a phase controlled by three qubits), taken from the library with `use controlled.cccphase`. Ideal: `w` with probability `sin²(7θ) = 0.9613` after three steps. On the chip: about 0.15, since the three steps hold 102 two-qubit gates. |
| `shor15.qsim` | Shor's algorithm factoring 15 with `a = 7`, written with custom gates, each from the ones above it: `toffoli` (from controlled phases), `cswap`, `times7_mod15` and `times4_mod15` (derived as bit rotations and a NOT, taking the work register whole), and `inverse_qft`, written with loops for a register of any size. The program itself is ten lines: phase estimation of multiplication by 7 mod 15 on three counting qubits. Peaks at `m = 0, 2, 4, 6`; the lab's Shor panel turns them into `3 × 5`. |

## Rules

- **What a comment promises, a test checks.** `../../tst/examples_tests.rs` compiles every example
  and runs each ideally on the exact engine, checking the result its comments state.

## Adding a file here

Add the `.qsim` file, a variant of `Example` in `../examples.rs` with its name and `include_str!`,
and a check of its promised result in `examples_tests.rs`.
