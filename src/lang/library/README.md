# `src/lang/library/` — the language's library of gates

> **Purpose:** The gates a program takes with `use module.gate`, written in the language itself,
> one module per file, each gate derived in its comments.
> **Edit here to:** add a gate to a module, add a module, improve a derivation.
> **Not here:** how `use` works and the table of modules, in `../library.rs` and `../compiler.rs`;
> programs that show one idea, in [`../../../lab/src/examples/`](../../../lab/src/examples/README.md).

Each file is compiled into the binary by `../library.rs` (`include_str!`), so programs need no
files at run time. A module holds `gate` definitions and `use` lines only: the compiler rejects
anything else in one.

| File | Module | Gates |
| --- | --- | --- |
| `controlled.qsim` | `controlled` | `ccphase(x, y, t, θ)` and `cccphase(x, y, z, t, θ)`, phases controlled by two and three qubits, from controlled phases by `x + y − x⊕y = 2xy`; `toffoli(x, y, t)`; `cswap(c, a, b)`. |
| `fourier.qsim` | `fourier` | `qft(b[])` and `iqft(b[])` on a register of any size: a number held as turns of `π·b/2ʲ` on qubit `j`, derived, and why our qubit order needs no swaps. |
| `arithmetic.qsim` | `arithmetic` | `set(q[], n)`: writes `n mod 2^len(q)` into a register at 0, one X per bit that is 1, bit `k` found as `(n % 2^(k+1) − n % 2^k)/2^k` and applied by a loop that runs once or not at all; a negative `n` as its two's complement. Adding one register to another and subtracting it, two ways. `add(a[], b[])` and `sub(a[], b[])` work in phases: `b ← b ± a`, where each bit of `a` turns qubit `j ≥ k` of `b` by `π/2^(j−k)`, with no helper qubit. `ripple_add(a[], b[], c)` and `ripple_sub` work with carries: `maj`, going up the columns, keeps each carry in `a`'s own qubit; `uma`, coming back down, writes the sum bit and clears the carry; subtraction goes through the complement. Comparing: `less(a[], b[], c, t)` flips `t` when `a < b`, the carry out of `NOT a + b`, worked out by `maj`, copied, and taken away again by `unmaj` (uncomputation); `equal` from two comparisons, as exactly one of `<`, `>`, `=` holds. Multiplying: `mul(a[], b[], p[])` adds `a·b` into `p`, shift-and-add in phases (`c_phi_add_at`: adding `b·2^i` controlled by `a[i]`), and why it cannot be done in place; `unmul(a[], b[], p[])` takes `a·b` out of `p` again, the same circuit with every turn negated (`c_phi_sub_at`), since the negated circuit of a diagonal of phases is its inverse. Dividing: `divide(r[], d[], q[])` leaves `r mod d` in `r` and writes `⌊r/d⌋` into `q`, by restoring long division: always subtract `d·2^i` (`phi_sub_at`), read the sign from the top qubit of `r`, add back when it went below zero. Then Shor's arithmetic: `phi_add(b[], A)`, `c_phi_add`, `cc_phi_add`: adding a constant to a number held as phases, with no carries; `cc_add_mod(c1, c2, b[], anc, A, N)`: adding mod `N`, its sign bit and its helper; `c_mult_mod(c, x[], b[], anc, A, A_inverse, N)`: multiplying mod `N`, and uncomputation. Uses `controlled.toffoli`, `controlled.cswap`, `fourier.qft`, `fourier.iqft` and `logic.not`. |
| `logic.qsim` | `logic` | Classical logic made reversible: each gate keeps its inputs and flips a third qubit by the answer, `t ← t ⊕ f(a, b)`. `not(q[])` flips a register; `and(a, b, t)` is a Toffoli; `or` and `nor` by De Morgan's law, `NOT (a OR b) = NOT a AND NOT b`; `xor` two CNOTs; `nand`, `xnor` one more X. `and_bits`, `or_bits`, `xor_bits` on each bit of two registers. Uses `controlled.toffoli`. |

