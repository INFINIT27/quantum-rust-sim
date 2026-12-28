//! Choosing each qubit's frequency, and checking the choice.
//!
//! # Why frequencies must differ
//!
//! A qubit with a fixed frequency is driven by a pulse at that frequency, and two coupled qubits
//! stay two separate qubits only while the coupling `g` is small against every gap between the
//! levels it joins (`physics/coupling.rs`, where the `ZZ` shift is derived by perturbation theory
//! in `g/gap`). For two coupled qubits A and B with `Δ = f_A − f_B`, those gaps are three:
//!
//! - `|Δ|`, between `|10⟩` and `|01⟩`: if it closes, the excitation hops back and forth between
//!   them and neither qubit keeps its state;
//! - `|Δ + α_A|`, between `|11⟩` and `|20⟩`, and `|Δ − α_B|`, between `|11⟩` and `|02⟩`: if one
//!   closes, both qubits excited leak into a second level, and `ZZ` grows without bound.
//!
//! A gap smaller than `g / MAX_COUPLING_TO_GAP` is a *collision*: the same bound under which the
//! `ZZ` formula holds.
//!
//! # Qubits that share a neighbour
//!
//! Two qubits A and B that are not coupled, but are both coupled to M (by `g_A` and `g_B`), still
//! talk through M. With one excitation among the three, the states are `|A⟩`, `|M⟩`, `|B⟩` (which
//! qubit holds it), of energies `f_A`, `f_M`, `f_B`, and `V` joins `|A⟩` and `|B⟩` to `|M⟩` only.
//! Write a level as `x_A|A⟩ + x_B|B⟩ + c|M⟩` and project `H|ψ⟩ = E|ψ⟩` onto `⟨M|`:
//! `g_A·x_A + g_B·x_B + f_M·c = E·c`, so `c = (g_A·x_A + g_B·x_B)/(E − f_M)`. Put that into the
//! rows for `A` and `B`, and what is left is a 2×2 problem for `(x_A, x_B)` alone:
//!
//! ```text
//! [ f_A + g_A²/(E − f_M)     g_A·g_B/(E − f_M) ] [x_A]       [x_A]
//! [ g_A·g_B/(E − f_M)     f_B + g_B²/(E − f_M) ] [x_B]  = E· [x_B]
//! ```
//!
//! M has been taken out exactly; the price is that `E` appears inside. For the levels near A and
//! B, `E` is close to `f_A` and `f_B`, and to second order in `g` either can stand in for it, so
//! the coupling of A and B through M is
//!
//! ```text
//! J = (g_A·g_B / 2)·(1/(f_A − f_M) + 1/(f_B − f_M))
//! ```
//!
//! (the two choices averaged, which keeps the formula the same with A and B exchanged). Through
//! several shared neighbours the couplings add. Then A and B are two qubits with a coupling `J`,
//! and the same rule holds for them: `|f_A − f_B|` must be large against `|J|`.
//!
//! # A plan: colours first, then frequencies
//!
//! So every pair that is coupled or shares a neighbour needs different frequencies. Giving each
//! qubit a *colour* (a number) so that no two such qubits share one is colouring a graph. A qubit
//! and its `d` neighbours all need different colours (any two of the neighbours share the
//! qubit), so at least `d + 1` are needed.
//!
//! The colours become frequencies in order, a step `s` apart, so two coupled qubits whose colours
//! differ by `r` are `r·s` apart. The largest such `r`, the colouring's *reach*, decides how wide
//! `s` can be: `ZZ` grows with the detuning (below), so the farthest pair of neighbours must stay
//! within what the budget allows, and `s` is that divided by the reach. A wide `s` is margin
//! against the first collision. So the colouring wanted has the smallest reach, then the fewest
//! colours. It is found by trying each reach from 1 up and each number of colours from `d + 1` up,
//! by backtracking: colour the qubits one at a time (in breadth-first order, so each has coloured
//! neighbours to respect), each the lowest colour allowed near it, and on a dead end go back to
//! the last choice that had another. That search can take exponentially long, so each try stops
//! after `MAX_COLOURING_STEPS`, and if none succeeds a greedy colouring is kept (each qubit the
//! lowest free colour, no going back, any reach). Each colour then gets a frequency: `k` colours sit evenly spaced by `s` about the middle of the
//! band, and which colour gets which slot is free. The plan tries every spacing on a grid of
//! `PLAN_STEP_RESOLUTION_HZ` that fits in the band, and every order of the colours (up to
//! `MAX_PERMUTED_COLOURS` of them), and keeps the plan with the largest *margin*: how far, in
//! hertz, the closest gap is from becoming a collision, among the plans whose largest `ZZ` stays
//! within the budget.
//!
//! **Why a budget and a margin pull apart.** With equal anharmonicities `α`, the `ZZ` formula is
//! `4g²α/(Δ² − α²)`: smallest at `Δ = 0`, where it is `4g²/|α|` (76 kHz for `g` = 2.5 MHz and
//! `α` = −330 MHz, a floor no plan goes below), and growing without bound as `|Δ|` nears `|α|`. Close
//! frequencies keep `ZZ` low but are close to the first collision; far ones approach the second.
//! A chip is made with its frequencies off by a random amount, so the plan wants the largest
//! margin it can have with `ZZ` still low enough.
//!
//! # Fabrication yield
//!
//! A fixed-frequency qubit's frequency is set by its Josephson junction, made to within a few
//! percent, so each qubit of a real chip lands off its planned frequency by a random amount. Model
//! it as Gaussian with spread `σ`, independent for each qubit; the *yield* is the fraction of
//! chips with no collision. It is estimated by drawing chips: `N` of them, `k` without collision,
//! `p̂ = k/N` with standard error `√(p̂(1 − p̂)/N)`.
//!
//! **Gaussian draws from uniform ones (Box–Muller).** Two independent standard Gaussians `(x, y)`
//! have density `e^(−(x² + y²)/2)/2π`; in polar coordinates `dx dy = r dr dθ`, so the angle `θ` is
//! uniform and `P(r > R) = ∫_R^∞ e^(−r²/2) r dr = e^(−R²/2)`. A uniform `u` in `(0, 1]` has
//! `P(−2 ln u > R²) = P(u < e^(−R²/2)) = e^(−R²/2)`, the same. So `r = √(−2 ln u₁)`,
//! `θ = 2π·u₂`, and `x = r·cos θ` is a standard Gaussian.

