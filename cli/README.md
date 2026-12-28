# `cli/` — the command-line runner, `qsim`

> **Purpose:** Run a program file on a device file from the command line, with any of the three
> engines, and print the outcomes and expectations; and `qsim experiment ghz`, an experiment that
> takes every engine to its limits.
> **Edit here to:** add an option, change what a run prints, add an example device file or an
> experiment.
> **Not here:** the language and device files, in [`../src/lang/`](../src/lang/README.md); the
> engines, in [`../src/engine/`](../src/engine/README.md) and [`../gpu/`](../gpu/README.md).

A crate of its own in the workspace (`../Cargo.toml`), because it offers the GPU engine, which
lives in `quantum-gpu`; the library knows nothing of either. It is a default member, so the checks
run in the project root cover it.

```bash
cargo run --release -p quantum-run -- lab/src/examples/teleport.qsim \
    --device cli/devices/three_qubit_chip.qdev --engine trajectories --shots 20000 --expect "Z(c)"
```

```text
program  lab/src/examples/teleport.qsim
device   cli/devices/three_qubit_chip.qdev
engine   trajectories (20000 shots, seed 1)
size     3 qubits, 3 bits, 10 instructions

outcome (m0 m1 out)  probability
0 0 1                0.1810 ± 0.0027
…

expectation  value
Z(c)         -0.4449 ± 0.0063
```

`qsim --help` lists the options. Without `--device` the run is ideal, without noise; without
`--engine` it is exact. Errors name their file, line and column (`teleport.qsim:3:7: …`), and
the command then exits with status 1.

## Fitting a program to a chip: `--transpile`

A device that runs only its native gates, between neighbours only, refuses most programs as they
are written. `--transpile` fits the program first ([`../src/transpile/`](../src/transpile/README.md)):
it places the program's qubits, adds swaps where two qubits that must interact are not neighbours,
rewrites every gate in the device's natives, and fuses what that leaves. The run then prints
where each qubit went and what it cost. An observable on a program qubit is read on the physical
qubit holding it at the end.

```bash
cargo run --release -p quantum-run -- lab/src/examples/grover.qsim \
    --device cli/devices/line_of_five.qdev --transpile --top 3
```

```text
size     5 qubits, 4 bits, 1170 instructions
placed   q[0]→0 q[1]→1 q[2]→2 q[3]→3
ended    q[0]→2 q[1]→0 q[2]→1 q[3]→3
fitted   46 swaps; two-qubit gates 102 → 246, one-qubit 58 → 920 (550 turns about Z), depth 104 → 635
predicted P(no error) = 0.0239, from the device's numbers

outcome (m[0] m[1] m[2] m[3])  probability
1 1 0 1                        0.0908
0 0 0 0                        0.0704
1 1 0 0                        0.0692
…
```

Grover's search needs every pair of its four qubits to interact, which a line cannot give: the
swaps more than double its entangling gates, and the noise of 246 `CZ`s at 0.8% each leaves the
marked item, `1 1 0 1`, at 0.091, still the most likely but not far above a blind guess of
1/16 (ideally it is 0.96). The 246 are after each run of gates on one pair of qubits is rebuilt
with as few `CZ`s as it needs (280 without). The prediction, the product of every error-free
chance, says a run is error-free 2.4% of the time; the rest of the 0.091 comes from runs whose
errors still land on it, about as often as on any other outcome. Most of the one-qubit gates
are turns about Z, which this chip makes in software, free.

On small circuits the prediction sits a little below the engine:

| Example | Swaps | `CZ`s | Predicted P(no error) | Right answer, exact engine |
| --- | --- | --- | --- | --- |
| `bell.qsim` | 0 | 1 | 0.928 | 0.936 (`00` or `11`) |
| `ghz.qsim` | 0 | 4 | 0.796 | 0.824 (`00000` or `11111`) |
| `bernstein_vazirani.qsim` | 1 | 6 | 0.790 | 0.816 (`1101`) |

Errors that leave the answer alone (a phase flip just before a measurement, two flips that
cancel) count against the prediction but not against the run, so it is a little low.

## Designing the chip: `--chip`

