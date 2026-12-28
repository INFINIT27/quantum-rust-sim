# `lab/tst/` — the lab's tests

> **Purpose:** The tests of [`../src/`](../src/README.md), one file per source file.
> **Edit here to:** add or change a test of the lab.
> **Not here:** the code under test, in [`../src/`](../src/README.md).

Each `<module>_tests.rs` is pulled into its module by a stub at the end of the source file, as in
the library (`#[path = "../tst/<module>_tests.rs"]`).

| File | Job |
| --- | --- |
| `device_tests.rs` | The ideal preset has no device; the chip is a valid `quantum_sim::Device`, links every pair, couples only neighbours, and times every gate kind; the chip in a line links and couples only neighbours, runs only `rx`, `rz` (free) and `cz`, and is the one preset with nothing to choose that fits programs; the designed chip is the design window's chip, grown to the program (a grid of 4 asked for is 2 × 3 for 5 qubits), each link the plan's `ZZ` in radians per second, running only `rx`, `rz` and `cz`. |
| `chip_design_tests.rs` | The chip is as large as asked and as the program needs, with the settings' figures in its spec; the window shows the library's own design, a chip made exactly always works and a rougher one less often; a `ZZ` budget below `4g²/|α|` has no plan; a chip as made collides only where a gap truly closes against its coupling; a frequency's shade is its place in the band, clamped outside it. |
| `fitting_tests.rs` | Only the chip in a line fits programs; Grover fitted to it needs swaps and computes what the program does (the exact engine's ideal outcomes, both ways), its wires named with the physical qubit and the program qubit each starts with, and a prediction below 0.1; a run there runs the fitted circuit and says what it cost; the lab fits on each edit, shows the fitted circuit on request, says its step view does not apply, and stops fitting on another device. |
| `diagram_tests.rs` | Gates on separate wires share a column; a vertical line blocks every wire it crosses; no two glyphs overlap and each wire keeps its order (teleportation); a conditioned gate reaches down to its bits; each instruction's glyph; a custom gate as one box across its qubits, standing for all its instructions, conditioned or not; the Shor example without overlaps; angle and duration labels. |
| `examples_tests.rs` | Every example compiles, and gives the ideal result its comments promise, on the exact engine. For Shor: peaks at 0, 2, 4, 6 a quarter each; the gates defined in `shor15.qsim` itself (not copies) run on their own: its controlled multiplications by 7 and 4 mod 15 (the work register passed whole) on every `y` from 1 to 14; and the example drawn as four boxes, `set`, `times7_mod15`, `times4_mod15` and `iqft`, of 1, 31, 18 and 6 instructions. The controlled swap and inverse Fourier transform it imports are tested with the language's library. For Grover: the marked item found with probability `sin²(7θ)` (`sin θ = 1/4`) and the other fifteen sharing the rest; `sin²((2k + 1)θ)` after 0 to 6 steps, best at three and overshooting at four; and on the chip, w still the most likely outcome but at about 0.15, far below the ideal. For the two adders: 3 added to a superposition of 4 and 5 giving 7 or 0, a half each, each with its own `a`; the carry adder drawn as three `maj` boxes up the columns and three `uma` boxes down, each on three neighbouring wires, and the phase adder as `qft`, its controlled phases and `iqft`; on the chip, each below what its gate errors alone allow (`0.99⁴²`, `0.99¹²`), and the phase adder ahead. For subtracting: `3 − 4` and `3 − 5` reading 7 and 6 (each plus its `a` giving 3 back mod 8), a half each, drawn as two `set` boxes and one `ripple_add`. For logic: every row of the truth table of `and`, `or`, `xor` a quarter each, drawn as three boxes, and on the chip below `0.99¹²`. For comparing: each `a` from 0 to 3 with its own `a < 2` and `a = 2`, a quarter each. For multiplying and dividing: `3·2 = 6` and `3·3 = 9`, and `6 = 2·3 + 0` and `7 = 2·3 + 1`, a half each, each drawn as two `set` boxes and its own; on the chip (sampled, 1000 trajectories, five standard errors), the multiplier below half of `0.99⁵⁶` and below the carry adder; and, as a long test, the divider below the multiplier. |
| `lab_tests.rs` | Rows written first declared bit first, the most likely kept and the rest counted; standard errors on sampled rows; compiling as the text changes, keeping the last good diagram; settings and the shots range; a run on its thread; a noisy sampled run; an engine's refusal returned as a message; the GPU engine refused without a GPU; and (ignored, needing a GPU) the GPU engine making the CPU engine's draws on the noisy chip, and the lab finding the GPU and running on it; the snapshots following the program, and the selection staying on the diagram; a program too large to follow said so; bits gathered into registers by name and read as whole numbers, bit `[k]` worth `2^k` wherever it sits in the record (the adder examples' two outcomes as `sum = 7, seen = 4` and `sum = 0, seen = 5`), and the rows carrying them; every bit of a register given the same colour index, registers in the order declared, even one declared in pieces. |
| `steps_tests.rs` | A snapshot at every boundary; H moving a qubit from the pole to the equator; Z and S turning the Bloch vector with P(1) unchanged, and the amplitudes' relative phase becoming π and π/2; entangling leaving each qubit mixed and the pair pure; a measurement filling its bit and taking the phase away; teleportation delivering its state before it is read; decay across a wait on the chip; amplitudes recovered from a density matrix; the partial circuit's columns; a custom gate as one step, before and after the whole gate; a stopped job. |
| `shor_tests.rs` | gcd and modular powers by hand; convergents of `6/8` and `415/93`; each outcome of the example giving `r = 4` (directly, or from `1/2` by a multiple); a multiple of the period reduced to it; an even period splitting N unless `a^(r/2) = −1`, including `5` mod `247 = 13 × 19`; the period coming from the measurement and not a search; unusable inputs explained; the example factoring 15 three times in four; the answer listing each factorisation found once (`3 × 5` for the example, both splits of 105). For Shor's circuit for any N: modular inverses against their definition for every `a < n < 60`; each round's constant `a^(2^p) mod N` against `mod_pow`; one counting qubit read round by round giving exactly the distribution of phase estimation (the sum over `x` of `e^(2πi·x·(φ − m/2ᵗ))`), on the exact engine, for five phases; the program's `2n + 3` qubits, rounds that multiply by 1 left out, and its errors; the program for 15 landing only on its four peaks; and (ignored, about 20 s in a release build) the program for 21 matching the distribution phase estimation predicts for period 6, in how often it factors 21 and how often it lands on a peak. The gates the program imports (the triply controlled phase Grover uses too, the adders, the multiplier) are tested with the language's library, in `../../tst/lang/library_tests.rs`. |
| `prose_tests.rs` | Backticks and stars turned into code, bold and italic, nested too, with nothing read inside code; mathematics (`2*a*b`), names (`a_k`) and marks with no partner left as typed; wrapped lines joined into paragraphs and list items, a number starting an item only after a blank line or another item, and lines indented by four spaces keeping their columns; every example shown with no backtick left and no word lost. |
| `saved_tests.rs` | Saved examples, each in a folder of its own under the system's temporary folder: saved, listed, loaded and found again by a new shelf on the same folder, with a change made to the file outside the lab loaded as it is now; saving under a name used in another case replacing it, under the new case, with one file left; deleting removing that file only (a file that is not a program left alone); the list sorted without regard to case; names that are not a file name on every system, or are a device's on Windows, or a built-in example's, refused with why; no folder, nothing listed and nothing saved. |
| `app_tests.rs` | The diagram's column widths, centres and boundaries, and which column a click is in; a column described instruction by instruction, a custom gate by its name and qubits; comments hidden, leaving the code and its paragraphs, and the Shor example without comments compiling to the same circuit; a probability written with and without its standard error; the experiment as the program's opening comment (indents kept, later comments and `##` lines left out); the description as every line of two or more `#`s, in paragraphs, compiling to the same circuit as without it, and every example having both. The painting itself needs a window and is checked by running the app. |

## Rules

The library's rules apply (`../../tst/README.md`). Results are checked against the exact engine to
`1e-12`, and sampled runs only for properties that hold whatever the sample.

## Shown to bite

Each break was made on purpose, the tests run, and the code restored (2026-11-29):

- **The partial circuit takes the selected column too** (`<=` for `<`): five snapshot tests fail.
- **The amplitudes are conjugated** (`ρⱼᵢ` for `ρᵢⱼ`, flipping every phase): the phase-gate test
  fails, since S must give `+π/2`.
- **Shor: denominator 1 not skipped**, letting `1/1` stand for a period: the per-outcome test
  fails.
- **Shor: no cap on the multiples tried**: the no-search test fails, since `2` mod `11` gets its
  period `10` from `1/2` by a classical search.
- **Shor: gcd taken with `a^(r/2)`** instead of `a^(r/2) ∓ 1`: the factor tests fail.
- **A custom gate's item stands for its first instruction only** (the rest drawn on their own):
  the custom-gate diagram test and the one-step test fail.
- **Comment-only lines kept as blank lines:** the hide-comments test fails, once it has a case of a
  comment line between two lines of code. Its first version had none and passed with the break,
  so that case was added.

On 2026-12-01, for Grover and Shor's circuit for any N (breaks of the gates they import are
recorded with the library's tests, `../../tst/lang/README.md`):

- **Grover: the middle piece of `cccphase` turned by `+θ/2`** instead of `−θ/2`: the Grover
  tests fail (made while the gate was still in `grover.qsim`).
- **Shor: the readout's corrections turned the wrong way** (`+π/2^(l−i)`): the readout test
  fails.

On 2026-12-13, for the two adder examples:

- **The `uma` steps run from the bottom column up** instead of from the top down: the drawing
  and sum tests fail.
- **The phase adder's turns halved** (`π/2^(j−k+1)`): the sum and chip tests fail.
- **The phase adder's turns for `k > j` included as well:** every test still passes, as the
  derivation says it must. Those turns are whole turns, which do nothing.
- **A register's bits weighted by their place in the record** instead of the index in their
  name: both register tests fail.

On 2026-12-14, for the logic, comparing, multiplying and dividing examples:

- **`or` in place of `xor`** in the truth table: the truth-table test fails.
- **`less` with `a` and `b` the other way round:** the comparing test fails.
- **`a` set to 2 instead of 3** in the multiplier: the multiplying test fails. The sampled chip
  test still passes, as its right outcomes then never come up, which is below its bounds too.
- **`d` set to 2 instead of 3** in the divider: the dividing test fails.

On 2026-12-17, for the description and the saved examples:

- **`about` taking lines of one `#` too:** the description test fails.
- **`Shelf::save` leaving an example saved under another case in place:** the replace test fails
  (on Windows the file keeps its old name; elsewhere two files are left).
- **`check_name` without the Windows device names:** the name test fails.

On 2026-12-19, for the formatted comments:

- **A `*` read as a mark inside a word:** the mathematics test fails (`2*a*b` loses its stars).
- **Lines indented by four spaces joined like any others:** the paragraphs test fails.
- **Backticks not read:** the marks, paragraphs and examples tests fail.
- **A number and a dot starting a list item anywhere:** the paragraphs test fails.

On 2026-12-26, for the GPU engine:

- **The GPU run on another seed:** `the_gpu_engine_makes_the_trajectory_engines_draws` fails.
- **The GPU's name never taken from the thread that found it:**
  `the_lab_finds_the_gpu_and_runs_on_it` fails (no GPU found).

On 2026-12-23, for the Shor example built on the library:

- **`c[0]` controlling ×7 instead of `c[2]`:** the peaks test fails, since the counting qubit
  that controls `U` must be the one `iqft` reads as the finest turn.

## Long tests

`the_program_for_21_reads_the_period_6_as_phase_estimation_predicts_and_factors_21` is
`#[ignore]`d. Its 300 trajectories of a 13-qubit, 17 000-gate circuit take about 20 s in a release
build and far longer in a debug one. Run it with
`cargo test --release -p quantum-lab -- --ignored` after changing `shor.rs` or the library's
`arithmetic`, `fourier` or `controlled` modules.

`on_the_chip_division_comes_up_less_often_than_multiplication` is `#[ignore]`d too. It runs the
divider and the multiplier on the exact engine with the chip's noise, about 35 s in a release
build and five minutes in a debug one. Run it the same way after changing `divide.qsim`,
`multiply.qsim` or the library's `mul` or `divide`.

On 2026-12-27, for the designed chip:

- **A fitted circuit run on the preset's own device** (sized to the circuit) in place of the device
  it was fitted to: no test failed with the designed chip's device rebuilt, since it is built the
  same way; with another chip's (the line's) in its place,
  `a_program_runs_on_the_very_designed_chip_it_was_fitted_to` fails.
- **The designed chip laid out as a line:** the designed-chip device test and the run test fail.
- **The chip not grown to the program:** the chip-size test and the designed-chip device test fail.

`the_gpu_engine_makes_the_trajectory_engines_draws` and `the_lab_finds_the_gpu_and_runs_on_it`
need a GPU, which the GitHub runner lacks, so they are `#[ignore]`d. Run them the same way after
changing `lab.rs` or `../gpu/`.
