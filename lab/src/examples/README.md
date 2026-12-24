# `lab/src/examples/` — the lab's example programs

> **Purpose:** The programs the lab's "Load an example" list offers, in the `quantum-sim`
> language.
> **Edit here to:** add or change an example.
> **Not here:** the list and the code that compiles these into the binary, in `../examples.rs`;
> the language, in [`../../../src/lang/`](../../../src/lang/README.md).

Each file is a program with comments saying what it shows and what result to expect, ideal and on
the chip. They are compiled into the binary with `include_str!`, so nothing is read at run time.

Each opens with two lines starting with `##`: what the experiment is about, and what it should
give. The lab's Experiment panel shows them first, in larger text, with the `#` comment under
them (how it works) folded below. To the language both are comments.

| File | Job |
| --- | --- |
| `bell.qsim` | Two entangled qubits: `00` or `11`, half the time each. |
| `teleport.qsim` | Teleportation with corrections as classical feedback (`when`): `out` reads 1 three times in four. |
| `active_reset.qsim` | Measure and flip back; on the chip, a misread leaves the qubit at 1. |
| `ghz.qsim` | Five qubits entangled together, using a register. |
| `ramsey.qsim` | Loss of phase over 80 µs (`T2`) on the chip. |
| `bernstein_vazirani.qsim` | A hidden 4-bit string found in one query. |
| `adder_carries.qsim` | Adding with carries: `b ← a + b` on 3 bits, with `a` a superposition of 4 and 5 and `b = 3`, so the sum is 7 or 0 (8 wraps), each with its own `a`. The school method made reversible, from the library's `maj` and `uma`. The qubits are declared column by column, so the drawing shows three `maj` boxes stepping up the columns (each carry kept in `a`'s own qubit) and three `uma` boxes stepping back down (each sum bit written, each carry unmade). The helper returns to 0. On the chip: 0.35, with 42 two-qubit gates. |
| `adder_phases.qsim` | Adding in phases: the same sum with no carries, its inputs written with `set`. `qft` holds `b` as turns, six controlled phases from `a` add it (`π`, `π/2`, `π/4`: each bit of `a` turns each qubit of `b` above it; the rest would be whole turns), and `iqft` reads it back. On the chip: 0.68, with 12 two-qubit gates. |
| `subtract.qsim` | Subtracting: `b ← b − a` with `b = 3` and `a` 4 or 5 (written with `set`), giving 7 and 6, which are −1 and −2 in 3-bit arithmetic (two's complement). The method is the complement trick, drawn as X on `b`, the `ripple_add` box, and X on `b` again: flipping every bit gives `7 − x`, so `7 − ((7 − b) + a) = b − a`. On the chip: 0.41, against the carry adder's 0.35 with the same gates, because fewer of its qubits sit at 1 to decay. |
| `multiply.qsim` | Multiplying: `p ← a·b` with `a = 3` and `b` 2 or 3, giving 6 or 9 in 4 qubits, by the library's `mul`: shift-and-add, each add in phases. Why the product goes into a new register (multiplying in place by an even number cannot be undone). On the chip: 0.15 with 56 two-qubit gates, below the carry adder with 42, because phase noise (dephasing and ZZ coupling) turns the phases the number is held in; each cause measured with `qsim`. |
| `divide.qsim` | Dividing: 6 and 7 by 3 at once, giving quotient 2 with remainder 0 or 1, by the library's `divide`: restoring long division, one quotient bit per step from the top, the sign of each trial subtraction read from the top qubit and used to add it back. On the chip: 0.10, the deepest of the four operations. |
| `logic_gates.qsim` | A whole truth table in one run: `a` and `b` in superposition, then `and`, `or` (by De Morgan's law) and `xor` from the library's `logic`, each into a qubit of its own; each row a quarter of the time. Why a reversible gate keeps its inputs. On the chip: 0.73. |
| `compare.qsim` | Comparing: `a` in the even superposition of 0 to 3 against `b = 2`, with `less` and `equal`, each `a` with its own answers. A comparison as the carry of `NOT a + b`, taken away again after it is copied out. On the chip: 0.31. |
| `grover.qsim` | Grover's search for `w = 11` among 16, derived as two reflections making a turn by `2θ`, `sin θ = 1/4`. An oracle and a diffusion, each built on `cccphase` (a phase controlled by three qubits), taken from the library with `use controlled.cccphase`. Ideal: `w` with probability `sin²(7θ) = 0.9613` after three steps. On the chip: about 0.15, since the three steps hold 102 two-qubit gates. |
| `shor15.qsim` | Shor's algorithm factoring 15 with `a = 7`. Its own gates are `times7_mod15` and `times4_mod15`, derived as bit rotations and a NOT for this `N` only, taking the work register whole; the controlled swap, the inverse Fourier transform and `set` come from the language's library. Which counting qubit controls which power is derived so that the library's `iqft` reads `m` with no reversing. The program itself is phase estimation of multiplication by 7 mod 15 on three counting qubits. Peaks at `m = 0, 2, 4, 6`; the lab's Shor panel turns them into `3 × 5`. |

## Formatting a comment

The Experiment panel formats what it shows (`../prose.rs`): `` `name` `` is code, `**bold**` and
`*italic*` as usual, and wrapped lines are joined into paragraphs. A line starting with `- ` or
`1. ` is a list item, its further lines indented under it. Anything whose line breaks or columns
matter, such as a formula or a table, is indented by four spaces. Each `##` line keeps a line of
its own.

## Rules

- **Every example opens with `##` lines** saying what it is about and what to expect;
  `../../tst/app_tests.rs` checks that each has them.
- **What a comment promises, a test checks.** `../../tst/examples_tests.rs` compiles every example
  and runs each ideally on the exact engine, checking the result its comments state.

## Adding a file here

Add the `.qsim` file, opening with its `##` lines, a variant of `Example` in `../examples.rs` with its name and `include_str!`,
and a check of its promised result in `examples_tests.rs`.