`--chip line`, `ring`, `grid` or `heavy-hex` designs a chip for the program in place of a device
file ([`../src/chip/`](../src/chip/README.md)): a typical fixed-frequency transmon chip, the
smallest of that shape that holds the program's qubits, with a frequency for every qubit chosen
so that no two that interact collide. It prints the plan, then fits the program to the chip and
runs it, as `--transpile` does.

```bash
cargo run --release -p quantum-run -- lab/src/examples/grover.qsim --chip grid --top 2
```

```text
program  lab/src/examples/grover.qsim
device   a grid chip of 4 qubits, designed (typical transmon)
chip     4 qubits, 4 couplers, 4 frequencies
freq GHz Q0 5.133  Q1 5.298  Q2 4.968  Q3 4.803
ZZ kHz   0-1 52  0-2 52  1-3 -31  2-3 52
plan     margin 147 MHz before the nearest collision, worst ZZ 52 kHz; yield 1.000 (2000 chips made 20 MHz off)
engine   exact
size     4 qubits, 4 bits, 943 instructions
placed   q[0]→2 q[1]→0 q[2]→1 q[3]→3
ended    q[0]→1 q[1]→2 q[2]→0 q[3]→3
fitted   24 swaps; two-qubit gates 102 → 214, one-qubit 58 → 725 (405 turns about Z), depth 104 → 614
predicted P(no error) = 0.0376, from the device's numbers

outcome (m[0] m[1] m[2] m[3])  probability
1 1 0 1                        0.1097
1 1 0 0                        0.0704
…
```

- **`freq GHz`:** each qubit's frequency. Neighbours sit about 165 MHz apart: close enough that
  their always-on `ZZ` stays within the 60 kHz budget, far enough from every collision.
- **`ZZ kHz`:** each coupler's `ZZ` shift, worked out from the two frequencies by perturbation
  theory. Qubits 1 and 3 are 495 MHz apart, beyond the anharmonicity (330 MHz), so their `ZZ`
  changes sign.
- **`plan`:** the margin before the nearest collision, the worst `ZZ`, and the yield: the
  fraction of chips that still have no collision when every frequency is made a Gaussian 20 MHz
  off.

On Grover's search the 2×2 grid needs 24 swaps where a line needs 46, and finds the marked item
0.110 of the time against 0.093. Larger grids pay for it: their frequencies crowd, so with
20 MHz of scatter 45% of 16-qubit grids would work as made, and 2.5% of 30-qubit ones, against
97% and 95% of heavy hexagons.

## Printing the circuit: `--circuit`

`--circuit` lists the circuit that runs, one instruction a line: after fitting, on the chip's own
qubits `Q0`, `Q1`, …, in its native gates, with every swap already written out; otherwise on the
program's own names. Angles are in radians.

```text
circuit (28 instructions)
 1  rz(1.5708) Q1
 2  rx(1.5708) Q1
 3  rz(1.5708) Q1
…
10  cz Q1, Q2
…
22  measure Q1 => m1
…
26  when m1 = 1: rx(-3.1416) Q2
```

## The GHZ experiment: how far it goes

`qsim experiment ghz` prepares a GHZ state of `n` qubits, lets every qubit dephase for 5 µs with
`T2 = 100 µs`, and reads `⟨X⊗…⊗X⟩`, predicted to be `e^(−n·t/T2)` (derived in
`src/experiment.rs`): a GHZ state dephases `n` times as fast as one qubit. Every size goes through
the language and a device file, on each engine, up to the largest it holds.

Release build, AMD Ryzen 7 7800X3D (16 threads, 32 GB) and NVIDIA GeForce RTX 4070 SUPER, on
2026-12-12 (the GPU column on 2026-12-26); time per trajectory (per run, for the exact engine):

