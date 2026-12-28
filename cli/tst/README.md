# `cli/tst/` — the runner's tests

> **Purpose:** The tests of [`../src/`](../src/README.md), one file per source file.
> **Edit here to:** add or change a test of the runner.
> **Not here:** the code under test, in [`../src/`](../src/README.md).

Each `<module>_tests.rs` is pulled into its module by a stub at the end of the source file
(`#[path = "../tst/<module>_tests.rs"]`), as in the library. The tests run on texts, not files.

| File | Job |
| --- | --- |
| `options_tests.rs` | A program alone runs ideally and exactly with the stated defaults; every option read in any order; each mistake (a missing value, an unknown engine or option, a second program, no program, zero shots, `--transpile` without a device, an unknown chip shape, `--chip` with `--device`) named; `--transpile` read; `--chip` read, implying fitting, with `--circuit`; the experiment with its defaults, its options and its mistakes. |
| `experiment_tests.rs` | A GHZ state of 1 to 8 qubits fully coherent when fresh, and after the wait exactly `e^(−n·t/T2)` (exact engine), its logarithm `n` times one qubit's; blind to a 20 kHz `ZZ` coupling that turns a product state's `⟨X⟩` by `cos(ζt/2)` on the same device; the trajectory engine within five standard errors at 4, 10 and 16 qubits; the table's rows, and where the exact engine stops. Ignored, needing a GPU: the GPU engine within five standard errors at 12 and 22 qubits. |
| `run_tests.rs` | A Bell pair printed exactly: its two outcomes, and only its `Z⊗Z` correlation left after measuring; the unmeasured pair with `⟨X⊗X⟩ = 1`, `⟨Y⊗Y⟩ = −1`; a device file of 10% misreads giving 0.41, 0.41, 0.09, 0.09; trajectory estimates within five standard errors of the exact ones, with the printed error `√(p̂(1 − p̂)/N)`; bits printed in the order declared; only the likeliest outcomes printed, the rest summed; the printed numbers the exact engine's own; every error at its file and place; a program of three qubits that all interact, fitted to a line that runs only `rz`, `rx` and `cz`: placed with `b` in the middle, one swap, and the same outcomes and expectations as the ideal run, though its qubits moved; a GHZ state on a grid designed for it, whose printed frequencies give each printed coupler's `ZZ` again by the physics layer's formula, and whose likeliest outcomes are still `0000` and `1111`; teleportation fitted to a line, printed as a circuit of `rz`, `rx`, `cz` between neighbours only, with its measurements and conditioned corrections, and unfitted on the program's own names. One test needs a GPU and is ignored: the GPU engine prints what the CPU trajectory engine prints, from the same seed. |

Run the GPU test whenever `../src/` or `../../gpu/` changes:

```bash
cargo test --release -p quantum-run -- --ignored
```

## Shown to bite

Each break was made on purpose, the tests run, and the code restored (2026-12-12):

- **Bits printed in reverse order:** `bits_are_printed_in_the_order_they_were_declared` fails.
- **The GHZ prediction without its `n`** (`e^(−t/T2)` at every size): the decay, `ZZ` and
  trajectory tests of `experiment_tests.rs` fail.
- **The experiment's device written without its coupling:** `a_ghz_state_is_blind_to_zz_coupling`
  fails, at the product state that should feel it.
- **A designed chip's `ZZ` printed beside the wrong couplers** (2026-12-27):
  `a_designed_chip_prints_a_plan_whose_coupling_follows_from_its_frequencies` fails. On a heavy
  hexagon it did not, every coupler there having the same `ZZ`, so the test uses a grid, whose
  couplers differ.
- **The fitted circuit printed with its qubits renamed one along** (2026-12-27):
  `the_printed_circuit_is_the_fitted_one_in_native_gates_between_coupled_qubits` fails.
- **A sampled run's standard errors computed as if from one shot:**
  `sampled_outcomes_lie_within_five_standard_errors_of_the_exact_ones` fails.
