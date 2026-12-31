# quantum-sim

A quantum computer simulated on this machine, noise included, built from the physics up, and a
quantum programming language that compiles into it. The language has its syntax, parser and
compiler, with classical feedback (`when`). The quantum lab (`lab/`) is a desktop app that edits a
program, draws its circuit as it is typed, and runs it, ideal or noisy. A device file describes
the hardware as text, and `qsim` runs a program file on one from the command line.

Nothing here talks to hardware. The system is built from the ground up, from direct physics and
mathematics, so that it can be learned by building it. Every formula is derived in the
documentation of the code that uses it, from four laws, each cited to its original paper: the
Schrödinger equation, the Born rule, the Lindblad master equation, and the canonical (Gibbs)
distribution.

- **How to work here:** [`CONTRIBUTING.md`](CONTRIBUTING.md), the code of conduct. Changes reach
  `main` through pull requests, and GitHub runs the checks on each one
  ([`.github/workflows/rust.yml`](.github/workflows/rust.yml)).

https://github.com/user-attachments/assets/8589a553-74c8-43a8-b51c-eda872665403

## Use

Rust, with the toolchain pinned in `rust-toolchain.toml` (installed by `cargo` on first use).

```bash
cargo test                      # the tests
cargo test --release            # must pass too
cargo doc --no-deps --open      # the API, with a worked example on the front page
cargo test --release -- --ignored measure_speed --nocapture   # the speed measurement
cargo run --release -p quantum-lab                             # the quantum lab: write, draw, run
cargo test --release -p quantum-lab -- --ignored the_program_for_21   # Shor's circuit factoring 21
cargo run --release -p quantum-run -- lab/src/examples/teleport.qsim \
    --device cli/devices/three_qubit_chip.qdev            # a program on a device file
cargo run --release -p quantum-run -- experiment ghz --sizes 2,8,16,24,27   # every engine to its limit
```

The flow is program text → circuit → noise model → program → engine:

```rust
let circuit = lang::compile(source)?.circuit;   // or built in Rust with `Circuit::new`
let device = lang::read_device(device_text)?;   // a device file; or a `Device` built in Rust
let model = NoiseModel::for_device(device)?;   // or NoiseModel::none(), or built by hand
let program = model.compile(&circuit)?;         // gates and noise in time order
let exact = Exact.outcomes(&program)?;                                // up to 12 qubits
let sampled = Trajectories { shots: 10_000, seed: 1 }.outcomes(&program)?;   // up to 30
```

## Where things are

Every source directory has a `README.md` whose first paragraph says what it is for (**Purpose**),
what to change there (**Edit here to**), and what lives elsewhere (**Not here**).

| Directory | Go here to change |
| --- | --- |
| [`src/`](src/README.md) | Exports, the error type, tolerances shared by the layers |
| [`src/physics/`](src/physics/README.md) | Physical constants; a qubit's thermal equilibrium; the `ZZ` coupling from two qubits' levels |
| [`src/linalg/`](src/linalg/README.md) | Complex matrices and Pauli products |
| [`src/circuit/`](src/circuit/README.md) | Gates, circuits, the layout in time |
| [`src/noise/`](src/noise/README.md) | Channels, relaxation, readout, devices, compiling a noisy program |
| [`src/engine/`](src/engine/README.md) | The exact and trajectory engines and their kernels |
| [`src/transpile/`](src/transpile/README.md) | The back-end: placing a circuit on a chip, routing it with swaps, rewriting it in the chip's native gates, optimising it, and checking it still computes the same thing |
| [`src/chip/`](src/chip/README.md) | Designing the chip: a layout of qubits and couplers (line, ring, grid, heavy hexagon), a frequency for each qubit that collides with none near it, the yield once made, and the device it is |
| [`src/lang/`](src/lang/README.md) | The language: lexer, parser, compiler into circuits, and its library of gates (`use fourier.qft`); device files (`.qdev`), the hardware as text |
| [`tst/`](tst/README.md) | The tests, mirroring `src/` |
| [`lab/`](lab/README.md) | The quantum lab: a desktop app that edits, draws and runs programs |
| [`gpu/`](gpu/README.md) | The trajectory engine with its state on the GPU (up to 30 qubits on an RTX 4070 SUPER, the state cut into chunks beyond 27) |
| [`cli/`](cli/README.md) | `qsim`, the command-line runner: a program file on a device file, with any engine; example device files |

