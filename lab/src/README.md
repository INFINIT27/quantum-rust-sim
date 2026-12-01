# `lab/src/` — the lab's model and window

> **Purpose:** The quantum lab's code. The model covers a program compiled as it is typed, the
> circuit laid out as wires and columns, the device presets, the example programs, and runs on a
> thread of their own. The window paints it with egui.
> **Edit here to:** change the chip's numbers, add an example or a device preset, change the
> diagram's layout or the window.
> **Not here:** the simulator and the language, in [`../../src/`](../../src/README.md).

## What lives here

| File | Job |
| --- | --- |
| `lib.rs` | Declares the modules and exports the main types. |
| `main.rs` | Opens the window. |
| `constants.rs` | The superconducting preset's numbers (`SC_*`), a run's defaults (`DEFAULT_SHOTS`, `MAX_SHOTS`, `TRAJECTORY_SEED`), the results' row budget, the angle labels' largest denominator, the window's sizes (`*_PX`), and how often a running lab checks for its result. |
| `device.rs` | `DevicePreset`: `Ideal` or `Superconducting`, and the `quantum_sim::Device` and noise model each gives for a number of qubits. Every pair of qubits is linked; only neighbours are coupled. |
| `diagram.rs` | `Diagram`, `Item`, `Glyph`, `Mark`: a circuit as wires (qubits, then bits) and columns. Each instruction goes in the first column free on every wire its vertical line crosses. A custom gate's call is one item (`Glyph::Custom`), a box across its qubits standing for all its instructions (`Item::instructions`). Also `gate_label`, `angle_label` (fractions of π) and `seconds_label`. |
| `examples.rs` | `Example`: the example programs, compiled into the binary from `examples/*.qsim`. |
| [`examples/`](examples/README.md) | The example programs, each with comments on what to expect. |
| `shor.rs` | The classical half of Shor's algorithm, derived: `gcd`, `mod_pow`, `convergents` (continued fractions), `period_from_outcome` (a convergent's denominator and a few multiples, reduced by `smallest_exponent_dividing`), `factors_from_period` (`gcd(a^(r/2) ± 1, N)`), `check_inputs`, and `readings` of a run's outcomes. |
| `lab.rs` | `Lab` (the program, its compile result, the last good diagram, device, engine, shots, the running job, the last result, the snapshots worked out on their own thread, the selected step), `EngineChoice`, `run_program`, `report`. |
| `steps.rs` | The state between the diagram's columns: `partial_circuit` (the instructions of the first `k` columns, and why that is the state after `k` steps), `snapshots` (one exact density matrix per boundary), `view` (each qubit's P(1), Bloch vector and purity, derived; the bits; the basis states) and `amplitudes` (a pure state's amplitudes from its density matrix, derived). |
| `app.rs` | `LabApp`: the toolbar, the editor, the diagram painted wire by wire (a clicked column selected and shaded, P(1) notes on the wires), the step panel (before and after the selected column, changes highlighted), the outcomes as bars, a custom gate as one tall box with its parameters marked; "Hide comments", which shows the program without its comments, read only; and the pure `column_centres`, `column_edges`, `column_at`, `step_description`, `probability_text` and `without_comments`. |

## Constants

| Constant | Value | Why |
| --- | --- | --- |
| `SC_T1_S`, `SC_T2_S` | 100 µs, 80 µs | A good transmon; `T2 ≤ 2·T1` must hold. |
| `SC_FREQUENCY_HZ`, `SC_TEMPERATURE_K` | 5 GHz, 50 mK | The thermal population, from `quantum_sim::physics::excited_population`. |
| `SC_ONE_QUBIT_*`, `SC_TWO_QUBIT_*` | 30 ns at 0.1%, 300 ns at 1% | Typical pulses and their errors. |
| `SC_READ_FLIP_FROM_0`, `SC_READ_FLIP_FROM_1` | 2%, 4% | A `1` decays while it is read, so it is misread more often. |
| `SC_RESET_ERROR`, `SC_MEASURE_S`, `SC_RESET_S` | 0.5%, 1 µs, 1 µs | An active reset is a readout and a flip. |
| `SC_NEIGHBOUR_ZZ_RAD_S` | 2π·50 kHz | Residual coupling, visible over microseconds of idling. |
| `DEFAULT_SHOTS`, `MAX_SHOTS` | 2 000, 100 000 | About 1% and 0.15% standard error. |
| `TRAJECTORY_SEED` | 2026 | The same program gives the same histogram every run. |
| `MAX_OUTCOME_ROWS` | 16 | Every outcome of four bits; more are counted, never dropped silently. |
| `STEP_VIEW_MAX_QUBITS` | 8 | A snapshot is `4ⁿ` entries; 8 qubits keep up with typing. |
| `STEP_BASIS_ROWS` | 8 | Every basis state of three qubits. |
| `PURITY_TOLERANCE`, `CHANGE_TOLERANCE` | `1e-9` | Far above rounding, far below any real change. |
| `SHOR_MAX_MULTIPLE` | 4 | Recovers the period when `gcd(s, r) ≤ 4` without turning into a classical search of every exponent. |
| `SHOR_DEFAULT_N`, `SHOR_DEFAULT_A` | 15, 7 | What `shor15.qsim` factors. |
| `*_PX` | | Sizes of the window, the editor, and the diagram's wires, boxes and marks; each reasoned in `constants.rs`. |

## Rules

- **Only `app.rs` and `main.rs` import `eframe`.** The rest is tested without a window.
- **One run at a time, off the UI thread.** `Lab::run` starts a thread, and `Lab::poll` collects
  its result. A panic in the run comes back as an error message instead of a lab that waits
  forever.
- **The text is the truth.** The lab compiles on every edit. While the text does not compile, its
  error is shown and the last good diagram stays. A run needs a program that compiles now.
- **Outcomes are written first declared bit first** (`"011"` for `m0 = 0, m1 = 1, out = 1`), so a
  row reads in the order the bits were declared.

## Tests

[`../tst/`](../tst/README.md), one file per source file, each `#[path]`-included at the end of the
file it tests.

## Adding a file here

Model code stays free of `eframe`. A new example is a `.qsim` file in `examples/` plus a variant of
`Example`, and `examples_tests.rs` must check the result its comments promise.
