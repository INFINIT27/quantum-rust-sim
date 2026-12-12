# `gpu/src/` — the GPU engine's kernels and engine

> **Purpose:** The state vector on the GPU, the compute shaders that change it and sum over it,
> and the trajectory engine built on them.
> **Edit here to:** change a kernel, how work is cut between threads, or how a run steps through
> a program.
> **Not here:** the CPU kernels and engines this one mirrors, in
> [`../../src/engine/`](../../src/engine/README.md); the tests, in [`../tst/`](../tst/README.md).

## Files

| File | Job |
| --- | --- |
| `lib.rs` | Declares the modules and exports `GpuTrajectories`, `GpuRun`, `Gpu`, `GpuState`, `GpuError`. |
| `constants.rs` | `APPLY_WORKGROUP_SIZE`, `REDUCE_WORKGROUP_SIZE`, `REDUCE_WORKGROUPS`: how work is cut between threads. |
| `kernels.wgsl` | The compute shaders: `apply_one`, `apply_two`, `reduce` (a local state or a Pauli expectation). |
| `kernels.rs` | Opening the GPU, the state buffer, dispatching each kernel and reading sums back. Derives the indexing, the reproducible sums and the precision. |
| `engine.rs` | `GpuTrajectories`: the CPU trajectory engine's algorithm and random draws, with every pass over the state on the GPU, renormalising at each measurement and noise step. |

## Constants

In `constants.rs`, each with why its value, what uses it and what breaks if it changes. They are
filled into `kernels.wgsl`'s `{NAME}` placeholders when the shader is built, so the shader and
the dispatches cannot disagree. Fixed numbers of the layout (ten terms per sum, eight bytes per
amplitude, the size of `Params`) are marked `ALGORITHM CONSTANT` where they are used.

## Rules

- Every pass over the state is a kernel; the CPU reads back only sums of a few numbers, never the
  state, during a run.
- Sums are cut the same way whatever the state's size and finished in `f64` on the CPU, in order,
  so a run depends only on its seed.
- A run takes its random draws in the CPU engine's order, so both engines make the same choices
  from the same seed.

## Adding a file here

A new kernel goes in `kernels.wgsl` with its dispatch and derivation in `kernels.rs`, and a test
against the library's CPU version in `../tst/kernels_tests.rs`.
