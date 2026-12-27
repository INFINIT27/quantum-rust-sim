//! The chip-design layer's tunable values: how finely a frequency plan is searched, and the
//! figures of a typical transmon chip that the runner designs with.
//!
//! The typical figures are those of current fixed-frequency transmon chips in general, not one
//! published chip's calibration: the same as the runner's `line_of_five.qdev`, with the levels and
//! couplers a design needs besides.

/// The step of the grid of spacings a frequency plan tries, in hertz.
///
/// **Why this value:** collisions are tens of megahertz wide (`g / MAX_COUPLING_TO_GAP` for a few
/// megahertz of coupling), and a chip's frequencies scatter by tens of megahertz when it is made,
/// so a plan finer than 5 MHz cannot be told apart from its neighbours once made; it is also fine
/// enough that the best plan is never more than 2.5 MHz of margin from the best on a finer grid.
///
/// **Used by:** `plan.rs` (`plan`).
///
/// **If it changes:** smaller makes planning slower (as `1/step`) for no margin that survives
/// fabrication; larger can miss the plans with the most margin.
pub const PLAN_STEP_RESOLUTION_HZ: f64 = 5e6;

/// The most colours whose every order a frequency plan tries.
///
/// **Why this value:** `k` colours have `k!` orders: 720 at six, tried at every spacing, which is
/// still quick. Lines, rings and heavy hexagons need three or four colours and grids five, so
/// every shape here is searched in full.
///
/// **Used by:** `plan.rs` (`plan`); with more colours it tries them in order only.
///
/// **If it changes:** larger makes a layout with many colours very slow to plan (`k!`); smaller
/// leaves grids with one order only, and less margin.
pub const MAX_PERMUTED_COLOURS: usize = 6;

/// How many steps one try of the colouring search (one reach, one number of colours) may take
/// before it gives up.
///
/// **Why this value:** the shapes here are coloured in a few thousand steps at the sizes a
/// simulation can run, or shown to have no colouring of a reach in about as many; 200 000 steps
/// is a few milliseconds, so the few dozen tries a layout can need stay well under a second.
///
/// **Used by:** `plan.rs` (`colour`).
///
/// **If it changes:** smaller may settle for more colours on large layouts; larger only makes
/// those slower to plan.
pub const MAX_COLOURING_STEPS: usize = 200_000;

/// The band a typical chip's qubit frequencies lie in, in hertz: 4.8 to 5.3 GHz.
///
/// **Why this value:** fixed-frequency transmons sit near 5 GHz, where a qubit is cold enough at
/// tens of millikelvin and its control electronics are ordinary; the band is a few anharmonicities
/// wide, room for the four or five frequencies a plan needs.
///
/// **Used by:** `typical_transmon`.
///
/// **If it changes:** narrower leaves less room between frequencies and less margin; wider lets
/// neighbours sit an anharmonicity apart, which the plan must then avoid.
pub const TYPICAL_BAND_HZ: [f64; 2] = [4.8e9, 5.3e9];

/// A typical transmon's anharmonicity, `f₁₂ − f₀₁`, in hertz: −330 MHz.
///
/// **Why this value:** a transmon's anharmonicity is about minus its charging energy, a few hundred
/// megahertz by design: large enough that a pulse on the first step leaves the second alone, small
/// enough that the qubit is insensitive to stray charge.
///
/// **Used by:** `typical_transmon`.
///
/// **If it changes:** it sets where the second collision lies (`|Δ| = |α|`) and how large `ZZ` is.
pub const TYPICAL_ANHARMONICITY_HZ: f64 = -330e6;

/// A typical coupler's exchange rate `g/2π`, in hertz: 1.8 MHz.
///
/// **Why this value:** a couple of megahertz couples neighbours fast enough for a two-qubit gate of
/// a few hundred nanoseconds, while the `ZZ` it leaves on (`4g²/|α|` at the least, 39 kHz here)
/// stays well inside the budget below; collisions are then 18 MHz wide
/// (`g / MAX_COUPLING_TO_GAP`). At 2.5 MHz the least `ZZ` is 76 kHz, and a 6-qubit Fourier
/// round trip on a ring read its answer a fifth as often as with no `ZZ` at all.
///
/// **Used by:** `typical_transmon`.
///
/// **If it changes:** `ZZ` grows as `g²`, and every collision widens in proportion.
pub const TYPICAL_EXCHANGE_HZ: f64 = 1.8e6;

