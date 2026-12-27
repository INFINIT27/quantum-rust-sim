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

`measure_gpu_speed`, release build, NVIDIA GeForce RTX 4070 SUPER, on 2026-12-26; the library's
speed circuit (`../README.md`, How fast), one trajectory at a time, 200 shots below 20 qubits and
4 from there, each size run on its own. The CPU column was measured on 2026-12-11, except 12
qubits (2026-12-26).

| Qubits | Operations | GPU | CPU (16 threads) |
| --- | --- | --- | --- |
| 12 | 82 | 0.88 ms | under 0.5 ms |
| 16 | 110 | 1.5 ms | 4 ms |
| 20 | 138 | 9.0 ms | 36 ms |
| 24 | 166 | 124 ms | 1.35 s |
| 26 | 180 | 0.53 s | 8.0 s |
| 27 | 187 | 1.09 s | 17.4 s |
| 28 | 194 | 2.27 s (2 chunks) | 39 s |
| 29 | 201 | 4.7 s (4 chunks) | |
| 30 | 208 | 9.8 s (8 chunks) | |

Below about 20 qubits a trajectory's time is not its arithmetic but its trips between CPU and GPU:
a submission costs some tens of microseconds and a wait for a result about a hundred and fifty,
whatever the state's size. Until 2026-12-26 every measurement and noise step waited for its sum,
and a trajectory at 16 qubits took 10 ms (200 shots), slower than the CPU. Now the GPU makes those
choices itself and the CPU waits once per trajectory (`src/kernels.rs`, "Waiting only where the
CPU must know"), and a sum runs on only as many workgroups as its terms need. The GPU now wins
from about 14 qubits on this circuit; from about 20, its memory bandwidth sets the pace.

## Limits

- **30 qubits, the library's limit for a state vector.** One binding holds at most just under
  2 GiB on this GPU, `2²⁷` amplitudes, so a larger state is cut into chunks of that size, one
  buffer each (`src/kernels.rs` derives how a gate reaches across them). 30 qubits is 8 GiB of the
  card's 12 GB. A GPU without the memory refuses the state when it is made, as `TooManyQubits`
  with one qubit fewer as its limit. `Gpu::max_chunk_qubits` says what one buffer holds.
- **A condition waits for the GPU.** A `when` must read the record, so it costs a wait (about
  150 µs); a program with feedback in every round pays it every round.
- **`f32`.** WGSL has no 64-bit floats. Probabilities are right to about `10⁻⁶`, far below any
  run's statistical error; `src/kernels.rs` derives why rounding does not build up.
- **No averaged density matrix:** `run` gives counts and expectations, not the CPU engine's
  averaged `ψψ†`.