| Qubits | CPU state | Predicted | Exact | CPU trajectories | GPU trajectories |
| --- | --- | --- | --- | --- | --- |
| 2 | 64 B | 0.9048 | 0.9048, 17 µs | 0.898 ± 0.015, 1.1 µs | the same, 0.23 ms |
| 8 | 4 KiB | 0.6703 | 0.6703, 7.9 ms | 0.641 ± 0.021, 3.5 µs | the same, 0.40 ms |
| 12 | 64 KiB | 0.5488 | 0.5488, 2.6 s | 0.510 ± 0.021, 54 µs | the same, 0.51 ms |
| 16 | 1 MiB | 0.4493 | over 12 qubits | 0.411 ± 0.019, 0.66 ms | the same, 0.89 ms |
| 20 | 16 MiB | 0.3679 | | 0.337 ± 0.016, 12 ms | the same, 4.7 ms |
| 24 | 256 MiB | 0.3012 | | 0.279 ± 0.014, 0.67 s | the same, 55 ms |
| 26 | 1 GiB | 0.2725 | | 0.254 ± 0.036, 4.1 s | the same, 0.23 s |
| 27 | 2 GiB | 0.2592 | | 0.233 ± 0.035, 9.4 s | the same, 0.49 s |
| 28 | 4 GiB | 0.2466 | | 0.233 ± 0.060 (16 shots, seed 2), 18 s; seed 1, 8 shots: 0.058 ± 0.058 | the same (seed 1), 1.04 s |
| 30 | 16 GiB | 0.2231 | | 0.053 ± 0.053 (8 shots), 78 s | the same, 5.4 s |

400 shots up to 24 qubits, 50 at 26 and 27, 8 at 28 and 30 (seed 1 unless stated). Before
2026-12-26 the GPU stopped at 27 qubits, and waited for the card at every measurement and noise
step (3.5 ms at 16 qubits); it now cuts a larger state into chunks, and waits once per run.
What it shows:

- **Every engine agrees with the prediction** within five standard errors at every size, and the
  GPU makes exactly the CPU engine's draws, so it prints the same estimates.
- **Each qubit doubles the cost** once the state is past the caches: the CPU from 20 qubits on
  (12 ms, then 0.67 s at 24 and 78 s at 30, where one state is half the machine's memory), the
  exact engine four times over per qubit (`4ⁿ`: 2.6 s at 12, its limit).
- **The GPU wins from about 18 qubits** (12 to 19 times faster from 24 to 27, 18 and 14 times at
  28 and 30) and loses below, where one wait for the card per run, a fraction of a millisecond,
  costs more than the run on the CPU.
- **One seed, sizes that move together:** with seed 1 every estimate is a little low, with seed 3
  every one a little high. The sizes share their random streams, so their errors are not
  independent. Comparing seeds, not sizes, shows the scatter.
- **A shot is 0 or a fixed value.** The trajectory engine unravels dephasing into jumps: if any
  qubit jumps, the shot collapses to `|1…1⟩` and reads 0; if none does, it reads `2E/(1 + E²)`
  with `E = e^(−n·t/T2)`, which happens with probability `(1 + E²)/2`. The average is `E`, as
  derived, but the spread is large, and with 8 shots the standard error is itself poorly known:
  at 28 and 30 qubits seed 1 drew one non-zero shot in eight (2.4% likely), in both rows because
  they share their draws. Run again with seed 2 and 16 shots, 28 qubits gave eight non-zero shots
  and 0.233 ± 0.060, on the prediction.

## What lives here

| Path | Job |
| --- | --- |
| `Cargo.toml` | The crate: `quantum-sim` and `quantum-gpu` by path, nothing else. The binary is `qsim`. |
| [`src/`](src/README.md) | Reading the command line, running, printing. |
| [`tst/`](tst/README.md) | The tests, mirroring `src/`. |
| `devices/` | Example device files (data, no code): `three_qubit_chip.qdev`, a typical transmon chip in a line, running every gate; `line_of_five.qdev`, a line of five that runs only `rz`, `rx` and `cz`, for `--transpile`. The format is described in `../src/lang/device_file.rs`. |

## Rules

- **Everything but the files and the terminal is in the library** (`src/lib.rs`), so the tests
  run it on texts, without files.
- **No argument library:** the command line is a list of words, read in one pass
  (`src/options.rs`). Dependencies stay those of section 1 of
  [`../CONTRIBUTING.md`](../CONTRIBUTING.md).
- **Every run is reproducible:** the seed has a default, and is printed with the results.
