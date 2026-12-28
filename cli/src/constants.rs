//! The runner's defaults: what a run uses when the command line does not say.

/// How many shots a trajectory engine runs when `--shots` is not given.
///
/// **Why this value:** a probability estimated from `N` shots has a standard error of
/// `√(p(1 − p)/N)`, at most `0.5/√N`; 1000 shots puts that below 0.016, enough to see a program's
/// main outcomes, and runs in well under a second for the circuits the language's examples hold.
///
/// **Used by:** `options.rs`, as the default of `--shots`.
///
/// **If it changes:** larger gives finer estimates and slower runs, in proportion; smaller makes
/// the printed standard errors grow as `1/√N`.
pub const DEFAULT_SHOTS: usize = 1000;

/// The seed a trajectory engine draws from when `--seed` is not given.
///
/// **Why it exists:** every run here is reproducible. A fixed default means running the same
/// command twice prints the same numbers, and the seed is printed with them, so a run can always
/// be repeated or varied on purpose.
///
/// **Used by:** `options.rs`, as the default of `--seed`.
///
/// **If it changes:** default runs give different (equally valid) samples than before.
pub const DEFAULT_SEED: u64 = 1;

/// How many outcomes are printed when `--top` is not given, the likeliest first.
///
/// **Why this value:** a program with many bits has up to `2ⁿ` outcomes; 16 fills a screen with
/// the ones that matter, and every outcome of a four-bit program fits.
///
/// **Used by:** `options.rs`, as the default of `--top`.
///
/// **If it changes:** only how many lines are printed; the run itself is the same.
pub const DEFAULT_TOP: usize = 16;

/// The GHZ sizes `qsim experiment ghz` sweeps when `--sizes` is not given.
///
/// **Why these:** from two qubits to 20, doubling at first and then in steps of four, so the
/// exponential decay with size shows, the exact engine is compared up to its limit of 12, and the
/// whole sweep runs in a few minutes on the CPU. Larger sizes (up to 30 on the CPU, and what the
/// GPU holds) are asked for with `--sizes`.
///
/// **Used by:** `options.rs`, as the default of `--sizes`.
///
/// **If it changes:** only which sizes a default run shows and how long it takes; each time per
/// trajectory roughly doubles with every qubit added.
pub const EXPERIMENT_SIZES: [usize; 6] = [2, 4, 8, 12, 16, 20];

/// How many shots each trajectory engine runs per size in `qsim experiment ghz`, when `--shots`
/// is not given.
///
/// **Why this value:** one trajectory's value of `⟨X⊗…⊗X⟩` lies between −1 and 1, so its spread
/// is at most 1, and the average of 400 has a standard error of at most 0.05: enough to tell
/// `e^(−n·t/T2)` from its neighbours at the sizes swept.
///
/// **Used by:** `options.rs`, as the default of the experiment's `--shots`.
///
/// **If it changes:** errors shrink as `1/√N`, and the run takes `N` times one trajectory.
pub const EXPERIMENT_SHOTS: usize = 400;

/// How long the GHZ state is left to dephase, in seconds.
///
/// **Why this value:** with [`GHZ_T2_S`], each qubit keeps `e^(−0.05)` of its coherence, so a GHZ
/// state keeps `e^(−0.05·n)`: 0.90 at 2 qubits, 0.37 at 20, 0.22 at 30. The decay is visible
/// across the whole sweep and never falls into the shot noise.
///
/// **Used by:** `experiment.rs`, written into each size's program as `q.wait(…)`.
///
/// **If it changes:** with `n·t/T2` large the coherence is too small to measure against the
/// standard error; with it small the decay hardly shows.
pub const GHZ_WAIT_S: f64 = 5e-6;

/// Each qubit's dephasing time `T2` in the experiment's device, in seconds; `T1` is infinite, so
/// dephasing is the only noise.
///
/// **Why this value:** a typical transmon's `T2`; only `GHZ_WAIT_S / GHZ_T2_S` matters.
///
/// **Used by:** `experiment.rs`, written into each size's device file.
///
/// **If it changes:** the coherence at every size changes as `e^(−n·t/T2)` says.
pub const GHZ_T2_S: f64 = 100e-6;

/// How far off each qubit's frequency is made, as the spread of a Gaussian, when `--chip`
/// reports a design's yield; in hertz.
///
/// **Why this value:** fixed-frequency transmons land within a few tens of megahertz of their
/// target once made, set by how evenly their junctions are made; 20 MHz is a middling chip.
///
/// **Used by:** `run.rs` (`--chip`), the yield it prints.
///
/// **If it changes:** the yield printed changes; nothing else does (the plan is the same).
pub const CHIP_SCATTER_HZ: f64 = 20e6;

/// How many chips are made, in simulation, to estimate a design's yield.
///
/// **Why this value:** a fraction from `N` samples has a standard error of at most
/// `0.5/√N`, about 0.011 at 2000, fine enough to tell shapes apart; it takes milliseconds.
///
/// **Used by:** `run.rs` (`--chip`).
///
/// **If it changes:** more is steadier and slower, fewer the reverse.
pub const CHIP_YIELD_SAMPLES: usize = 2000;
