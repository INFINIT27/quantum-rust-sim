//! The trajectory engine with its state on the GPU.
//!
//! The same algorithm as the library's [`quantum_sim::Trajectories`], whose documentation derives
//! why it works: each run is one shot, every channel picks one of its operators at random with
//! probability `‖Kₖψ‖²`, every measurement collapses the state by the Born rule, and the average
//! over runs is the density matrix. Only where the amplitudes live changes: on the GPU, so each
//! pass over a large state runs on thousands of threads ([`crate::kernels`]).
//!
//! # The same draws as the CPU engine
//!
//! Run `i` draws from ChaCha8 seeded with the run's seed, on stream `i`, and takes its draws in the
//! same order as the CPU engine: one per noise step, two per measurement (the outcome, then the
//! readout error), one per reset. So both engines make the same choices from the same seed,
//! except where a probability sits so close to a draw that `f32` rounding tips it the other way.
//! Runs go one after another, each using the whole GPU, and their results are added in order: the
//! same seed gives the same result every time.
//!
//! # Choices made on the GPU
//!
//! The draws are made here, on the CPU, in that order; the choices they steer are made on the GPU
//! from the sums they need, by the rules below (`crate::kernels`, "Waiting only where the CPU must
//! know"). The record of classical bits stays on the GPU too, and is read only before an
//! instruction with a condition, which must know it, and at the end of each run, for its outcome.
//!
//! # Renormalising as it goes
//!
//! The CPU engine keeps the state at norm one and reads probabilities straight off it. In `f32`
//! the norm drifts by rounding, so here every probability is read relative to the norm measured in
//! the same sum: a measurement's `P(1) = σ₁₁/(σ₀₀ + σ₁₁)`, a channel's `pₖ = Tr(Kₖ†Kₖσ)/Tr σ`.
//! The chosen operator is then divided by `√Tr(Kₖ†Kₖσ)`, the length of `Kₖψ` itself, so the state
//! comes out with norm one whatever its norm going in. In exact arithmetic these are the CPU
//! engine's formulas, since `Tr σ = ⟨ψ|ψ⟩ = 1`.

use std::collections::BTreeMap;

use quantum_sim::engine::{Engine, Estimate, Outcomes};
use quantum_sim::noise::{Form, Op, Program};
use quantum_sim::{Error, Matrix, PauliProduct};
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

use crate::kernels::{Gpu, GpuError, GpuState};

/// The most classical bits an outcome may have: outcomes are `u64`s. Not tunable.
const MAX_OUTCOME_BITS: usize = u64::BITS as usize; // ALGORITHM CONSTANT: width of u64

/// The trajectory engine on the GPU: `shots` runs, all derived from `seed`.
pub struct GpuTrajectories {
    gpu: Gpu,
    /// How many runs (shots).
    pub shots: usize,
    /// The seed every run's random stream comes from.
    pub seed: u64,
    /// The qubits of one chunk of the state, or `None` for as few chunks as the GPU allows
    /// (`crate::kernels`). Smaller chunks give the same physics, cut over more buffers: for tests
    /// that compare the two.
    pub chunk_qubits: Option<usize>,
}

/// What a GPU run gives.
#[derive(Clone, Debug, PartialEq)]
pub struct GpuRun {
    /// How many shots recorded each outcome.
    pub counts: BTreeMap<u64, usize>,
    /// Each observable's average over the runs' final states.
    pub expectations: Vec<Estimate>,
}

impl GpuTrajectories {
    /// The engine on this machine's most capable GPU. Errors if there is none.
    pub fn new(shots: usize, seed: u64) -> Result<GpuTrajectories, GpuError> {
        Ok(GpuTrajectories {
            gpu: Gpu::new()?,
            shots,
            seed,
            chunk_qubits: None,
        })
    }

    /// The GPU in use.
    pub fn gpu(&self) -> &Gpu {
        &self.gpu
    }

