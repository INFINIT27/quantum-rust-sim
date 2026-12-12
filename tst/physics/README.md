# `tst/physics/` — tests for the physics layer

> **Purpose:** Unit tests for [`../../src/physics/`](../../src/physics/README.md).
> **Edit here to:** test a constant, an equilibrium law, or the coupling between two qubits' levels.
> **Not here:** the code under test, in [`../../src/physics/`](../../src/physics/README.md).

| File | Job |
| --- | --- |
| `thermal_tests.rs` | The population ratio equals the Boltzmann factor at 5 GHz and 50 mK; zero when cold, one half when hot, no overflow when very cold; bad inputs rejected. |
| `coupling_tests.rs` | The perturbative `ZZ` shift against the exact levels of the same Hamiltonian (its one- and two-quantum blocks, the second solved by bisection): within `3·(g/gap)²` and the error shrinking fourfold each time `g` halves, as the next order of the series predicts; zero for evenly spaced levels both ways; growing as `g²` and symmetric in the two qubits; a coupling too strong for its gaps, equal frequencies and bad numbers refused. |

## Shown to bite

2026-12-11: dropping the `√2` of `a†|1⟩ = √2|2⟩` (`2g²` becoming `g²`) makes
`the_zz_shift_from_perturbation_theory_matches_the_exact_levels` fail.

No constants. Wired in by `#[path]` stubs (see [`../README.md`](../README.md)); a new file here
mirrors a new file in `src/physics/`.