## What it simulates

| Imperfection | Physics | Where |
| --- | --- | --- |
| Energy loss and gain (`T1`), towards the thermal population | Master equation with decay and excitation; population from the canonical distribution | `noise/relaxation.rs`, `physics/thermal.rs` |
| Loss of phase (`T2 ≤ 2·T1`) | Master equation with pure dephasing | `noise/relaxation.rs` |
| Gate error | Depolarizing noise from the measured infidelity beyond relaxation, or from a published figure with relaxation's share taken out | `noise/device.rs`, `noise/channel.rs`, `noise/fidelity.rs` |
| Miscalibrated gates | Unitary errors | `noise/channel.rs` |
| Always-on coupling between neighbours | Schrödinger evolution under `(ħζ/4)·Z⊗Z`; `ζ` measured, or from the qubits' levels by perturbation theory | `noise/channel.rs`, `physics/coupling.rs` |
| Misread measurements, failed resets | Classical flip probabilities | `noise/readout.rs`, `noise/model.rs` |
| Idle time | Relaxation and coupling wherever a qubit waits, including through a conditioned instruction that is skipped | `noise/model.rs` |

Classical feedback (`when` in the language, `Instruction::When` in a circuit) acts on the recorded
bits, readout errors included, as a real controller does. It is taken to act the moment the
measurement ends.

Not yet: leakage out of the two qubit levels, noise with memory, correlated readout, and the
controller's feedback latency.

## The language

Wire-centred: a statement names a qubit, then what happens to it. The full description and
grammar are in [`src/lang/`](src/lang/README.md).

```text
qubit a, b, c
bit m0, m1, out
a.ry(2pi/3)
b.h.cnot(c)
a.cnot(b).h
a => m0
b => m1
when m1 { c.x }
when m0 { c.z }
c.wait(200ns) => out
```

## How fast

`measure_speed`, release build, AMD Ryzen 7 7800X3D (8 cores, 16 threads), 32 GB, on 2026-12-11.
A layer of `H`, a chain of `CNOT`s and a layer of `RY`, each gate followed by noise, then every
qubit measured. One trajectory at a time, so each uses every core on its amplitudes. The GPU
column is the same circuit on the GPU engine ([`gpu/`](gpu/README.md)), NVIDIA GeForce RTX 4070
SUPER.

| Qubits | Operations | CPU, per trajectory | GPU, per trajectory |
| --- | --- | --- | --- |
| 16 | 110 | 4 ms | 1.5 ms |
| 20 | 138 | 36 ms | 9.0 ms |
| 24 | 166 | 1.35 s | 124 ms |
| 26 | 180 | 8.0 s | 0.53 s |
| 27 | 187 | 17.4 s | 1.09 s |
| 28 | 194 | 39 s | 2.27 s |
| 30 | 208 | | 9.8 s |

From 24 qubits up, each operation passes over hundreds of megabytes and the time is set by memory
bandwidth, which the GPU has ten times more of. Below that, what counts is how often the CPU
waits for the GPU; the GPU engine makes its measurements and noise steps' choices on the card and
waits once per trajectory, so it wins from about 14 qubits (GPU column measured 2026-12-26). On 2026-11-28, before the
local-state sum was written separately for one and two qubits, the CPU took 9 ms, 79 ms, 2.1 s and
51 s at 16, 20, 24 and 28 qubits.

## License

MIT, see [`LICENSE`](LICENSE).
