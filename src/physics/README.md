# `src/physics/` — physical constants and thermal equilibrium

> **Purpose:** The physics the noise model rests on that is not quantum information: the exact SI
> constants, and the equilibrium population of a qubit at a temperature (the canonical
> distribution).
> **Edit here to:** add a physical constant or an equilibrium law.
> **Not here:** how a qubit relaxes towards that equilibrium, derived from the master equation, in
> [`../noise/`](../noise/README.md) (`relaxation.rs`).

## What lives here

| File | Job |
| --- | --- |
| `mod.rs` | Declares the layer. |
| `constants.rs` | `PLANCK_J_S`, `REDUCED_PLANCK_J_S`, `BOLTZMANN_J_PER_K`. |
| `thermal.rs` | `excited_population(frequency, temperature)`: `1/(1 + e^(hf/k_BT))`, derived in its doc comment. |

## Constants

Exact by definition, not tunable: BIPM, *The International System of Units (SI)*, 9th edition
(2019), Table 1, "The seven defining constants of the SI".

| Constant | Value |
| --- | --- |
| `PLANCK_J_S` | `6.626 070 15 × 10⁻³⁴ J s` |
| `BOLTZMANN_J_PER_K` | `1.380 649 × 10⁻²³ J/K` |

## Sources

- The canonical distribution: J. W. Gibbs, *Elementary Principles in Statistical Mechanics*,
  Charles Scribner's Sons, New York (1902). The chapter number cited in `thermal.rs` (IV) is from
  memory and has not been re-checked against the book.
- The SI values: the SI Brochure, as above, checked against BIPM documents on 2026-11-28.

## Rules

- Every constant is exact or cited; every formula is derived in its doc comment.
- SI units throughout, with the unit in each name.

## Tests

`../../tst/physics/`: the population ratio is the Boltzmann factor, the limits at zero and at
infinite temperature, and bad inputs rejected.

## Adding a file here

A physical law used by another layer, with its source cited in full and its use derived.