use std::collections::HashMap;

use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

use crate::chip::constants::{MAX_COLOURING_STEPS, MAX_PERMUTED_COLOURS, PLAN_STEP_RESOLUTION_HZ};
use crate::chip::layout::Layout;
use crate::circuit::GateKind;
use crate::error::Error;
use crate::noise::{Coupling, Device, GateSpec, QubitPhysics, ReadoutError};
use crate::physics::constants::MAX_COUPLING_TO_GAP;
use crate::physics::zz_shift_hz;

/// What a chip is to be made of: its qubits, the band their frequencies must lie in, its
/// couplers, the `ZZ` it can bear, and the measured figures a device needs besides.
#[derive(Clone, Debug, PartialEq)]
pub struct ChipSpec {
    /// The lowest and highest qubit frequency allowed, in hertz.
    pub band_hz: [f64; 2],
    /// Every qubit's anharmonicity `f₁₂ − f₀₁`, in hertz (negative for transmons).
    pub anharmonicity_hz: f64,
    /// Every coupler's exchange rate `g/2π`, in hertz.
    pub exchange_hz: f64,
    /// The largest `ZZ` shift a coupler may have, in hertz.
    pub zz_budget_hz: f64,
    /// The temperature of the chip's surroundings, in kelvin.
    pub temperature_k: f64,
    /// Every qubit's `T1`, in seconds.
    pub t1_s: f64,
    /// Every qubit's `T2`, in seconds.
    pub t2_s: f64,
    /// Every qubit's readout error.
    pub readout: ReadoutError,
    /// The probability that a reset leaves a qubit in `|1⟩`.
    pub reset_error: f64,
    /// The gates the chip runs, with their times and errors.
    pub gates: HashMap<GateKind, GateSpec>,
    /// How long a measurement takes, in seconds.
    pub measure_seconds: f64,
    /// How long a reset takes, in seconds.
    pub reset_seconds: f64,
}

