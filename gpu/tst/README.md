# `gpu/tst/` — the GPU engine's tests

> **Purpose:** The tests of [`../src/`](../src/README.md), one file per source file.
> **Edit here to:** add or change a test of the GPU engine.
> **Not here:** the code under test, in [`../src/`](../src/README.md).

Each `<module>_tests.rs` is pulled into its module by a stub at the end of the source file, as in
the library (`#[path = "../tst/<module>_tests.rs"]`).

**They need a GPU, so every test here is `#[ignore]`d:** the GitHub runner has none, and a test
must always pass or always fail. Run them on a machine with one whenever `gpu/` changes:

```bash
cargo test --release -p quantum-gpu -- --ignored --skip measure_gpu_speed
```

| File | Job |
| --- | --- |
| `kernels_tests.rs` | Each kernel against the library's CPU kernel on the same random state: a matrix on every qubit and every ordered pair of six; the local state of each; five Pauli expectations with `X`, `Y` and `Z` factors. A 26-qubit state, too large for one row of workgroups, covered whole: `H` on every qubit gives `⟨X⟩ = 1`, `⟨Z⟩ = 0` and a two-qubit state of quarters. |
| `kernels_tests.rs`, in chunks | A six-qubit state cut into chunks of every size from one amplitude to the whole state: every gate on every qubit and ordered pair, every local state, and Pauli products with flips and signs on local and global qubits, against the CPU kernels. A 30-qubit state (8 GiB, several chunks): `H` on every qubit gives `⟨X⟩ = 1` and `⟨Z⟩ = 0` on local and global qubits, `⟨X₀X₂₉⟩ = 1`, and two-qubit states of quarters, global pairs included; 31 qubits refused. |
| `kernels_tests.rs`, decisions | A qubit that reads 1 with probability 0.3 beside two in an even superposition, whole and in chunks of one qubit: a measurement with draws on either side of 0.3 and of its readout's 0.1 records what the readout reads and keeps the right half at the right norm; a reset leaves `\|0⟩` and the record alone; amplitude damping, the second of two channels loaded, decays for a draw above 0.85 and otherwise leaves `(√0.7, √0.15)/√0.85`. |
| `engine_tests.rs` | Teleportation with feedback on a noisy three-qubit device: every outcome and three expectations within five standard errors of the exact engine; the same seed giving the same run twice and the CPU engine's counts exactly; its refusals (no shots, too many qubits or bits, an observable off the register); the same run with the state in chunks of one qubit, its counts equal to the CPU engine's and its expectations to the one-chunk run's; a program without conditions waiting for the GPU once per shot, and teleportation twice (`Gpu::waits`). Plus `measure_gpu_speed`, ignored, which feeds `../README.md`'s How fast. |

`F32_TOLERANCE` in each file is what `f32` rounding may add; `SIGMAS` is the library's five
standard errors.

## Shown to bite

Each break was made on purpose, the tests run, and the code restored (2026-12-11):

- **The two-qubit kernel's quadruple in the wrong order** (`2^a` and `2^b` swapped):
  `the_gpu_kernels_match_the_cpu_kernels_on_every_qubit_and_ordered_pair` and
  `local_states_and_expectations_on_the_gpu_match_the_cpu` fail.
- **The sum's tree starting a level too low** (half of each workgroup left out): the
  local-state test and `a_state_too_large_for_one_row_of_workgroups_is_still_covered_whole` fail.
- **The engine ignoring conditions:** `every_outcome_and_expectation_agrees_with_the_exact_engine`
  fails.

On 2026-12-26, for the state in chunks (each fails
`a_state_cut_into_chunks_of_every_size_matches_the_cpu_kernels` and
`a_state_cut_into_chunks_makes_the_same_run`; the 30-qubit test as noted):

- **A chunk's global signs not folded into its power of `i`:** all three fail.
- **A Pauli product's partner chunk taken as the chunk itself** (global flips ignored): the two
  fail; the 30-qubit test passes, since after `H` on every qubit all amplitudes are equal.
- **A member's global bits ignored** (every member in slot 0): all three fail.
- **Only the first dispatch's sums read back:** all three fail.

Later on 2026-12-26, for the choices made on the GPU:

- **The readout's error ignored by `decide`:**
  `decisions_on_the_gpu_follow_their_draws_and_renormalise_the_state`,
  `the_same_seed_gives_the_same_run_and_the_cpu_engines_draws`,
  `every_outcome_and_expectation_agrees_with_the_exact_engine` and
  `a_state_cut_into_chunks_makes_the_same_run` fail.
- **The first noise operator always chosen:** the same four fail.
- **`decide` adding up only the first of a local state's sums:** the decisions test and
  `a_state_cut_into_chunks_makes_the_same_run` fail. (The decisions test first passed this
  break, with every amplitude in the first chunk set; it now spreads the state over every chunk.)
- **The record never read before a condition:**
  `a_run_waits_for_the_gpu_only_where_the_cpu_must_know`, the same-seed test, the exact-engine
  test and the chunked run fail.
- **The record read after every measurement:** only the waits test fails, as it should: the
  results are right, only slower.
