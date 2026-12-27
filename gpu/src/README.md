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
| `constants.rs` | `APPLY_WORKGROUP_SIZE`, `REDUCE_WORKGROUP_SIZE`, `REDUCE_WORKGROUPS`: how work is cut between threads; `PARAM_SLOTS`: dispatches per submission. |
| `kernels.wgsl` | The compute shaders: `apply_one`, `apply_two` (a matrix given, or the one `decide` chose), `reduce` (a local state or a Pauli expectation), each reading the up to four chunks a dispatch binds; and `decide`, which adds up a sum's partial sums and makes a measurement's or noise step's choice from its draw, recording the outcome. |
| `kernels.rs` | Opening the GPU, the state in chunks, recording dispatches and sending them only when the CPU needs an answer, each with its own parameter slot. Derives the indexing, how a gate reaches across chunks (local and global qubits), why the CPU waits only where it must know, the reproducible sums and the precision. `Gpu::waits` counts the waits. |
| `engine.rs` | `GpuTrajectories`: the CPU trajectory engine's algorithm and random draws, with every pass over the state and every choice made from a sum on the GPU, renormalising at each measurement and noise step; it reads the record only before a condition and at the end of a run. |

## Constants

In `constants.rs`, each with why its value, what uses it and what breaks if it changes. They are
filled into `kernels.wgsl`'s `{NAME}` placeholders when the shader is built, so the shader and
the dispatches cannot disagree. Fixed numbers of the layout (ten terms per sum, eight bytes per
amplitude, the size of `Params`) are marked `ALGORITHM CONSTANT` where they are used.

## Rules

- Every pass over the state is a kernel, and so is every choice made from a sum; during a run the
  CPU reads back only the record, and only where a condition or the end of a run needs it.
- A sum is cut the same way whenever it covers the same number of terms, and finished in a fixed
  order (in `f64` on the CPU, or in `f32` by `decide`), so a run depends only on its seed.
- A state larger than one binding is cut into chunks, and every kernel works on any cut: a state
  in many chunks must give what it gives in one, which `../tst/` checks for every chunk size.
- A run takes its random draws in the CPU engine's order, so both engines make the same choices
  from the same seed.

## Adding a file here

A new kernel goes in `kernels.wgsl` with its dispatch and derivation in `kernels.rs`, and a test
against the library's CPU version in `../tst/kernels_tests.rs`.