/// Which levels of two coupled qubits come too close.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Levels {
    /// `|10⟩` and `|01⟩`: the two frequencies themselves.
    OneExcitation,
    /// `|11⟩` and `|20⟩`: the first qubit's second level.
    SecondOfFirst,
    /// `|11⟩` and `|02⟩`: the second qubit's second level.
    SecondOfSecond,
}

/// A gap too small for the coupling across it. See the module documentation.
#[derive(Clone, Debug, PartialEq)]
pub enum Collision {
    /// Two coupled qubits.
    Coupled {
        /// The first qubit.
        a: usize,
        /// The second.
        b: usize,
        /// Which levels meet.
        levels: Levels,
        /// The gap between them, in hertz.
        gap_hz: f64,
    },
    /// Two qubits coupled through the neighbours they share.
    ThroughNeighbours {
        /// The first qubit.
        a: usize,
        /// The second.
        b: usize,
        /// Their coupling `J` through their shared neighbours, in hertz.
        coupling_hz: f64,
        /// Their detuning `|f_a − f_b|`, in hertz.
        gap_hz: f64,
    },
}

/// What a set of frequencies does on a layout.
#[derive(Clone, Debug, PartialEq)]
pub struct Check {
    /// Each coupler's `ZZ` shift in hertz, in the layout's order; `None` where it collides.
    pub zz_hz: Vec<Option<f64>>,
    /// The largest `|ZZ|` among couplers that do not collide, in hertz.
    pub worst_zz_hz: f64,
    /// How far, in hertz, the closest gap is from a collision; negative if one has happened.
    pub margin_hz: f64,
    /// The two qubits whose gap sets [`Check::margin_hz`], coupled or sharing a neighbour; `None`
    /// on a chip with no pair to check.
    pub tightest: Option<(usize, usize)>,
    /// Every collision.
    pub collisions: Vec<Collision>,
}

/// Each qubit's colour, so that no two qubits that are coupled or share a neighbour have the
/// same one, with as few colours as the search finds. See the module documentation.
pub fn colour(layout: &Layout) -> Vec<usize> {
    let n = layout.num_qubits();
    let mut near: Vec<Vec<usize>> = (0..n).map(|q| layout.neighbours(q)).collect();
    let fewest = near.iter().map(|q| q.len() + 1).max().unwrap_or(1);
    for (a, b, _) in layout.next_nearest() {
        near[a].push(b);
        near[b].push(a);
    }
    let order = breadth_first(layout);
    let coupled: Vec<Vec<usize>> = (0..n).map(|q| layout.neighbours(q)).collect();
    // Greedy: each qubit the lowest colour free near it, any reach.
    let mut greedy: Vec<Option<usize>> = vec![None; n];
    for &q in &order {
        greedy[q] = allowed(&near[q], &coupled[q], &greedy, 0, usize::MAX, usize::MAX);
    }
    let greedy: Vec<usize> = greedy
        .into_iter()
        .map(|c| c.expect("all coloured"))
        .collect();
    let most = greedy.iter().max().map_or(1, |c| c + 1).max(fewest) + 2;
    for reach in 1..most {
        for k in fewest..=most {
            if let Some(found) = backtrack(&near, &coupled, &order, k, reach) {
                return found;
            }
        }
    }
    greedy
}

/// The largest difference of colours between two coupled qubits.
pub fn reach(layout: &Layout, colours: &[usize]) -> usize {
    layout
        .couplers()
        .iter()
        .map(|&(a, b)| colours[a].abs_diff(colours[b]))
        .max()
        .unwrap_or(0)
}

