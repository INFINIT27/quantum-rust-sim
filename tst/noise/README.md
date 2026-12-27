# `tst/noise/` — tests for the noise layer

> **Purpose:** Unit tests for [`../../src/noise/`](../../src/noise/README.md): each kind of noise
> against its derivation, and a device's timing against the textbook experiments.
> **Edit here to:** test a channel, relaxation, readout, a device's checks, or the noise model.
> **Not here:** the code under test, in [`../../src/noise/`](../../src/noise/README.md).

| File | Job |
| --- | --- |
| `relaxation_tests.rs` | The channel against the master equation integrated numerically (four regimes, cold and warm, `T2` below and at `2·T1`); against the derived populations and coherence; relaxing twice equals relaxing for the total time; every state ends at equilibrium; `T2 > 2·T1` rejected. |
| `channel_tests.rs` | Depolarizing noise against its definition on mixed states of one and two qubits; Pauli noise; the two-qubit Pauli layout; the coupling against the series for its exponential; zero weights dropped; malformed channels rejected; every channel preserves probability over its range (proptest). |
| `readout_tests.rs` | Recording, `scramble` against its definition, `unscramble` as its inverse, uninformative readout rejected. |
| `device_tests.rs` | A device's checks; links in either order; converted depolarizing noise has the asked-for fidelity on every state, as derived. A device from physics: each qubit's canonical population (the warmer one more excited), the `ZZ` coupling `2π·4/9 MHz` worked out by hand from the levels; a coupling to a missing qubit, one too strong for its detuning, a negative temperature and `T2 > 2·T1` refused. |
| `model_tests.rs` | Noise inserted where asked; on the exact engine, energy decay to the thermal population, Ramsey dephasing at `T2`, the coupling phase, a finished qubit relaxing until the end, and a device's gate, readout and reset errors; what a device cannot run refused; a conditioned gate that does not run still spending its slot, relaxing as a wait would. A skipped gate leaving its qubit idle and coupled to its idle neighbour (`⟨X₀⟩ = cos(ζt/2)`, and 1 when the gate runs, which on `|+⟩` changes nothing else); a skipped reset leaving its qubit to relax (`e^(−t/T1)`); a bit overwritten while its conditioned gate still runs not making the gate look skipped. |
| `fidelity_tests.rs` | The average fidelity against the average over 20 000 uniformly random states (Gaussian, normalised) for relaxation, depolarizing noise, random unitaries and the coupling; depolarizing noise's `1 − p(d − 1)/d`; the twirl of `Rz(θ)` a phase flip with `sin²(θ/2)` and of the coupling `Z⊗Z` with `sin²(ζt/4)`, keeping `F̄`, and Pauli noise its own twirl; the same rotation `N` times against its twirl `N` times, `(2/3)·sin²(Nθ/2)` against `(2/3)·(1 − (1 − 2p)^N)/2`, their ratio about `N`; one channel `then` another as the second applied to the first; the weight on doing nothing, `1 − p(1 − 1/d²)` for depolarizing noise and `cos²(θ/2)` for a turn, fixing `F̄ = (d·w + 1)/(d + 1)`; a program's chance of no error as the product of its bit flips' and its readout's, a little below the exact engine's right answer, and noise on a qubit nothing touches left out. |

`device_tests.rs` also: relaxation's average infidelity in closed form against its channel's, cold
and warm; a published gate error converted so the compiled program's total error is exactly the
published figure, for an `X` and for a `CNOT`, while passing it in unchanged counts relaxation
twice; a published error below relaxation's share refused.

## Shown to bite: fidelity and published errors

- **The weight on doing nothing over `d` instead of `d²`:**
  `the_weight_on_doing_nothing_fixes_the_average_fidelity` fails (2026-12-27).
- **Readout left out of a program's chance of no error, or noise on untouched qubits counted:**
  `a_run_with_no_error_is_a_product_and_is_a_little_below_the_right_answer` fails (2026-12-27).

2026-12-11:

- **The average fidelity without its `+ d`** (the `Tr(K†K)` terms): the random-state average,
  depolarizing and coherent-against-twirled tests fail.
- **The conversion ignoring relaxation:** `a_published_gate_error_is_not_counted_twice` and the
  refusal test fail.

## Shown to bite: skipped instructions

Each break was made on purpose, the tests run, and the code restored (2026-12-11):

- **A skipped gate's qubits stay busy for the coupling:**
  `a_skipped_gate_leaves_its_qubit_idle_and_coupled_to_its_neighbour` fails.
- **A skipped reset's qubit does not relax:** `a_skipped_reset_leaves_its_qubit_to_relax` fails.
- **No check for a bit overwritten mid-slot:**
  `a_bit_overwritten_during_a_conditioned_gate_does_not_unskip_it` fails (the pair couples for
  the second half of a gate that ran).

No constants. Wired in by `#[path]` stubs (see [`../README.md`](../README.md)); a new file here
mirrors a new file in `src/noise/`.
