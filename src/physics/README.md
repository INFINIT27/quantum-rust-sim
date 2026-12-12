# `src/physics/` — physical constants, thermal equilibrium, and coupled levels

> **Purpose:** The physics the noise model rests on that is not quantum information: the exact SI
> constants, the equilibrium population of a qubit at a temperature (the canonical
> distribution), and the `ZZ` coupling two qubits get from their levels.
> **Edit here to:** add a physical constant, an equilibrium law, or a property of a device worked
> out from what its qubits are.
> **Not here:** how a qubit relaxes towards that equilibrium, derived from the master equation, in
> [`../noise/`](../noise/README.md) (`relaxation.rs`); building a `Device` from these, in
> [`../noise/`](../noise/README.md) (`device.rs`).

## What lives here

| File | Job |
| --- | --- |
| `mod.rs` | Declares the layer. |
| `constants.rs` | `PLANCK_J_S`, `REDUCED_PLANCK_J_S`, `BOLTZMANN_J_PER_K`; and `MAX_COUPLING_TO_GAP`, the one tunable value. |
| `thermal.rs` | `excited_population(frequency, temperature)`: `1/(1 + e^(hf/k_BT))`, derived in its doc comment. |
| `coupling.rs` | `zz_shift_hz`: the `ZZ` coupling of two qubits joined by exchange, `2g²(α_A + α_B)/((Δ + α_A)(Δ − α_B))`, derived by second-order perturbation theory from the levels of two uneven ladders. Why it vanishes for evenly spaced levels, and when the series holds. |

## Constants

Exact by definition, not tunable: BIPM, *The International System of Units (SI)*, 9th edition
(2019), Table 1, "The seven defining constants of the SI".

| Constant | Value |
| --- | --- |
| `PLANCK_J_S` | `6.626 070 15 × 10⁻³⁴ J s` |
| `BOLTZMANN_J_PER_K` | `1.380 649 × 10⁻²³ J/K` |

Tunable:

| Constant | Value | Why |
| --- | --- | --- |
| `MAX_COUPLING_TO_GAP` | 0.1 | The largest `g/gap` for which the perturbative `ZZ` shift is given; its error is about `2·(g/gap)²`, two percent at the limit. |

## Sources

- The canonical distribution: J. W. Gibbs, *Elementary Principles in Statistical Mechanics*,
  Charles Scribner's Sons, New York (1902). The chapter number cited in `thermal.rs` (IV) is from
  memory and has not been re-checked against the book.
- The SI values: the SI Brochure, as above, checked against BIPM documents on 2026-11-28.
- The coupling rests on the Schrödinger equation (see [`../circuit/README.md`](../circuit/README.md)):
  the perturbation series, the ladder weights and the shift are derived in `coupling.rs`, with no
  other source. The model (each qubit an uneven ladder, joined by exchange) is stated there, with
  `ω`, `α` and `g` as measured inputs.

## Rules

- Every constant is exact or cited; every formula is derived in its doc comment.
- SI units throughout, with the unit in each name.

## Tests

`../../tst/physics/`: the population ratio is the Boltzmann factor, the limits at zero and at
infinite temperature, and bad inputs rejected; the `ZZ` shift against the exact levels, its
error shrinking as `g²`, and zero for an even ladder.

## Adding a file here

A physical law used by another layer, with its source cited in full and its use derived.
