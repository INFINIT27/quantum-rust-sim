# `src/` — the crate root

> **Purpose:** The module tree and public exports (`lib.rs`), the one error type (`error.rs`), and
> the tolerances every layer shares (`constants.rs`).
> **Edit here to:** add an error, export a new public item, change a shared tolerance.
> **Not here:** each layer's code and limits, in its own directory:
> [`physics/`](physics/README.md), [`linalg/`](linalg/README.md), [`circuit/`](circuit/README.md),
> [`noise/`](noise/README.md), [`engine/`](engine/README.md), [`lang/`](lang/README.md),
> [`transpile/`](transpile/README.md), [`chip/`](chip/README.md).

## What lives here

| File | Job |
| --- | --- |
| `lib.rs` | Declares the layers, exports the public API, and holds the crate documentation with a worked example (run as a doc test). |
| `error.rs` | `Error`, which every fallible call returns (including `Error::Program`, a mistake in program text at a line and column, `Error::CannotSynthesize`, a gate a device's natives cannot make, and `Error::NoFrequencyPlan`, a chip whose frequencies cannot all be kept apart), and the `finite`, `within` and `positive` checks the constructors share. |
| `constants.rs` | The tolerances checked by more than one layer. |

## Constants

| Constant | Value | Why |
| --- | --- | --- |
| `UNITARY_TOLERANCE` | `1e-10` | Far above the rounding of matrices built in `f64`, far below a mistyped entry. |
| `KRAUS_TOLERANCE` | `1e-10` | The same, for `Σ K†K = I`. |
| `PROBABILITY_TOLERANCE` | `1e-9` | Accepts decimal probabilities that add up to one up to rounding; rejects a mistyped one. |

## Rules

- Layers depend downwards only: `engine` → `noise` → `circuit` → `linalg`, with `physics` used by
  `noise`, `lang` above `circuit` (it compiles text into a `Circuit`; device files also read
  `noise` and `physics`), and `transpile` above `engine` and `noise` (it reads a `Device` and builds
  unitaries with the engine's kernel), and `chip` above `noise` and `physics` (it works out a
  `Device` from a chip's layout and frequencies).
  `noise` reuses `circuit::gate::check_unitary`; nothing below reads anything above.
- One error type for the crate. Every public item is documented (`#![warn(missing_docs)]`).

## Tests

In [`../tst/`](../tst/README.md), one directory per layer, wired in by `#[path]` stubs.
`tst/support.rs` holds the helpers they share, declared in `lib.rs` under `#[cfg(test)]`.

## Adding a file here

Only what concerns the whole crate. A new layer gets its own directory, `mod.rs`, `README.md` and
`tst/` mirror, and a row in [`../README.md`](../README.md).
