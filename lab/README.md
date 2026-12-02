# `lab/` — the quantum lab, a desktop app

> **Purpose:** A window to write a program in the `quantum-sim` language, see its circuit drawn as
> it is typed, and run it, ideal or on a noisy superconducting chip, with either engine.
> **Edit here to:** change the app: its window, its examples, its device presets, how circuits
> and results are drawn.
> **Not here:** the simulator and the language, in [`../src/`](../src/README.md). The app only
> uses them.

```bash
cargo run --release -p quantum-lab
```

A crate of its own in the workspace (`../Cargo.toml`), so the library keeps its general-tools-only
dependencies and only the app brings a window toolkit (`eframe`). It is a default member, so
`cargo test`, `cargo clippy` and `cargo doc` in the project root cover it.

## What lives here

| Path | Job |
| --- | --- |
| `Cargo.toml` | The crate: `quantum-sim` by path, and `eframe`. |
| [`src/`](src/README.md) | The model (program, diagram, devices, examples, runs) and the window. |
| [`tst/`](tst/README.md) | The tests, mirroring `src/`. |

## The window

- **Toolbar:** load an example, open a module of the language's library (the gates a program
  takes with `use module.gate`, with their derivations, read only), choose the device (ideal, or
  a superconducting chip) and the engine (exact, or trajectories with a shots slider), and Run.
- **Left:** the program editor. A program that does not compile shows its error with line and
  column. "Hide comments" shows the code alone, read only, to see what runs at a glance.
- **Right:** the circuit, redrawn on every edit, and the last run's outcomes as bars.
  - Classical bits are double lines. A `when` condition is a double line from the bit to the gate
    it controls.
  - A custom gate (`gate toffoli(x, y, t) { … }`) is one tall box across its qubits, named after
    the gate, with each wire marked by the parameter it fills. Stepping over it shows the state
    before and after the whole gate.
  - Outcomes from trajectories carry their standard error.

- **Shor's algorithm:** load "Shor: factoring 15" and Run. The panel under the outcomes reads
  each outcome as the counting register, finds the period by continued fractions and the factors
  by gcd, and says how often one run factors N. For a larger N, set N and a in the panel and
  press "Write Shor's circuit": the editor gets phase estimation of multiplication by a mod N,
  built from adders, for any N below 128 (13 qubits for 21, up to 17), and the run switches to
  the trajectory engine with 50 shots. Run it, and the panel factors N from its outcomes.
- **Steps:** click a column of the circuit, or use ◀ ▶, to see the register before and after that
  step, side by side, with what changed highlighted. For each qubit: P(1), its Bloch vector
  (⟨X⟩ ⟨Y⟩ ⟨Z⟩, which shows a phase change that P(1) cannot) and its purity (below 1 when it is
  entangled or noisy). Also the classical bits, and the basis states with their phases while the
  register is pure. "P(1) on the wires" writes each qubit's probability between the columns.
  The states are exact, averaged over measurement outcomes, on the chosen device, for programs of
  up to 8 qubits.

A run, and the working out of the steps, each happen on their own thread, so the window stays
responsive.

## Rules

- **The model is plain Rust.** Everything but `src/app.rs` and `src/main.rs` is free of `eframe`
  and tested without a window.
- **Everything quantum comes from `quantum-sim`.** The app derives nothing of its own. Its only
  numbers are the chip preset's, documented in `src/constants.rs`.
- The rules of [`../CONTRIBUTING.md`](../CONTRIBUTING.md) apply here too.

## Known gaps

- A run cannot be cancelled, only waited out.
- Devices are presets, not a device editor. Device files (not built yet) would let the lab
  load any hardware.