/// The qubits in breadth-first order from qubit 0, then any not reached, each piece likewise.
fn breadth_first(layout: &Layout) -> Vec<usize> {
    let n = layout.num_qubits();
    let mut seen = vec![false; n];
    let mut order = Vec::with_capacity(n);
    for start in 0..n {
        if seen[start] {
            continue;
        }
        seen[start] = true;
        let mut queue = std::collections::VecDeque::from([start]);
        while let Some(q) = queue.pop_front() {
            order.push(q);
            for p in layout.neighbours(q) {
                if !seen[p] {
                    seen[p] = true;
                    queue.push_back(p);
                }
            }
        }
    }
    order
}

/// The lowest colour from `from` up, below `k`, that none of `near` has and that is within
/// `reach` of every coloured qubit in `coupled`; `None` if there is none.
fn allowed(
    near: &[usize],
    coupled: &[usize],
    colours: &[Option<usize>],
    from: usize,
    k: usize,
    reach: usize,
) -> Option<usize> {
    (from..k).find(|&c| {
        near.iter().all(|&p| colours[p] != Some(c))
            && coupled
                .iter()
                .all(|&p| colours[p].is_none_or(|d| d.abs_diff(c) <= reach))
    })
}

/// A colouring with `k` colours and the given reach, by backtracking in `order`; `None` if there
/// is none or the search passes `MAX_COLOURING_STEPS`.
fn backtrack(
    near: &[Vec<usize>],
    coupled: &[Vec<usize>],
    order: &[usize],
    k: usize,
    reach: usize,
) -> Option<Vec<usize>> {
    let mut colours: Vec<Option<usize>> = vec![None; near.len()];
    // The colour to try next at each position of `order`.
    let mut next = vec![0usize; order.len()];
    let mut i = 0;
    for _ in 0..MAX_COLOURING_STEPS {
        if i == order.len() {
            return Some(
                colours
                    .into_iter()
                    .map(|c| c.expect("all coloured"))
                    .collect(),
            );
        }
        let q = order[i];
        colours[q] = None;
        if let Some(c) = allowed(&near[q], &coupled[q], &colours, next[i], k, reach) {
            colours[q] = Some(c);
            next[i] = c + 1;
            i += 1;
            if i < order.len() {
                next[i] = 0;
            }
        } else if i == 0 {
            return None;
        } else {
            i -= 1;
        }
    }
    None
}

/// What `frequencies_hz` do on `layout` with `spec`'s anharmonicity and coupling: each coupler's
/// `ZZ`, every collision, and the margin. See the module documentation. Errors if the number of
/// frequencies is not the number of qubits, or one is not finite and positive.
pub fn check(layout: &Layout, spec: &ChipSpec, frequencies_hz: &[f64]) -> Result<Check, Error> {
    if frequencies_hz.len() != layout.num_qubits() {
        return Err(Error::WrongQubitCount {
            expected: layout.num_qubits(),
            given: frequencies_hz.len(),
        });
    }
    if frequencies_hz.iter().any(|f| !f.is_finite() || *f <= 0.0) {
        return Err(Error::NotFinite("frequency_hz"));
    }
    let (g, alpha) = (spec.exchange_hz.abs(), spec.anharmonicity_hz);
    let mut out = Check {
        zz_hz: Vec::new(),
        worst_zz_hz: 0.0,
        margin_hz: f64::INFINITY,
        tightest: None,
        collisions: Vec::new(),
    };
    // A gap is safe while g ≤ MAX_COUPLING_TO_GAP·gap: it has gap − g/MAX_COUPLING_TO_GAP to spare.
    let gap = |out: &mut Check, pair: (usize, usize), gap_hz: f64, coupling_hz: f64| {
        let spare = gap_hz.abs() - coupling_hz.abs() / MAX_COUPLING_TO_GAP;
        if spare < out.margin_hz {
            out.margin_hz = spare;
            out.tightest = Some(pair);
        }
        spare < 0.0
    };
    for &(a, b) in layout.couplers() {
        let delta = frequencies_hz[a] - frequencies_hz[b];
        let mut collided = false;
        for (levels, gap_hz) in [
            (Levels::OneExcitation, delta),
            (Levels::SecondOfFirst, delta + alpha),
            (Levels::SecondOfSecond, delta - alpha),
        ] {
            if gap(&mut out, (a, b), gap_hz, g) {
                out.collisions.push(Collision::Coupled {
                    a,
                    b,
                    levels,
                    gap_hz: gap_hz.abs(),
                });
                collided = true;
            }
        }
        let zz = if collided {
            None
        } else {
            Some(zz_shift_hz(
                spec.exchange_hz,
                frequencies_hz[a],
                frequencies_hz[b],
                alpha,
                alpha,
            )?)
        };
        if let Some(zz) = zz {
            out.worst_zz_hz = out.worst_zz_hz.max(zz.abs());
        }
        out.zz_hz.push(zz);
    }
    for (a, b, shared) in layout.next_nearest() {
        let (fa, fb) = (frequencies_hz[a], frequencies_hz[b]);
        let coupling_hz: f64 = shared
            .iter()
            .map(|&m| {
                let fm = frequencies_hz[m];
                g * g / 2.0 * (1.0 / (fa - fm) + 1.0 / (fb - fm))
            })
            .sum();
        // A shared neighbour at the same frequency as a or b is a collision of coupled qubits,
        // already counted; the formula does not hold there.
        if !coupling_hz.is_finite() {
            continue;
        }
        if gap(&mut out, (a, b), fa - fb, coupling_hz) {
            out.collisions.push(Collision::ThroughNeighbours {
                a,
                b,
                coupling_hz: coupling_hz.abs(),
                gap_hz: (fa - fb).abs(),
            });
        }
    }
    Ok(out)
}