## Sources

None: every gate is derived in its comments, from the built-in gates (`controlled_phase`, `cnot`,
`h`, `phase`, `x`), whose physics is in `../../circuit/gate.rs`.

## Rules

- **Each gate is derived where it is defined,** as the code of conduct asks of all code: a reader
  who knows the built-in gates can check every step.
- **A module depends only on modules, never on a program.** It is compiled apart, so a program
  cannot change what its gates mean.
- **No cycles.** A module that uses itself, directly or through others, is an error at the `use`.
- **A gate's name is unique across the library.** Programs import gates by name, so two modules
  defining `qft` could not both be imported. Not checked by the compiler; checked by
  `every_gate_of_every_module_can_be_imported_by_name`, which imports every gate of a module at
  once.

## Tests

`../../../tst/lang/library_tests.rs`: every gate imports; `use` takes only what it names; a library
gate keeps its own helpers whatever the program defines; the errors of `use`; and each gate on
every input against what its derivation says (Toffoli, controlled swap, the triply controlled
phase by phase kickback, the Fourier form of every number on 1 to 4 qubits, adding as phases, both
register adders and subtractors on every pair of 3-bit numbers and on a superposition, their
two-qubit gate counts against the derived ones, every logic gate on its truth table, `not` and the bitwise gates, `less` and `equal` on every pair of 3-bit numbers, `mul` on every pair of 2- and 3-bit numbers, `unmul` on every pair of 2-bit numbers and undoing `mul` on a superposition, `divide` for every dividend whose quotient fits, the gate counts of all four against the derived ones, the modular adder, the modular multiplier).

## The two adders on a noisy chip

The gate counts are derived in `arithmetic.qsim`: `(3n² − n)/2` two-qubit gates for the Fourier
adder and `14n` for the ripple adder, so the Fourier one is smaller up to 9 bits.

Both were run with `qsim` (2026-12-13) on this chip:

- every pair of qubits linked;
- `T1` 100 µs and `T2` 80 µs;
- two-qubit gates of 300 ns with a published 1% error;
- one-qubit gates of 30 ns with 0.1%;
- no readout error.

The table gives the probability of reading the right sum of `(2ⁿ − 3) + (2ⁿ − 2)`:

| Bits | Fourier `add` | Ripple `ripple_add` | Engine |
| --- | --- | --- | --- |
| 3 | 0.848 | 0.640 | exact |
| 4 | 0.716 | 0.504 | exact |
| 5 | 0.546 ± 0.008 | 0.382 ± 0.008 | trajectories, 4000 shots |
| 6 | 0.389 ± 0.008 | 0.298 ± 0.007 | trajectories, 4000 shots |

At these sizes, the adder with fewer gates wins. This chip leaves out two things that favour the
ripple adder:

- **Only neighbours are linked on a real chip.** The Fourier adder joins every qubit of `a` to
  most of `b`, which needs swaps there. The ripple adder only joins neighbouring columns.
- **A small error in every phase** hurts the Fourier adder's smallest turns, `π/2^(n−1)`, the
  most. The chip above has no such error.

The lab's chip (with readout errors and ZZ coupling between neighbours) shows a third thing: a
number held in phases is exposed to phase noise for as long as it stays in its Fourier form.
Multiplying 2-bit numbers with `mul` (56 two-qubit gates) finds the right product only 0.15 of
the time, against 0.35 for the 3-bit carry adder with 42, where gate errors alone would leave
0.57. Run with `qsim` on a copy of that chip (2026-12-14), turning off the ZZ coupling gives
0.21, making `T1` and `T2` very long 0.26, and removing gate errors 0.25: each takes a share. A
multiplier or divider built from the carry adder, which holds its numbers in bits, is not built
yet.

## Adding a module

Add the `.qsim` file here and a row to `MODULES` in `../library.rs`. Derive every gate in its
comments, start the file with the `use` line that takes its gates, and add tests to
`library_tests.rs` that check each gate on every input of a small size.
