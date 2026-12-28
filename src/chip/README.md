# `src/chip/` — designing the chip

> **Purpose:** Designing a superconducting chip before it is made: its layout of qubits and
> couplers, a frequency for each qubit that collides with none near it, the yield once made, and
> the `Device` it becomes.
> **Edit here to:** add a layout shape; change how frequencies are planned or checked; change the
> typical chip the runner designs with.
> **Not here:** the `ZZ` shift of two coupled qubits, in [`../physics/`](../physics/README.md)
> (`coupling.rs`); fitting a program to a chip, in [`../transpile/`](../transpile/README.md); a
> device's noise, in [`../noise/`](../noise/README.md).

The back-end fits a program to a chip that exists; this layer goes one step back and designs the
chip, as a silicon designer lays out cells and wires before anything is mapped onto them. On a chip
of fixed-frequency transmons the hard part is frequencies: two qubits that interact must not have
levels that line up, or they stop being two separate qubits.

## What lives here

| File | Job |
| --- | --- |
| `mod.rs` | `design(layout, spec)`: plan and build the device; `Design`; `typical_transmon()`, the figures of a typical chip. |
| `constants.rs` | The tunable values below. |
| `layout.rs` | `Shape` (line, ring, grid, heavy hexagon) and `Layout`: couplers, positions, neighbours, pairs that share a neighbour (`next_nearest`); `Layout::for_qubits`, the smallest of a shape with enough qubits. |
| `plan.rs` | `ChipSpec`; `check` (collisions between coupled qubits at `|Δ|`, `|Δ + α|`, `|Δ − α|`, and between qubits coupled through a shared neighbour, derived by eliminating it; every coupler's `ZZ`; the margin); `colour` and `reach` (distance-two colouring with the smallest reach, then the fewest colours, by backtracking); `plan` (the search over spacings and colour orders); `fabrication_yield` (Gaussian scatter by Box–Muller, derived); `made` (one chip as made, each frequency off its plan by a Gaussian draw, the draw `fabrication_yield` makes); `Check::tightest` (the pair whose gap sets the margin); `device`. |

## Constants

| Constant | Value | Why |
| --- | --- | --- |
| `PLAN_STEP_RESOLUTION_HZ` | 5 MHz | Finer than any plan that survives fabrication scatter of tens of megahertz. |
| `MAX_PERMUTED_COLOURS` | 6 | `6! = 720` orders at each spacing is quick; every shape here needs at most five colours. |
| `MAX_COLOURING_STEPS` | 200 000 | One try of the colouring search, a few milliseconds; the shapes here need thousands. |
| `TYPICAL_BAND_HZ` | 4.8–5.3 GHz | Where fixed-frequency transmons sit. |
| `TYPICAL_ANHARMONICITY_HZ` | −330 MHz | A transmon's, by design. |
| `TYPICAL_EXCHANGE_HZ` | 1.8 MHz | Fast enough for a gate; leaves at least 39 kHz of `ZZ` (`4g²/|α|`). |
| `TYPICAL_ZZ_BUDGET_HZ` | 60 kHz | An idle phase of 0.075 rad per 200 ns gate. |
| `TYPICAL_TEMPERATURE_K`, `TYPICAL_T1_S`, `TYPICAL_T2_S`, `TYPICAL_READOUT_FLIPS`, `TYPICAL_RESET_ERROR`, `TYPICAL_MEASURE_RESET_S`, `TYPICAL_RX`, `TYPICAL_CZ` | 50 mK, 100 µs, 80 µs, 2%/4%, 1%, 1 µs/500 ns, 30 ns at 0.05%, 200 ns at 0.8% | The same as the runner's `line_of_five.qdev`. |

## Sources

Nothing new is cited. Collisions and the coupling through a neighbour rest on the Schrödinger
equation, by the perturbation theory of [`../physics/`](../physics/README.md) (`coupling.rs`) and
the elimination derived in `plan.rs`; the yield is probability, with Gaussian draws derived from
uniform ones. The typical figures are those of current transmon chips in general, not one published
chip's calibration.

## Rules

- A collision is a gap smaller than `g / MAX_COUPLING_TO_GAP`, the same bound under which the
  physics layer's `ZZ` formula holds, so a plan with no collision is one the formula describes.
- A plan is the same every time for the same layout and figures: the colouring, the search and the
  yield's seeded draws are all fixed rules.
- This layer sits above `noise` and `physics` (it builds a `Device` with `Device::from_physics`);
  nothing below reads it.

## Limits

- **Grids crowd their frequencies.** A grid's qubits have four neighbours and pairs across a square
  share two, so the best colouring needs five to eight colours, packed into the room the `ZZ`
  budget leaves. With the typical chip and 20 MHz of scatter, a grid of 16 keeps 42 MHz of
  margin and works 45% of the time, and one of 30 keeps 27 MHz and works 2.5% of the time, where
  heavy hexagons of 16 and 27 keep 77 MHz and work 97% and 95% of the time. That is why heavy
  hexagons are used on chips like these, and why tunable couplers (not built here) are used for
  grids.
- **Fixed frequencies and fixed couplers only.** No tunable qubits, no tunable couplers that switch
  `ZZ` off, and the levels are those of two qubits at a time (plus a shared neighbour), to second
  order in `g`.
- **The plan's frequencies are evenly spaced slots.** A search that lets each qubit move on its
  own could find more margin.

## Tests

[`../../tst/chip/`](../../tst/chip/README.md): layouts against counts worked out by hand,
collisions against the levels found exactly, yield against a Gaussian integral, and shapes
compared on a program fitted to each.

## Adding a file here

A new step of the design takes a layout and a `ChipSpec` and checks what it produces against the
physics (`check`), with a test that compares it with an independent calculation.
