# `tst/` — the tests

> **Purpose:** All test code, mirroring [`../src/`](../src/README.md) directory for directory,
> plus `support.rs`, the independent references the tests share.
> **Edit here to:** add or change a test or a shared helper.
> **Not here:** the code under test, in [`../src/`](../src/README.md).

Each `<layer>/<module>_tests.rs` is pulled into its module by a stub at the end of the source
file, so it sees the module's private items through `super::*`:

```rust
#[cfg(test)]
#[path = "../../tst/<layer>/<module>_tests.rs"]
mod tests;
```

`Cargo.toml` sets `autotests = false`; there are no separate integration-test binaries yet.

## What lives here

| Path | Job |
| --- | --- |
| `support.rs` | Seeded random states and unitaries (of any size, by Gram–Schmidt), full operators built entry by entry, the matrix exponential by its series, and fourth-order Runge–Kutta integration of the master equation. None of it uses the code under test. |
| `physics/` | Tests for `src/physics/`. |
| `linalg/` | Tests for `src/linalg/`. |
| `circuit/` | Tests for `src/circuit/`. |
| `noise/` | Tests for `src/noise/`, including the textbook experiments on the exact engine. |
| `engine/` | Tests for `src/engine/`, including the trajectory engine against the exact one, with and without classical feedback. |
| `lang/` | Tests for `src/lang/`: the lexer, the parser and the compiler. |
| `transpile/` | Tests for `src/transpile/`: every step of the back-end against the unitary it started from. |
| `chip/` | Tests for `src/chip/`: layouts, collisions against exact levels, frequency plans, yield against a Gaussian integral, and shapes compared on a program. |

## Rules

- **Against our own derivations or an independent computation,** never a stored output: a closed
  form, the master equation integrated numerically, an exponential by its series, a full matrix,
  or the exact engine. Two independent routes to the same physics, compared.
- **Inputs set explicitly.** Every device, channel and circuit states its numbers.
- **Seeded.** Random inputs and trajectory runs use fixed seeds; statistical comparisons allow five
  standard errors.
- **Shown to bite.** The key comparisons were checked by breaking the code on purpose: a 1% error
  in `T2` fails the master-equation, derived-solution and Ramsey tests, and a biased operator draw
  fails both trajectory-against-exact tests. Classical feedback and the language were shown to
  bite the same way (`engine/README.md`, `lang/README.md`).
- One `#[ignore]`d test, `measure_speed`, measures rather than checks.

## Adding a file here

Mirror the source file's path, add the `#[path]` stub to the source file, and add a row to the
directory's `README.md`.
