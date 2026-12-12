# `tst/engine/` — tests for the engines

> **Purpose:** Unit tests for [`../../src/engine/`](../../src/engine/README.md): kernels against
> full matrices, and the trajectory engine against the exact one.
> **Edit here to:** test a kernel, a state type or an engine; change the speed measurement.
> **Not here:** the code under test, in [`../../src/engine/`](../../src/engine/README.md).

| File | Job |
| --- | --- |
| `kernel_tests.rs` | One- and two-qubit kernels against full operators on every qubit and ordered pair; the threaded path (15 qubits) against a plain loop; the local state against its definition on every qubit and ordered pair of five; fixed-block sums identical on 1 and 7 threads. |
| `state_tests.rs` | Size limits and normalisation; expectations against full matrices; measurement and collapse; reset; drawing one operator and renormalising. |
| `density_tests.rs` | `MρM†` and `Σ KρK†` against full matrices; reset and keeping an outcome; expectation, purity, overlap; reducing to some qubits and its order. |
| `exact_tests.rs` | An entangled pair; collapse in mid-circuit; merged histories; a bit's readout from the last qubit measured into it; expectations averaged over outcomes; limits. Classical feedback: teleportation delivers the state for every record (and without its corrections leaves the receiver mixed); active reset fails with probability `(f₀ + f₁)/2`, because the controller reads the recorded bit; a conditioned measurement splits only the histories it runs in. |
| `trajectories_tests.rs` | Every outcome, several expectations and the averaged state within five standard errors of the exact engine, on 3- and 4-qubit circuits with every kind of noise; the same for a circuit with every kind of conditioned op on the noisy device; the same seed bit for bit on 1 and 6 threads; limits; the ignored `measure_speed`. |

`SIGMAS` in `trajectories_tests.rs` is the allowed number of standard errors.

## Shown to bite: classical feedback

Each break was made on purpose, the tests run, and the code restored (2026-11-29):

- **The exact engine ignores conditions:** teleportation, active reset, the conditioned
  measurement, the skipped gate (`noise/model_tests.rs`) and feedback agreement all fail.
- **The exact engine records the true outcome** (readout error left out of the record): active
  reset, the readout-of-the-last-qubit test, the device-errors test and both agreement tests fail.
- **The trajectory engine ignores conditions:** `feedback_agrees_with_the_exact_engine` fails.

## Shown to bite: the local state written for two qubits

2026-12-11: inserting the two zero bits in the wrong order (the higher bit first) makes
`the_local_state_matches_its_definition` fail.

Wired in by `#[path]`
stubs (see [`../README.md`](../README.md)); a new file here mirrors a new file in `src/engine/`.
