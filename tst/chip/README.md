# `tst/chip/` — tests for designing the chip

> **Purpose:** Unit tests for [`../../src/chip/`](../../src/chip/README.md).
> **Edit here to:** test layouts, collision checks, frequency plans, yield or designed devices.
> **Not here:** the code under test, in [`../../src/chip/`](../../src/chip/README.md).

Each test states the chip's figures itself (`spec` in `chip_tests.rs`, with the exchange rate and
`ZZ` budget as arguments), never the runner's typical chip, whose values may change.

| File | Job |
| --- | --- |
| `layout_tests.rs` | Each shape's couplers and neighbours counted by hand (a grid of `r × c` has `r(c − 1) + c(r − 1)`), neighbours one apart; a heavy hexagon is loops of twelve, every bridge has two neighbours and no qubit more than three, and three chains of nine make 32 qubits and 34 couplers; the smallest layout of each shape for 1 to 40 qubits is connected and large enough; pairs sharing a neighbour found with every neighbour they share; layouts too small refused. |
| `plan_tests.rs` | Two coupled qubits collide at `Δ ≈ 0`, `Δ + α ≈ 0` and `Δ − α ≈ 0`, each named, and 100 MHz apart give the physics layer's `ZZ` and a margin of 75 MHz; the coupling through a shared neighbour, as `check` works it out, matches the splitting of the three levels found exactly by Jacobi's method; colourings keep every pair that could collide apart, lines, rings and heavy hexagons within a reach of two, a pentagon five colours; a line of three is planned 160 MHz apart, as the `ZZ` budget's closed form says, and every shape with no collision; a budget below what any plan reaches is refused with the best one (76.2 kHz at the edge of a collision); the yield of a pair matches the Gaussian mass outside its collisions (Simpson's rule) within five standard errors, and falls as the scatter grows; a chip as made has the mean and spread of its scatter (five standard errors over 20 000 chips), is the plan with none, and is the same for the same seed; the margin names its tightest pair, a pair coupled through a neighbour among them; a planned chip's device has each coupler's `ZZ` and each qubit's thermal population. |
| `chip_tests.rs` | Every shape at 4, 9 and 16 qubits is designed with no collision and its device runs its couplers; on a six-qubit Fourier round trip a grid needs fewer swaps than a line and reads the answer more often; at 16 qubits a heavy hexagon keeps more margin than a grid and yields far more, as much as a line; without `ZZ` the right answer comes up more often than the twirled prediction, and the chip's own `ZZ` lowers it on every shape. |

## Shown to bite

2026-12-27, each break made on purpose and undone:

- The coupling through a neighbour without its `½`:
  `qubits_sharing_a_neighbour_couple_through_it_as_eliminating_the_middle_gives` fails.
- The `|11⟩`–`|20⟩` gap as `Δ − 2α` in place of `Δ + α`:
  `coupled_qubits_collide_where_a_gap_closes_against_the_coupling` and five more fail.
- The colouring's reach not enforced:
  `colouring_keeps_every_pair_that_could_collide_apart_with_the_smallest_reach` fails.
- Pairs sharing a neighbour left out of the colouring: the colouring test and five more fail.
- The collision width `g · 0.1` in place of `g / 0.1`: six tests fail.
- Box–Muller's radius `√(−ln u)` in place of `√(−2 ln u)`:
  `the_yield_of_a_pair_is_the_gaussian_mass_outside_its_collisions` and the shape comparison fail.
- A heavy hexagon's odd gaps bridged at the same columns as the even ones:
  `a_heavy_hexagon_is_loops_of_twelve_with_at_most_three_neighbours` fails.
- The device built with twice the exchange rate:
  `a_planned_chip_is_a_device_whose_coupling_follows_from_its_frequencies` fails.
