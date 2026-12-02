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
| `arithmetic.qsim` | `arithmetic` | `phi_add(b[], A)`, `c_phi_add`, `cc_phi_add`: adding a constant to a number held as phases, with no carries; `cc_add_mod(c1, c2, b[], anc, A, N)`: adding mod `N`, its sign bit and its helper; `c_mult_mod(c, x[], b[], anc, A, A_inverse, N)`: multiplying mod `N`, and uncomputation. Uses `controlled.cswap` and `fourier.qft`, `fourier.iqft`. |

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
phase by phase kickback, the Fourier form of every number on 1 to 4 qubits, adding as phases, the
modular adder, the modular multiplier).

## Adding a module

Add the `.qsim` file here and a row to `MODULES` in `../library.rs`. Derive every gate in its
comments, start the file with the `use` line that takes its gates, and add tests to
`library_tests.rs` that check each gate on every input of a small size.
