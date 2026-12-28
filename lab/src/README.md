# `lab/src/` — the lab's model and window

> **Purpose:** The quantum lab's code. The model covers a program compiled as it is typed, the
> circuit laid out as wires and columns, the device presets, the example programs, and runs on a
> thread of their own; and the examples saved from the window. The window paints it with egui.
> **Edit here to:** change the chip's numbers, add an example or a device preset, change the
> diagram's layout or the window.
> **Not here:** the simulator and the language, in [`../../src/`](../../src/README.md).

## What lives here

| File | Job |
| --- | --- |
| `lib.rs` | Declares the modules and exports the main types. |
| `main.rs` | Opens the window. |
| `constants.rs` | The superconducting preset's numbers (`SC_*`), a run's defaults (`DEFAULT_SHOTS`, `MAX_SHOTS`, `TRAJECTORY_SEED`), the results' row budget, the angle labels' largest denominator, the window's sizes (`*_PX`, the chip map's `CHIP_QUBIT_*` among them), and how often a running lab checks for its result. |
| `device.rs` | `DevicePreset`: `Ideal`, `Superconducting` or `Line`, and the `quantum_sim::Device` and noise model each gives for a number of qubits. On `Superconducting` every pair of qubits is linked and every gate kind runs; on `Line` only neighbours are linked and only `rz` (free), `rx` and `cz` run, so programs are fitted first (`fits`). Only neighbours are coupled on either. |
| `fitting.rs` | `fit` and `Fit`: a program fitted to a chip that runs only native gates, the chip in a line or a designed one (`quantum_sim::transpile`), its circuit drawn on physical-qubit wires (`Q2: b`), the chip's layout and device (a run uses that very device), and the predicted chance of no error; `summary` for the report. |
| `chip_design.rs` | The Chip design window's model: `ChipSettings` (shape, size and the figures a designer chooses), `design_view` (the library's design for a program of `n` qubits, with its yield), `made_chip` (one chip as made, with its collisions) and `shade` (where a frequency lies in the band). |
| `diagram.rs` | `Diagram`, `Item`, `Glyph`, `Mark`: a circuit as wires (qubits, then bits) and columns. Each instruction goes in the first column free on every wire its vertical line crosses. A custom gate's call is one item (`Glyph::Custom`), a box across its qubits standing for all its instructions (`Item::instructions`). Also `gate_label`, `angle_label` (fractions of π) and `seconds_label`. |
| `examples.rs` | `Example`: the example programs, compiled into the binary from `examples/*.qsim`. |
| `prose.rs` | Comments and messages as formatted text: `spans` (code between backticks, `**bold**`, `*italic*`, with the rules that leave `2*a*b` and `a_k` alone) and `blocks` (wrapped lines joined into paragraphs, list items, and lines indented by four spaces kept as typed). `app.rs` paints them. |
| `saved.rs` | Examples of one's own: `Shelf`, the folder they are kept in (`default_dir`, in the user's application data), read into a sorted list of `SavedExample`s, with `save`, `load` and `delete`; and `check_name`, which keeps a name to what every system accepts as a file name and away from the built-in examples' names. Two names that differ only in case are one example. |
| [`examples/`](examples/README.md) | The example programs, each with comments on what to expect. |
| `shor.rs` | The classical half of Shor's algorithm, derived: `gcd`, `mod_pow`, `convergents` (continued fractions), `period_from_outcome` (a convergent's denominator and a few multiples, reduced by `smallest_exponent_dividing`), `factors_from_period` (`gcd(a^(r/2) ± 1, N)`), `check_inputs`, `readings` of a run's outcomes, and `factorisations`, the distinct splits they found (the answer the panel shows above its table). The quantum half for any `N` below 128: `program` writes Shor's circuit (`use arithmetic.c_mult_mod` from the language's library, then one counting round per bit of `m` from `counting_round`, with the derivation of reading the phase with one counting qubit), with each round's constants from `round_constants` (`a^(2^p) mod N` by squaring) and `mod_inverse` (extended Euclid, derived); `bits`. |
| `lab.rs` | `Lab` (the program, its compile result, the last good diagram, device, engine, shots, the running job, the last result, the snapshots worked out on their own thread, the selected step), `EngineChoice` (exact, trajectories, trajectories on the GPU), `run_program`, `run_program_on` (with the GPU engine), `report`; `Lab::find_gpu`, which opens the GPU engine on a thread of its own when the app starts and keeps it for every run; `registers`, which gathers the bits into registers by name (`sum[k]` worth `2^k`), `numbers`, which reads an outcome as one whole number per register (`sum = 7, seen = 4`), carried by each row; and `register_of_each_bit`, which picks each bit's colour. |
| `steps.rs` | The state between the diagram's columns: `partial_circuit` (the instructions of the first `k` columns, and why that is the state after `k` steps), `snapshots` (one exact density matrix per boundary), `view` (each qubit's P(1), Bloch vector and purity, derived; the bits; the basis states) and `amplitudes` (a pure state's amplitudes from its density matrix, derived). |
| `app.rs` | `LabApp`: the toolbar (with the Library menu, which opens a library module in a window of its own, read only), the editor, the diagram painted wire by wire (a clicked column selected and shaded, P(1) notes on the wires), the step panel (before and after the selected column, changes highlighted), the Experiment panel (the program's `##` lines, what it is about, in larger text, its opening comment folded under them as "How it works", both formatted by `prose.rs`, and after a run each outcome read as numbers); the examples menu with the saved examples and their Delete buttons, the Save window and the Delete window, each asking before it replaces or removes a file; each bit register in a colour of its own, on the diagram's bit wires, in the list of bit names, in every outcome and in the numbers, the outcomes as bars, a custom gate as one tall box with its parameters marked; "Hide comments", which shows the program without its comments, read only; and the pure `column_centres`, `column_edges`, `column_at`, `step_description`, `probability_text`, `about`, `opening_comment` and `without_comments`. |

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
| `SECTION_GAP_PX` | 8 px | Sets the Experiment panel's table apart from its description, and its paragraphs from each other. |
| `ABOUT_FONT_PX` | 16 px | A step above the body text, so the `##` description stands out in the Experiment panel. |
| `SAVED_APP_DIR`, `SAVED_EXAMPLES_DIR` | `quantum-lab`, `examples` | The folder saved examples are kept in, inside the user's application data. |
| `SAVED_NAME_MAX_CHARS` | 60 | Room for a descriptive name, far below every system's limit on a file name. |
| `REGISTER_COLORS_RGB` | six hues | One colour per bit register, readable on both themes. |
| `PURITY_TOLERANCE`, `CHANGE_TOLERANCE` | `1e-9` | Far above rounding, far below any real change. |
| `SHOR_MAX_MULTIPLE` | 4 | Recovers the period when `gcd(s, r) ≤ 4` without turning into a classical search of every exponent. |
| `SHOR_DEFAULT_N`, `SHOR_DEFAULT_A` | 15, 7 | What `shor15.qsim` factors. |
| `SHOR_MAX_WORK_BITS` | 7 | The circuit grows as `n³`; every 8-bit `N` tried passes the language's expansion limit, while `N = 91` writes out 50 477 instructions. |
| `SHOR_RUN_SHOTS` | 50 | Shots selected with a written Shor circuit: each factors `N` with probability 0.7 to 0.9, and 50 take 10 s for `N = 21`. |
| `CHIP_DESIGN_*` | | The design window: the size it starts at (12 qubits, a heavy hexagon of two loops), the largest it offers (40, the layouts' tested range), each slider's range (band 4–6 GHz, anharmonicity −500 to −100 MHz, coupling 0.5–5 MHz, `ZZ` budget 10–300 kHz, scatter 0–80 MHz), the yield's 1 000 chips and seed, and the drawing's spacing and radius. |
| `*_PX` | | Sizes of the window, the editor, the library window (`LIBRARY_WINDOW_HEIGHT_PX`, about thirty lines), and the diagram's wires, boxes and marks; each reasoned in `constants.rs`. |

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
