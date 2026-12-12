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
use quantum_sim::{Complex, Error, Matrix, Pauli, PauliProduct};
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
        let state = self.gpu.state(program.num_qubits)?;
        let mut counts = BTreeMap::new();
        let mut sums = vec![0.0; observables.len()];
        let mut squares = vec![0.0; observables.len()];
        for i in 0..self.shots {
            if i > 0 {
                state.set_to_zero();
            }
            let outcome = self.one_run(program, &state, i as u64);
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

    /// Run `index` on `state`, which starts at `|0…0⟩`: its recorded outcome.
    fn one_run(&self, program: &Program, state: &GpuState, index: u64) -> u64 {
        let mut rng = ChaCha8Rng::seed_from_u64(self.seed);
        rng.set_stream(index);
        let mut outcome = 0u64;
        for op in &program.ops {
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
                        apply_one_of(state, operators, qubits, rng.gen::<f64>());
                    }
                },
                Op::Measure { qubit, bit } => {
                    let truth = measure(state, *qubit, rng.gen::<f64>());
                    let u = rng.gen::<f64>();
                    let recorded = program.readout[*qubit].map_or(truth, |r| r.record(truth, u));
                    let mask = 1u64 << bit;
                    outcome = if recorded {
                        outcome | mask
                    } else {
                        outcome & !mask
                    };
                }
                Op::Reset { qubit } => {
                    if measure(state, *qubit, rng.gen::<f64>()) {
                        state.apply(&Pauli::X.matrix(), &[*qubit]);
                    }
                }
                Op::When { .. } => unreachable!("`split_conditions` takes off every condition"),
            }
        }
        outcome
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

/// Measure `qubit` given a uniform draw `u`, collapsing the state to norm one. See the module
/// documentation: `P(1) = σ₁₁/(σ₀₀ + σ₁₁)`, then the kept half is divided by `√σ_outcome`.
fn measure(state: &GpuState, qubit: usize, u: f64) -> bool {
    let sigma = state.local_state(&[qubit]);
    let (p0, p1) = (sigma.at(0, 0).re, sigma.at(1, 1).re);
    let outcome = u < p1 / (p0 + p1);
    let s = Complex::new(1.0 / (if outcome { p1 } else { p0 }).sqrt(), 0.0);
    let zero = Complex::new(0.0, 0.0);
    let keep = if outcome { [zero, s] } else { [s, zero] };
    state.apply(&Matrix::diagonal(&keep), &[qubit]);
    outcome
}

/// Apply one of a channel's operators, chosen with probability `Tr(Kₖ†Kₖσ)/Tr σ`, then
/// renormalise: the module documentation. As the CPU engine's `State::apply_one_of`.
fn apply_one_of(state: &GpuState, operators: &[Matrix], qubits: &[usize], u: f64) {
    let sigma = state.local_state(qubits);
    let norm = sigma.trace().re;
    let weight = |k: &Matrix| trace_of_product(&(&k.adjoint() * k), &sigma);
    let mut total = 0.0;
    let mut choice = None;
    let mut last_possible = 0;
    for (index, k) in operators.iter().enumerate() {
        let w = weight(k);
        if w > 0.0 {
            last_possible = index;
        }
        total += w;
        if choice.is_none() && u * norm < total {
            choice = Some((index, w));
        }
    }
    let (index, w) = choice.unwrap_or_else(|| (last_possible, weight(&operators[last_possible])));
    let renormalised = operators[index].scaled(Complex::new(1.0 / w.sqrt(), 0.0));
    state.apply(&renormalised, qubits);
}

/// `Re Tr(A·B)` for two small matrices.
fn trace_of_product(a: &Matrix, b: &Matrix) -> f64 {
    let n = a.size();
    (0..n)
        .flat_map(|i| (0..n).map(move |j| (i, j)))
        .map(|(i, j)| a.at(i, j) * b.at(j, i))
        .sum::<Complex>()
        .re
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
