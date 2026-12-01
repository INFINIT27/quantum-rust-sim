# `lab/tst/` — the lab's tests

> **Purpose:** The tests of [`../src/`](../src/README.md), one file per source file.
> **Edit here to:** add or change a test of the lab.
> **Not here:** the code under test, in [`../src/`](../src/README.md).

Each `<module>_tests.rs` is pulled into its module by a stub at the end of the source file, as in
the library (`#[path = "../tst/<module>_tests.rs"]`).

| File | Job |
| --- | --- |
| `device_tests.rs` | The ideal preset has no device; the chip is a valid `quantum_sim::Device`, links every pair, couples only neighbours, and times every gate kind. |
| `diagram_tests.rs` | Gates on separate wires share a column; a vertical line blocks every wire it crosses; no two glyphs overlap and each wire keeps its order (teleportation); a conditioned gate reaches down to its bits; each instruction's glyph; a custom gate as one box across its qubits, standing for all its instructions, conditioned or not; the Shor example without overlaps; angle and duration labels. |
| `examples_tests.rs` | Every example compiles, and gives the ideal result its comments promise, on the exact engine. For Shor: peaks at 0, 2, 4, 6 a quarter each; the gates defined in `shor15.qsim` itself (not copies) run on their own: its Toffoli and controlled swap on all eight inputs, its controlled multiplications by 7 and 4 mod 15 (the work register passed whole) on every `y` from 1 to 14, its inverse Fourier transform on every phase ramp of 1 to 4 qubits; and the example drawn as three boxes of 31, 18 and 6 instructions. |
| `lab_tests.rs` | Rows written first declared bit first, the most likely kept and the rest counted; standard errors on sampled rows; compiling as the text changes, keeping the last good diagram; settings and the shots range; a run on its thread; a noisy sampled run; an engine's refusal returned as a message; the snapshots following the program, and the selection staying on the diagram; a program too large to follow said so. |
| `steps_tests.rs` | A snapshot at every boundary; H moving a qubit from the pole to the equator; Z and S turning the Bloch vector with P(1) unchanged, and the amplitudes' relative phase becoming π and π/2; entangling leaving each qubit mixed and the pair pure; a measurement filling its bit and taking the phase away; teleportation delivering its state before it is read; decay across a wait on the chip; amplitudes recovered from a density matrix; the partial circuit's columns; a custom gate as one step, before and after the whole gate; a stopped job. |
| `shor_tests.rs` | gcd and modular powers by hand; convergents of `6/8` and `415/93`; each outcome of the example giving `r = 4` (directly, or from `1/2` by a multiple); a multiple of the period reduced to it; an even period splitting N unless `a^(r/2) = −1`, including `5` mod `247 = 13 × 19`; the period coming from the measurement and not a search; unusable inputs explained; the example factoring 15 three times in four. |
| `app_tests.rs` | The diagram's column widths, centres and boundaries, and which column a click is in; a column described instruction by instruction, a custom gate by its name and qubits; comments hidden, leaving the code and its paragraphs, and the Shor example without comments compiling to the same circuit; a probability written with and without its standard error. The painting itself needs a window and is checked by running the app. |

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
