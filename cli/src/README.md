# `cli/src/` — the runner's code

> **Purpose:** The `qsim` command: the command line read into `Options`, a run on the chosen
> engine, and what it prints.
> **Edit here to:** add an option or change the printed table.
> **Not here:** device files and the language, in [`../../src/lang/`](../../src/lang/README.md).

| File | Job |
| --- | --- |
| `main.rs` | The binary: reads the files the command line names, runs, prints, sets the exit status. |
| `lib.rs` | The crate, and what it re-exports. |
| `options.rs` | `parse_args`, `Options`, `EngineChoice`, `USAGE`: the command line in one pass. |
| `run.rs` | `run` and `Sources`: compile, read the device, run on the engine, print. Why an outcome's standard error is `√(p̂(1 − p̂)/N)` (a binomial count), and how an observable is written. With `--transpile`, the program fitted to the device first, and what that cost printed; observables read where routing left their qubits. With `--chip`, a chip of that shape designed for the program and its plan printed (frequencies, each coupler's `ZZ`, margin, yield) in place of a device file. With `--circuit`, the circuit that runs listed gate by gate. |
| `experiment.rs` | `qsim experiment ghz`: how a GHZ state's coherence dies as it grows, from 2 qubits to each engine's limit, against `e^(−n·t/T2)`, derived; why a GHZ state is blind to `ZZ` coupling; each engine timed. Each size's program and device are written as text and read by the language. |
| `constants.rs` | The defaults below. |

## Constants

| Constant | Value | Why |
| --- | --- | --- |
| `DEFAULT_SHOTS` | 1000 | A probability's standard error below 0.016, in well under a second for the examples. |
| `DEFAULT_SEED` | 1 | A run repeats exactly unless the seed is changed on purpose. |
| `DEFAULT_TOP` | 16 | Outcomes printed: a screenful, and all of a four-bit program's. |
| `EXPERIMENT_SIZES` | 2, 4, 8, 12, 16, 20 | The GHZ sizes swept by default: the exact engine to its limit, and a few minutes on the CPU. |
| `EXPERIMENT_SHOTS` | 400 | Shots per size: a standard error of at most 0.05. |
| `GHZ_WAIT_S` | 5 µs | With `GHZ_T2_S`, `e^(−0.05·n)`: 0.90 at 2 qubits, 0.22 at 30, never lost in the shot noise. |
| `GHZ_T2_S` | 100 µs | A typical transmon's `T2`; only the ratio to the wait matters. |
| `CHIP_SCATTER_HZ` | 20 MHz | How far off a designed chip's frequencies are made when `--chip` reports its yield: a middling fixed-frequency chip. |
| `CHIP_YIELD_SAMPLES` | 2000 | Chips made to estimate the yield: a standard error of at most 0.011. |

## Sources

None: nothing here is a new law of physics. The standard error of a count is derived in `run.rs`,
and the GHZ prediction in `experiment.rs`, from the relaxation channel of the library.

## Adding a file here

A new step of running (a new output format, say) goes in a module of its own, called from
`run.rs`, with its tests in `../tst/`.
