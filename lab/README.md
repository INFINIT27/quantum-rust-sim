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

- **Toolbar:** load an example, save the program as an example of your own ("Save…"), open a
  module of the language's library (the gates a program takes with `use module.gate`, with their
  derivations, read only), open the Calculator, choose the device (ideal, or a superconducting chip) and the engine
  (exact, or trajectories with a shots slider), and Run.
- **Saved examples:** listed under "Saved" at the end of the examples menu, each with a Delete
  button that asks first. Each is a `.qsim` file, named after the example, in the lab's folder in
  the user's application data (`%APPDATA%\quantum-lab\examples` on Windows,
  `~/Library/Application Support/quantum-lab/examples` on macOS,
  `~/.local/share/quantum-lab/examples` elsewhere), so it can also be opened with any editor. The
  Save window shows the folder. Saving under a name already used asks before replacing it.
- **Left:** the program editor. A program that does not compile shows its error with line and
  column. "Hide comments" shows the code alone, read only, to see what runs at a glance.
- **Right:** the circuit, redrawn on every edit, and the last run's outcomes as bars.
  - Classical bits are double lines. A `when` condition is a double line from the bit to the gate
    it controls.
  - A custom gate (`gate toffoli(x, y, t) { … }`) is one tall box across its qubits, named after
    the gate, with each wire marked by the parameter it fills. Stepping over it shows the state
    before and after the whole gate.
  - Outcomes from trajectories carry their standard error.
  - **Experiment:** what the program is about, from its lines starting with `##` (comments to the
    language), in larger text; under it, folded, "How it works", the `#` comment at the top of
    the program; and after a run, each outcome read as one whole number per bit register.
    Comments are formatted: `` `code` ``, `**bold**`, `*italic*`, lists (`- `, `1. `), and lines
    indented by four spaces kept as typed.

- **Calculator:** type a sum such as `13 × 7`, `100 / 9`, `3 − 5` or `5 < 12` and press Enter.
  The lab writes a circuit for it from the library's `set`, `add`, `sub`, `mul`, `divide`, `less`
  and `equal`, each register just long enough that nothing wraps, puts it in the editor, and runs
  it on the trajectory engine. The window shows the answer worked out classically, what the
  circuit costs (qubits, instructions, two-qubit gates, and the share of runs on the chip that
  get through every two-qubit gate), and the answer read back from the run, with how often it
  came up. On the ideal device every shot gives the right answer; on the chip, most circuits
  beyond a few dozen two-qubit gates rarely do. Up to 17 qubits, so that a run on the chip takes
  under a minute.
- **Shor's algorithm:** load "Shor: factoring 15" and Run. The Shor panel appears under the
  outcomes, for this example and the circuits it writes, until another example is loaded. It
  reads each outcome as the counting register, finds the period by continued fractions and the
  factors by gcd, and says how often one run factors N. For a larger N, set N and a in the panel
  and press "Write Shor's circuit": the editor gets phase estimation of multiplication by a mod N,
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
