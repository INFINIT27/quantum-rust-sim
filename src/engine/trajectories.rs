//! The trajectory engine: many runs of the program on a pure state, each with its noise drawn at
//! random.
//!
//! # Why the average is right
//!
//! A channel sends `ψψ†` to `Σₖ Kₖψψ†Kₖ†`, which is the average over a random choice of `k`, taken
//! with probability `pₖ = ‖Kₖψ‖²`, of the pure state `Kₖψ/‖Kₖψ‖` (`crate::noise::channel`). A
//! measurement sends `ψψ†` to `Σ_outcomes Πψψ†Π`, the average over the Born-rule outcome of the
//! collapsed state. Gates act the same way on `ψψ†` and on every term of an average. So by
//! induction over the operations, the average of `ψψ†` over many runs, each making every random
//! choice afresh, is exactly the density matrix the exact engine computes, and a run's statistics
//! converge to it as the number of runs grows.
//!
//! A pure state of `n` qubits needs `2ⁿ` amplitudes against the density matrix's `4ⁿ`, which is
//! what lets this engine reach 30 qubits where the exact one stops at 12.
//!
//! Each run is also one shot: its measurements collapse the state, readout errors are drawn, and
//! the recorded bits are the shot's outcome.
//!
//! # A run depends only on its seed
//!
//! Run `i` draws from ChaCha8 seeded with the run's seed, on stream `i`, so its draws do not depend
//! on which thread runs it or when. Runs are grouped into tasks of `TRAJECTORIES_PER_TASK`, each
//! adding its runs' results in order, and the task totals are added in order. So the same seed
//! gives the same counts and the same averages, to the last bit, on any number of threads.

use std::collections::BTreeMap;

use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use rayon::prelude::*;

use crate::engine::backend::{check_observables, Engine, Estimate, Outcomes};
use crate::engine::constants::TRAJECTORIES_PER_TASK;
use crate::engine::density::Density;
use crate::engine::state::State;
use crate::error::Error;
use crate::linalg::PauliProduct;
use crate::noise::{Form, Op, Program};

/// The most classical bits an outcome may have: outcomes are `u64`s. Not tunable; it is the width
/// of the type.
const MAX_OUTCOME_BITS: usize = u64::BITS as usize; // ALGORITHM CONSTANT: width of u64

/// The trajectory engine: `shots` runs, all derived from `seed`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Trajectories {
    /// How many runs (shots).
    pub shots: usize,
    /// The seed every run's random stream comes from.
    pub seed: u64,
}

/// Everything a trajectory run gives.
#[derive(Clone, Debug, PartialEq)]
pub struct TrajectoryRun {
    /// How many shots recorded each outcome.
    pub counts: BTreeMap<u64, usize>,
    /// Each observable's average over the runs' final states.
    pub expectations: Vec<Estimate>,
    /// The average of `ψψ†` over the runs' final states, if asked for.
    pub density: Option<Density>,
}

/// One task's totals.
struct Totals {
    counts: BTreeMap<u64, usize>,
    sums: Vec<f64>,
    squares: Vec<f64>,
    density: Option<Density>,
}

impl Totals {
    fn new(observables: usize, density: Option<Density>) -> Totals {
        Totals {
            counts: BTreeMap::new(),
            sums: vec![0.0; observables],
            squares: vec![0.0; observables],
            density,
        }
    }

    fn absorb(&mut self, other: Totals) {
        for (k, c) in other.counts {
            *self.counts.entry(k).or_insert(0) += c;
        }
        for (s, o) in self.sums.iter_mut().zip(&other.sums) {
            *s += o;
        }
        for (s, o) in self.squares.iter_mut().zip(&other.squares) {
            *s += o;
        }
        if let (Some(total), Some(part)) = (&mut self.density, &other.density) {
            total.add(part, 1.0);
        }
    }
}