/// The largest `ZZ` shift a typical design accepts on a coupler, in hertz: 60 kHz.
///
/// **Why this value:** an idle qubit picks up `2π·ζ·t` from each neighbour: over a 200 ns gate,
/// 60 kHz is `0.075` rad, and over the 1 µs of a measurement `0.38` rad, so a circuit of a few
/// hundred gates already turns its phases visibly. Below the least `ZZ` of the coupler above
/// (39 kHz) no plan exists; 60 kHz lets neighbours sit up to about 190 MHz apart.
///
/// **Used by:** `typical_transmon`.
///
/// **If it changes:** lower forces frequencies closer together (less margin); higher lets idle
/// qubits pick up more phase from their neighbours.
pub const TYPICAL_ZZ_BUDGET_HZ: f64 = 60e3;

/// The temperature around a typical chip, in kelvin: 50 mK.
///
/// **Why this value:** the effective temperature of a transmon in a dilution refrigerator, warmer
/// than the plate it sits on; at 5 GHz it leaves a qubit excited about 0.8% of the time.
///
/// **Used by:** `typical_transmon`.
///
/// **If it changes:** warmer qubits start and relax towards a more excited state.
pub const TYPICAL_TEMPERATURE_K: f64 = 0.050;

/// A typical qubit's `T1`, in seconds: 100 µs.
///
/// **Why this value:** current transmons reach 100 to 300 µs; 100 is a fair middle.
///
/// **Used by:** `typical_transmon`.
///
/// **If it changes:** every relaxation and the gates' share of it scale with it.
pub const TYPICAL_T1_S: f64 = 100e-6;

/// A typical qubit's `T2`, in seconds: 80 µs.
///
/// **Why this value:** a little below `T1`, as dephasing adds to decay; at most `2·T1`, which
/// the master equation requires.
///
/// **Used by:** `typical_transmon`.
///
/// **If it changes:** idle qubits lose phase faster or slower; above `2·T1` it is refused.
pub const TYPICAL_T2_S: f64 = 80e-6;

/// A typical readout's chances of misreading `0` and `1`: 2% and 4%.
///
/// **Why this value:** a `1` is misread more often, as it can decay during the readout.
///
/// **Used by:** `typical_transmon`.
///
/// **If it changes:** every measured outcome is scrambled more or less.
pub const TYPICAL_READOUT_FLIPS: [f64; 2] = [0.02, 0.04];

/// A typical reset's chance of leaving a qubit in `|1⟩`: 1%.
///
/// **Why this value:** an active reset is a measurement and a correction, wrong about as often as
/// a readout is.
///
/// **Used by:** `typical_transmon`.
///
/// **If it changes:** programs that reuse qubits start them less cleanly.
pub const TYPICAL_RESET_ERROR: f64 = 0.01;

/// A typical measurement's and reset's durations, in seconds: 1 µs and 500 ns.
///
/// **Why this value:** a readout resonator needs about a microsecond to tell the states apart.
///
/// **Used by:** `typical_transmon`.
///
/// **If it changes:** other qubits idle, and relax, for longer while one is read.
pub const TYPICAL_MEASURE_RESET_S: [f64; 2] = [1e-6, 500e-9];

/// A typical turn about X: its time in seconds and its published error, 30 ns and 0.05%.
///
/// **Why this value:** a microwave pulse of tens of nanoseconds; errors of a few parts in ten
/// thousand are routine.
///
/// **Used by:** `typical_transmon` (turns about Z are free: a change of reference frame).
///
/// **If it changes:** every one-qubit turn is slower or noisier.
pub const TYPICAL_RX: [f64; 2] = [30e-9, 0.0005];

/// A typical `CZ`: its time in seconds and its published error, 200 ns and 0.8%.
///
/// **Why this value:** two-qubit gates take a few hundred nanoseconds, with errors near 1%, which
/// already include relaxation during the gate (`GateSpec::from_published` takes that out).
///
/// **Used by:** `typical_transmon`.
///
/// **If it changes:** every entangling gate is slower or noisier, the main cost of a fitted program.
pub const TYPICAL_CZ: [f64; 2] = [200e-9, 0.008];