/// A frequency plan: each qubit's colour and frequency, and what they do.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    /// Each qubit's colour ([`colour`]).
    pub colours: Vec<usize>,
    /// Each qubit's frequency, in hertz.
    pub frequencies_hz: Vec<f64>,
    /// What the frequencies do ([`check`]).
    pub check: Check,
}

/// The plan with the largest margin among those with no collision and every `ZZ` within the
/// budget. See the module documentation. Errors with [`Error::NoFrequencyPlan`] if there is
/// none, saying the smallest largest `ZZ` a plan without collision could have.
pub fn plan(layout: &Layout, spec: &ChipSpec) -> Result<Plan, Error> {
    let colours = colour(layout);
    let k = colours.iter().max().map_or(1, |c| c + 1);
    let [low, high] = spec.band_hz;
    let middle = (low + high) / 2.0;
    let mut spacings = vec![0.0];
    if k > 1 {
        let widest = (high - low) / (k - 1) as f64;
        spacings = (1..)
            .map(|i| i as f64 * PLAN_STEP_RESOLUTION_HZ)
            .take_while(|s| *s <= widest)
            .collect();
    }
    let orders: Vec<Vec<usize>> = if k <= MAX_PERMUTED_COLOURS {
        permutations(k)
    } else {
        vec![(0..k).collect()]
    };
    let mut best: Option<Plan> = None;
    let mut smallest_zz = f64::INFINITY;
    for &spacing in &spacings {
        for order in &orders {
            let frequencies_hz: Vec<f64> = colours
                .iter()
                .map(|&c| middle + (order[c] as f64 - (k - 1) as f64 / 2.0) * spacing)
                .collect();
            let result = check(layout, spec, &frequencies_hz)?;
            if !result.collisions.is_empty() {
                continue;
            }
            smallest_zz = smallest_zz.min(result.worst_zz_hz);
            if result.worst_zz_hz > spec.zz_budget_hz {
                continue;
            }
            if best
                .as_ref()
                .is_none_or(|b| result.margin_hz > b.check.margin_hz)
            {
                best = Some(Plan {
                    colours: colours.clone(),
                    frequencies_hz,
                    check: result,
                });
            }
        }
    }
    best.ok_or(Error::NoFrequencyPlan {
        smallest_zz_hz: smallest_zz,
    })
}