    /// Run `program`: the counts, and the average of each observable with its standard error.
    ///
    /// Errors if `shots` is zero, the program has more than 64 classical bits or more qubits than
    /// the GPU can hold ([`Gpu::max_qubits`]), or an observable involves a qubit it does not have.
    pub fn run(&self, program: &Program, observables: &[PauliProduct]) -> Result<GpuRun, Error> {
        if self.shots == 0 {
            return Err(Error::NoShots);
        }
        if program.num_bits > MAX_OUTCOME_BITS {
            return Err(Error::TooManyBits {
                requested: program.num_bits,
                limit: MAX_OUTCOME_BITS,
            });
        }
        for o in observables {
            if let Some(q) = o.highest_qubit().filter(|&q| q >= program.num_qubits) {
                return Err(Error::QubitOutOfRange {
                    qubit: q,
                    num_qubits: program.num_qubits,
                });
            }
        }
        let n = program.num_qubits;
        let state = match self.chunk_qubits {
            Some(l) => self
                .gpu
                .state_in_chunks(n, l.min(n).min(self.gpu.max_chunk_qubits()))?,
            None => self.gpu.state(n)?,
        };
        // Every state-dependent noise step's operators, once for the whole run, and where each
        // op's are.
        let mut channels: Vec<&[Matrix]> = Vec::new();
        let mut at = Vec::with_capacity(program.ops.len());
        for op in &program.ops {
            let (_, op) = op.split_conditions();
            at.push(match op {
                Op::Noise { channel, .. } => match channel.form() {
                    Form::Kraus(operators) => {
                        channels.push(operators);
                        Some(channels.len() - 1)
                    }
                    Form::Mixture { .. } => None,
                },
                _ => None,
            });
        }
        let firsts = state.load_operators(&channels);
        let operators: Vec<Option<(usize, usize)>> =
            at.iter().map(|c| c.map(|c| firsts[c])).collect();
        let mut counts = BTreeMap::new();
        let mut sums = vec![0.0; observables.len()];
        let mut squares = vec![0.0; observables.len()];
        for i in 0..self.shots {
            if i > 0 {
                state.set_to_zero();
            }
            let outcome = self.one_run(program, &state, &operators, i as u64);
            *counts.entry(outcome).or_insert(0) += 1;
            for (o, observable) in observables.iter().enumerate() {
                let x = state.expectation(observable);
                sums[o] += x;
                squares[o] += x * x;
            }
        }
        let n = self.shots as f64;
        let expectations = sums
            .iter()
            .zip(&squares)
            .map(|(&s, &q)| {
                let value = s / n;
                // The sample variance (Σx² − x̄·Σx)/(N − 1), and the standard error √(variance/N),
                // as in the CPU engine.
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
        Ok(GpuRun {
            counts,
            expectations,
        })
    }

    /// Run `index` on `state`, which starts at `|0…0⟩`: its recorded outcome. `operators` says
    /// where each state-dependent noise step's operators are on the GPU.
    fn one_run(
        &self,
        program: &Program,
        state: &GpuState,
        operators: &[Option<(usize, usize)>],
        index: u64,
    ) -> u64 {
        let mut rng = ChaCha8Rng::seed_from_u64(self.seed);
        rng.set_stream(index);
        // The record as last read from the GPU, while no measurement has changed it since.
        let mut known = Some(0u64);
        for (op, at) in program.ops.iter().zip(operators) {
            let (conditions, op) = op.split_conditions();
            if !conditions.is_empty() {
                let record = *known.get_or_insert_with(|| state.record());
                if !conditions.iter().all(|c| c.holds(record)) {
                    continue;
                }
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
                    Form::Kraus(_) => {
                        let at = at.expect("every Kraus channel's operators are loaded");
                        state.apply_one_of(at, qubits, rng.gen::<f64>());
                    }
                },
                Op::Measure { qubit, bit } => {
                    let draws = [rng.gen::<f64>(), rng.gen::<f64>()];
                    state.measure(*qubit, *bit, draws, program.readout[*qubit]);
                    known = None;
                }
                Op::Reset { qubit } => state.reset(*qubit, rng.gen::<f64>()),
                Op::When { .. } => unreachable!("`split_conditions` takes off every condition"),
            }
        }
        known.unwrap_or_else(|| state.record())
    }
}

/// The first index whose running total of `weights` exceeds `u`; the last if rounding leaves the
/// total a hair under `u`. As the CPU engine.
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

impl Engine for GpuTrajectories {
    fn outcomes(&self, program: &Program) -> Result<Outcomes, Error> {
        let n = self.shots as f64;
        Ok(Outcomes {
            num_bits: program.num_bits,
            probabilities: self
                .run(program, &[])?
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
        Ok(self.run(program, observables)?.expectations)
    }
}

#[cfg(test)]
#[path = "../tst/engine_tests.rs"]
mod tests;
