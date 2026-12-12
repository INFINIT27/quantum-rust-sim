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
| `engine_tests.rs` | Teleportation with feedback on a noisy three-qubit device: every outcome and three expectations within five standard errors of the exact engine; the same seed giving the same run twice and the CPU engine's counts exactly; its refusals (no shots, too many qubits or bits, an observable off the register). Plus `measure_gpu_speed`, ignored, which feeds `../README.md`'s How fast. |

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