impl Trajectories {
    /// Run `program`: counts, the average of each observable, and, with `average_density`, the
    /// average density matrix.
    ///
    /// Errors if `shots` is zero, the program has more than 64 classical bits, more qubits than a
    /// state may (or, with `average_density`, than a density matrix may), or an observable involves
    /// a qubit it does not have.
    pub fn run(
        &self,
        program: &Program,
        observables: &[PauliProduct],
        average_density: bool,
    ) -> Result<TrajectoryRun, Error> {
        if self.shots == 0 {
            return Err(Error::NoShots);
        }
        if program.num_bits > MAX_OUTCOME_BITS {
            return Err(Error::TooManyBits {
                requested: program.num_bits,
                limit: MAX_OUTCOME_BITS,
            });
        }
        check_observables(observables, program.num_qubits)?;
        State::new(program.num_qubits)?;
        let empty_density = || -> Result<Option<Density>, Error> {
            Ok(if average_density {
                Some(Density::zero(program.num_qubits)?)
            } else {
                None
            })
        };
        empty_density()?;

        let tasks = self.shots.div_ceil(TRAJECTORIES_PER_TASK);
        let per_task: Vec<Result<Totals, Error>> = (0..tasks)
            .into_par_iter()
            .map(|task| {
                let mut totals = Totals::new(observables.len(), empty_density()?);
                let first = task * TRAJECTORIES_PER_TASK;
                for i in first..(first + TRAJECTORIES_PER_TASK).min(self.shots) {
                    let (outcome, state) = self.one_run(program, i as u64)?;
                    *totals.counts.entry(outcome).or_insert(0) += 1;
                    for (o, observable) in observables.iter().enumerate() {
                        let x = state.expectation(observable);
                        totals.sums[o] += x;
                        totals.squares[o] += x * x;
                    }
                    if let Some(d) = &mut totals.density {
                        d.add_state(&state, 1.0);
                    }
                }
                Ok(totals)
            })
            .collect();
        let mut all = Totals::new(observables.len(), empty_density()?);
        for totals in per_task {
            all.absorb(totals?);
        }

        let n = self.shots as f64;
        let expectations = all
            .sums
            .iter()
            .zip(&all.squares)
            .map(|(&s, &q)| {
                let value = s / n;
                // The sample variance Σ(x − x̄)²/(N − 1) = (Σx² − x̄·Σx)/(N − 1), and the standard
                // error of the mean is √(variance/N).
                let standard_error = if self.shots < 2 {
                    f64::NAN
                } else {
                    (((q - value * s) / (n - 1.0)).max(0.0) / n).sqrt()
                };
                Estimate {
                    value,
                    standard_error,
                }
            })
            .collect();
        let density = match all.density {
            Some(sum) => {
                let mut average = Density::zero(program.num_qubits)?;
                average.add(&sum, 1.0 / n);
                Some(average)
            }
            None => None,
        };
        Ok(TrajectoryRun {
            counts: all.counts,
            expectations,
            density,
        })
    }

    /// Run `index`: its recorded outcome and its final state.
    fn one_run(&self, program: &Program, index: u64) -> Result<(u64, State), Error> {
        let mut rng = ChaCha8Rng::seed_from_u64(self.seed);
        rng.set_stream(index);
        let mut state = State::new(program.num_qubits)?;
        let mut outcome = 0u64;
        for op in &program.ops {
            // A conditioned op reads the bits this run has recorded so far, readout errors
            // included: what the controller would have received.
            let (conditions, op) = op.split_conditions();
            if !conditions.iter().all(|c| c.holds(outcome)) {
                continue;
            }
            match op {
                Op::Gate { matrix, qubits } => state.apply(matrix, qubits),
                Op::Noise { channel, qubits } => match channel.form() {
                    Form::Mixture {
                        weights,
                        unitaries,
                        identity,
                    } => {
                        let k = choose(weights, rng.gen::<f64>());
                        if !identity[k] {
                            state.apply(&unitaries[k], qubits);
                        }
                    }
                    Form::Kraus(operators) => {
                        state.apply_one_of(operators, qubits, rng.gen::<f64>());
                    }
                },
                Op::Measure { qubit, bit } => {
                    let truth = state.measure(*qubit, rng.gen::<f64>());
                    let u = rng.gen::<f64>();
                    let recorded = program.readout[*qubit].map_or(truth, |r| r.record(truth, u));
                    let mask = 1u64 << bit;
                    outcome = if recorded {
                        outcome | mask
                    } else {
                        outcome & !mask
                    };
                }
                Op::Reset { qubit } => state.reset(*qubit, rng.gen::<f64>()),
                Op::When { .. } => unreachable!("`split_conditions` takes off every condition"),
            }
        }
        Ok((outcome, state))
    }
}

/// The first index whose running total of `weights` exceeds `u`; the last index if rounding leaves
/// the total a hair under `u`.
fn choose(weights: &[f64], u: f64) -> usize {
    let mut total = 0.0;
    for (k, &w) in weights.iter().enumerate() {
        total += w;
        if u < total {
            return k;
        }
    }
    weights.len() - 1
}

impl Engine for Trajectories {
    fn outcomes(&self, program: &Program) -> Result<Outcomes, Error> {
        let n = self.shots as f64;
        Ok(Outcomes {
            num_bits: program.num_bits,
            probabilities: self
                .run(program, &[], false)?
                .counts
                .into_iter()
                .map(|(k, c)| (k, c as f64 / n))
                .collect(),
            shots: Some(self.shots),
        })
    }

    fn expectations(
        &self,
        program: &Program,
        observables: &[PauliProduct],
    ) -> Result<Vec<Estimate>, Error> {
        Ok(self.run(program, observables, false)?.expectations)
    }
}

#[cfg(test)]
#[path = "../../tst/engine/trajectories_tests.rs"]
mod tests;