/// Every order of `0..k`.
fn permutations(k: usize) -> Vec<Vec<usize>> {
    if k == 0 {
        return vec![Vec::new()];
    }
    let mut out = Vec::new();
    for rest in permutations(k - 1) {
        for place in 0..k {
            let mut order = rest.clone();
            order.insert(place, k - 1);
            out.push(order);
        }
    }
    out
}

/// The fraction of `samples` chips, each qubit's frequency off its plan by a Gaussian of spread
/// `scatter_hz`, that have no collision; the draws come from `seed`. See the module documentation.
/// Errors if `samples` is 0, `scatter_hz` is negative or not finite, or as [`check`] does.
pub fn fabrication_yield(
    layout: &Layout,
    spec: &ChipSpec,
    frequencies_hz: &[f64],
    scatter_hz: f64,
    samples: usize,
    seed: u64,
) -> Result<f64, Error> {
    crate::error::within("scatter_hz", scatter_hz, 0.0, f64::MAX)?;
    if samples == 0 {
        return Err(Error::OutOfRange {
            name: "samples",
            value: 0.0,
            min: 1.0,
            max: f64::INFINITY,
        });
    }
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let mut working = 0;
    for _ in 0..samples {
        let made = scattered(frequencies_hz, scatter_hz, &mut rng);
        if check(layout, spec, &made)?.collisions.is_empty() {
            working += 1;
        }
    }
    Ok(working as f64 / samples as f64)
}

/// One chip as made: each qubit's frequency off its plan by a Gaussian of spread `scatter_hz`,
/// the draws from `seed`. The chips [`fabrication_yield`] counts are made the same way. Errors if
/// `scatter_hz` is negative or not finite.
pub fn made(frequencies_hz: &[f64], scatter_hz: f64, seed: u64) -> Result<Vec<f64>, Error> {
    crate::error::within("scatter_hz", scatter_hz, 0.0, f64::MAX)?;
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    Ok(scattered(frequencies_hz, scatter_hz, &mut rng))
}

/// Each frequency plus `scatter_hz` times a standard Gaussian draw.
fn scattered(frequencies_hz: &[f64], scatter_hz: f64, rng: &mut ChaCha8Rng) -> Vec<f64> {
    frequencies_hz
        .iter()
        .map(|f| f + scatter_hz * gaussian(rng))
        .collect()
}

/// A standard Gaussian draw, by Box–Muller. See the module documentation.
fn gaussian(rng: &mut ChaCha8Rng) -> f64 {
    // `gen` is in [0, 1); 1 − it is in (0, 1], so the logarithm is finite.
    let u1: f64 = 1.0 - rng.gen::<f64>();
    let u2: f64 = rng.gen();
    (-2.0 * u1.ln()).sqrt() * (std::f64::consts::TAU * u2).cos()
}

/// The device a chip makes: each qubit at its planned frequency with `spec`'s figures, each
/// coupler with `spec`'s exchange rate, through [`Device::from_physics`] (thermal populations
/// and `ZZ` couplings from the physics). Errors as that does.
pub fn device(layout: &Layout, spec: &ChipSpec, frequencies_hz: &[f64]) -> Result<Device, Error> {
    let qubits: Vec<QubitPhysics> = frequencies_hz
        .iter()
        .map(|&frequency_hz| QubitPhysics {
            frequency_hz,
            anharmonicity_hz: spec.anharmonicity_hz,
            temperature_k: spec.temperature_k,
            t1_s: spec.t1_s,
            t2_s: spec.t2_s,
            readout: spec.readout,
            reset_error: spec.reset_error,
        })
        .collect();
    let couplings: Vec<Coupling> = layout
        .couplers()
        .iter()
        .map(|&(a, b)| Coupling {
            a,
            b,
            exchange_hz: spec.exchange_hz,
        })
        .collect();
    Device::from_physics(
        &qubits,
        &couplings,
        spec.gates.clone(),
        spec.measure_seconds,
        spec.reset_seconds,
    )
}

#[cfg(test)]
#[path = "../../tst/chip/plan_tests.rs"]
mod tests;
