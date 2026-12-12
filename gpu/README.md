# `gpu/` — the trajectory engine on the GPU

> **Purpose:** The CPU trajectory engine's algorithm with the state vector on the GPU, as
> `GpuTrajectories`, an `Engine` like the library's two.
> **Edit here to:** change how the GPU applies gates or sums over the state, or the engine's limits.
> **Not here:** the simulator, the noise and the CPU engines, in [`../src/`](../src/README.md).
> This crate only runs their programs.

A crate of its own in the workspace (`../Cargo.toml`), so the simulator library keeps its
general-tools-only dependencies and only this crate talks to a GPU (through `wgpu`, the same
version the lab's window toolkit brings). It is a default member, so `cargo test`, `cargo clippy`
and `cargo doc` in the project root cover it.

```rust
use quantum_gpu::GpuTrajectories;
use quantum_sim::Engine;

let gpu = GpuTrajectories::new(1000, 7)?; // 1000 shots from seed 7
let outcomes = gpu.outcomes(&program)?;
```

## What lives here

| Path | Job |
| --- | --- |
| `Cargo.toml` | The crate: `quantum-sim` by path, `wgpu`, and `rand`/`rand_chacha` for the CPU engine's random streams. |
| [`src/`](src/README.md) | The kernels and the engine. |
| [`tst/`](tst/README.md) | The tests, mirroring `src/`. They need a GPU, so they are ignored by default. |

## How fast

`measure_gpu_speed`, release build, NVIDIA GeForce RTX 4070 SUPER, on 2026-12-11; the library's
speed circuit (`../README.md`, How fast), one trajectory at a time.

| Qubits | Operations | GPU | CPU (16 threads) |
| --- | --- | --- | --- |
| 16 | 110 | 11 ms | 4 ms |
| 20 | 138 | 14 ms | 36 ms |
| 24 | 166 | 124 ms | 1.35 s |
| 26 | 180 | 0.57 s | 8.0 s |
| 27 | 187 | 1.07 s | 17.4 s |

Small states are faster on the CPU: each sum ends with a read back, which costs a fraction of a
millisecond whatever the state's size. From about 20 qubits the GPU's memory bandwidth wins.

## Limits

- **27 qubits on this GPU.** A state is one storage buffer of `2ⁿ` amplitudes of 8 bytes, and
  this GPU binds at most just under 2 GiB, which 28 qubits (exactly 2 GiB) exceeds. More needs the
  state split over several buffers, not built yet. `Gpu::max_qubits` says what the GPU in use allows.
- **`f32`.** WGSL has no 64-bit floats. Probabilities are right to about `10⁻⁶`, far below any
  run's statistical error; `src/kernels.rs` derives why rounding does not build up.
- **No averaged density matrix:** `run` gives counts and expectations, not the CPU engine's
  averaged `ψψ†`.
