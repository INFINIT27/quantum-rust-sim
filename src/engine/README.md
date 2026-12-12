# `src/engine/` — running a program

> **Purpose:** The two engines that run a `Program`, `Exact` (density matrix, no statistical
> error, up to 12 qubits; the reference) and `Trajectories` (random pure-state runs, up to 30
> qubits, the same result from the same seed on any thread count), the `Engine` trait they share,
> and the kernels both use.
> **Edit here to:** speed up a kernel, change a limit, add an engine,
> change what a run reports.
> **Not here:** what the noise is, in [`../noise/`](../noise/README.md). The same trajectory
> engine on the GPU, in [`../../gpu/`](../../gpu/README.md).

## What lives here

| File | Job |
| --- | --- |
| `mod.rs` | Declares the layer and exports its types. |
| `constants.rs` | The size limits and how work is divided between threads. |
| `kernel.rs` | A 2×2 or 4×4 matrix applied in place to chosen qubits; the state of one or two qubits alone, written separately for one and for two (the passes a run spends most time in); sums in fixed blocks. |
| `state.rs` | `State`: gates, measurement by the Born rule (the collapse a 2×2 matrix through the kernel), reset, expectation values, and one channel operator drawn at random (applied and renormalised in one pass). |
| `density.rs` | `Density`, stored as a state of `2n` qubits so the same kernels apply; channels, outcomes, reduction to some qubits, purity. |
| `backend.rs` | `Engine`, `Outcomes`, `Estimate`. |
| `exact.rs` | `Exact`: one density matrix per record of the classical bits, readout error included at each measurement (derived), merged when records agree; conditioned ops act on the histories whose record satisfies them. |
| `trajectories.rs` | `Trajectories`: one run per shot, one random stream per run; why the average is exact, derived; a conditioned op runs when the bits recorded so far satisfy it. |

## Constants

| Constant | Value | Why |
| --- | --- | --- |
| `MAX_STATE_QUBITS` | 30 | 16 GiB of amplitudes. |
| `MAX_DENSITY_QUBITS` | 12 | 256 MiB per density matrix, plus a copy per channel operator. |
| `MAX_EXACT_BITS` | 20 | An 8 MiB distribution. |
| `MAX_EXACT_ENTRIES` | 2²⁶ | 1 GiB across all measurement histories. |
| `NEGLIGIBLE_PROBABILITY` | `1e-14` | Drops histories that are zero up to rounding. |
| `PARALLEL_FROM_QUBITS` | 14 | Below this, one thread beats waking the pool. |
| `BLOCK` | 2¹² | 64 KiB per piece of work; also the length of a sum's fixed blocks. |
| `TRAJECTORIES_PER_TASK` | 64 | Runs added in order within one task. |

## Sources

The Born rule: M. Born, "Zur Quantenmechanik der Stoßvorgänge", *Zeitschrift für Physik* 37,
863–867 (1926), doi:10.1007/BF01397477 (checked on 2026-11-28). Everything else here is derived in
the doc comments.

## Rules

- **Same seed, same result.** Every sum over a state uses fixed blocks added in order; run `i`
  draws from ChaCha8 stream `i`; task totals are added in order. A test runs on 1 and 6 threads
  and compares bit for bit.
- **Both engines run the same `Program`** and report through `Engine`, so a test can compare them.
- **No full operators,** and safe Rust: threads get disjoint slices from `split_at_mut`.

## Tests

`../../tst/engine/`: kernels against full matrices, including on threads; the local state against its
definition on every qubit and ordered pair; both state types against
full-matrix algebra; the exact engine's histories and readout; the trajectory engine against the
exact one within five standard errors, its reproducibility, and an ignored speed measurement.

## Adding a file here

A new engine implements `Engine`, reads only `Program`, and gets a test that runs the noisy
circuits of `trajectories_tests.rs` and agrees with `Exact`.
