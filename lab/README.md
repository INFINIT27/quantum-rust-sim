# `lab/` — the quantum lab, a desktop app

> **Purpose:** A window to write a program in the `quantum-sim` language, see its circuit drawn as
> it is typed, and run it, ideal or on a noisy superconducting chip, on the exact engine or by
> trajectories (on the CPU, or on the GPU where there is one).
> **Edit here to:** change the app: its window, its examples, its device presets, how circuits
> and results are drawn.
> **Not here:** the simulator and the language, in [`../src/`](../src/README.md). The app only
> uses them.

```bash
cargo run --release -p quantum-lab
```

A crate of its own in the workspace (`../Cargo.toml`), so the library keeps its general-tools-only
dependencies and only the app brings a window toolkit (`eframe`). It runs on the GPU through the
workspace's GPU engine (`../gpu/`), whose `wgpu` is the version the window toolkit builds anyway. It is a default member, so
`cargo test`, `cargo clippy` and `cargo doc` in the project root cover it.

## What lives here

| Path | Job |
| --- | --- |
| `Cargo.toml` | The crate: `quantum-sim` and `quantum-gpu` by path, and `eframe`. |
| [`src/`](src/README.md) | The model (program, diagram, devices, examples, runs) and the window. |
| [`tst/`](tst/README.md) | The tests, mirroring `src/`. |

## The window

- **Toolbar:** load an example, save the program as an example of your own ("Save…"), open a
  module of the language's library (the gates a program takes with `use module.gate`, with their
  derivations, read only), choose the device (ideal, a superconducting chip, or the same chip in a line) and the engine
  (exact, or trajectories with a shots slider, on the CPU or on the GPU), and Run. The GPU is
  looked for in the background when the lab opens; its engine is listed once one is found, with
  the GPU's name in its hover text. It makes the CPU engine's draws from the same seed, so the
  same counts: a 22-qubit GHZ state, 2000 shots, took 19.5 s on an RTX 4070 SUPER and 282 s on the
  CPU (2026-12-26). Below about 15 qubits the CPU is faster.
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
  - **On the chip in a line,** which runs only `rz` (free), `rx` and `cz` between neighbours, as a
    real chip does, every program is fitted to the chip first: placed, routed with swaps,
    rewritten in those gates. "as fitted to the chip", beside the panel's title, draws the circuit
    that actually runs (each wire a physical qubit, `Q2: b` for the one holding `b` at the
    start), a map of the chip with where each program qubit started and ended, and the cost:
    swaps, gates and depth before and after, and the predicted chance of a run with no error.
    Grover's search there: 46 swaps, 102 two-qubit gates become 246, and the marked item is
    nearly lost in the noise.
  - **Chip design** (a toolbar button) opens a window that designs a chip as a layout tool shows a
    silicon design. Choose a shape (line, ring, grid, heavy hexagon) and size, and the figures:
    the frequency band, the anharmonicity, the coupling `g`, the `ZZ` budget and how far off a
    made chip may be. The window draws the chip: each qubit where it sits, shaded from blue (the
    bottom of the band) to orange (the top) with its frequency, each coupler with its `ZZ` in kHz,
    and the pair that sets the margin in yellow. It says the margin before the nearest collision,
    the worst `ZZ` and the yield. "Make a chip" draws one chip as made, off its plan by the
    scatter, with its collisions in red. "Run programs on this chip" selects it as the device
    ("Designed chip"): programs are fitted to it, as large as they need, and run on it, and
    changing the figures changes the chip they run on.
  - **Experiment:** what the program is about, from its lines starting with `##` (comments to the
    language), in larger text; under it, folded, "How it works", the `#` comment at the top of
    the program; and after a run, each outcome read as one whole number per bit register.
    Comments are formatted: `` `code` ``, `**bold**`, `*italic*`, lists (`- `, `1. `), and lines
    indented by four spaces kept as typed.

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
- On the chip in a line, the step view does not follow the fitted circuit; it follows programs
  as written, on the other devices.
