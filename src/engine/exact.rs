//! The exact engine: the density matrix, one per record of the classical bits.
//!
//! Every channel is applied in full, so nothing here is sampled and the results carry no
//! statistical error. That makes this engine the reference the trajectory engine is tested
//! against.
//!
//! # Histories
//!
//! The state is kept as a set of **histories**, one per record of the classical bits: an
//! unnormalised density matrix `ρ_r` for each record `r` that can occur, whose trace is the
//! probability of having recorded `r` so far, and whose normalised form `ρ_r / Tr ρ_r` is the state
//! given that record. Before any measurement there is one history, the record of all zeros. Gates,
//! noise and resets act on every history alike. At the end, each history's trace is the
//! probability of its record, and the final state is the sum of the histories: the state averaged
//! over every outcome.
//!
//! # A measurement, readout error included
//!
//! Measuring qubit `q` into bit `b` splits each history by the Born rule: the part where `q` is
//! truly `t` is `Π_t ρ Π_t`, with `Π_t` the projector onto `q = t`, and its trace is that outcome's
//! probability. The readout then records `t` correctly or flips it, with a probability that
//! depends only on `t` (`crate::noise::readout`): `P(read 1 | 0) = f₀`, `P(read 0 | 1) = f₁`.
//! The two steps are independent given `t`, so the part of the history that **records** `v` is the
//! sum over the true values of "was `t`, then read as `v`":
//!
//! ```text
//! ρ_(read 0) = (1 − f₀)·Π₀ρΠ₀ + f₁·Π₁ρΠ₁
//! ρ_(read 1) = f₀·Π₀ρΠ₀ + (1 − f₁)·Π₁ρΠ₁
//! ```
//!
//! Each trace is the probability of that recorded value, and the two add up to `Tr ρ`, because
//! each true value's two readings add up to one. The history moves to the record with bit `b` set
//! to `v`.
//!
//! The records are the values the classical controller received, not the true outcomes, because
//! that is what a conditioned instruction reads ([`crate::circuit::Condition`]): a controller acts
//! on what it measured, errors and all.
//!
//! Two histories whose records come to agree (a later measurement overwrote the bit that told them
//! apart) are merged by adding their matrices: nothing later can tell them apart either. Histories
//! below `NEGLIGIBLE_PROBABILITY` are dropped.
//!
//! # Conditioned operations
//!
//! An [`Op::When`] acts only on the histories whose record satisfies its condition, and leaves the
//! others as they are. That is exact, because each history is the state given its record, and the
//! record is exactly what the controller decides on.

use std::collections::BTreeMap;

use crate::engine::backend::{check_observables, Engine, Estimate, Outcomes};
use crate::engine::constants::{MAX_EXACT_BITS, MAX_EXACT_ENTRIES, NEGLIGIBLE_PROBABILITY};
use crate::engine::density::Density;
use crate::error::Error;
use crate::linalg::PauliProduct;
use crate::noise::{Op, Program, ReadoutError};

/// The exact density-matrix engine. See the module documentation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Exact;

/// Everything an exact run gives.
#[derive(Clone, Debug, PartialEq)]
pub struct ExactRun {
    /// The distribution of the recorded classical bits, readout errors included.
    pub outcomes: Outcomes,
    /// The final state, averaged over every measurement outcome.
    pub state: Density,
}

impl Exact {
    /// Run `program`. Errors if it has more qubits than a density matrix may, more classical bits
    /// than `MAX_EXACT_BITS`, or measurements creating more histories than `MAX_EXACT_ENTRIES`
    /// allows.
    pub fn run(&self, program: &Program) -> Result<ExactRun, Error> {
        if program.num_bits > MAX_EXACT_BITS {
            return Err(Error::TooManyBits {
                requested: program.num_bits,
                limit: MAX_EXACT_BITS,
            });
        }
        let start = Density::new(program.num_qubits)?;
        let max_histories = (MAX_EXACT_ENTRIES >> (2 * program.num_qubits)).max(1);
        let mut histories: BTreeMap<u64, Density> = BTreeMap::from([(0, start)]);

        for op in &program.ops {
            let (conditions, action) = op.split_conditions();
            let holds = |record: u64| conditions.iter().all(|c| c.holds(record));
            match action {
                Op::Gate { matrix, qubits } => histories
                    .iter_mut()
                    .filter(|(&record, _)| holds(record))
                    .for_each(|(_, rho)| rho.sandwich(matrix, qubits)),
                Op::Noise { channel, qubits } => histories
                    .iter_mut()
                    .filter(|(&record, _)| holds(record))
                    .for_each(|(_, rho)| rho.apply_channel(channel, qubits)),
                Op::Reset { qubit } => histories
                    .iter_mut()
                    .filter(|(&record, _)| holds(record))
                    .for_each(|(_, rho)| rho.reset(*qubit)),
                Op::Measure { qubit, bit } => {
                    let readout = program.readout[*qubit].unwrap_or(ReadoutError::perfect());
                    // P(record `read` | true value `truth`).
                    let p_read = |read: bool, truth: bool| {
                        let flip = readout.flip(truth);
                        if read == truth {
                            1.0 - flip
                        } else {
                            flip
                        }
                    };
                    let mask = 1u64 << bit;
                    let mut split: BTreeMap<u64, Density> = BTreeMap::new();
                    for (record, rho) in histories {
                        if !holds(record) {
                            merge(&mut split, record, rho);
                            continue;
                        }
                        let mut truly_0 = rho.clone();
                        truly_0.keep_outcome(*qubit, false);
                        let mut truly_1 = rho;
                        truly_1.keep_outcome(*qubit, true);
                        for read in [false, true] {
                            let mut part = Density::zero(program.num_qubits)?;
                            for (truth, part_truly) in [(false, &truly_0), (true, &truly_1)] {
                                let weight = p_read(read, truth);
                                if weight > 0.0 {
                                    part.add(part_truly, weight);
                                }
                            }
                            if part.trace() < NEGLIGIBLE_PROBABILITY {
                                continue;
                            }
                            let key = if read { record | mask } else { record & !mask };
                            merge(&mut split, key, part);
                        }
                    }
                    if split.len() > max_histories {
                        return Err(Error::TooManyHistories(max_histories));
                    }
                    histories = split;
                }
                Op::When { .. } => unreachable!("`split_conditions` takes off every condition"),
            }
        }

        let mut state = Density::zero(program.num_qubits)?;
        let mut probabilities = BTreeMap::new();
        for (&record, rho) in &histories {
            probabilities.insert(record, rho.trace());
            state.add(rho, 1.0);
        }
        Ok(ExactRun {
            outcomes: Outcomes {
                num_bits: program.num_bits,
                probabilities,
                shots: None,
            },
            state,
        })
    }
}

/// Add `rho` to the history of `record`, or start that history with it.
fn merge(histories: &mut BTreeMap<u64, Density>, record: u64, rho: Density) {
    match histories.get_mut(&record) {
        Some(same_record) => same_record.add(&rho, 1.0),
        None => {
            histories.insert(record, rho);
        }
    }
}

impl Engine for Exact {
    fn outcomes(&self, program: &Program) -> Result<Outcomes, Error> {
        Ok(self.run(program)?.outcomes)
    }

    fn expectations(
        &self,
        program: &Program,
        observables: &[PauliProduct],
    ) -> Result<Vec<Estimate>, Error> {
        check_observables(observables, program.num_qubits)?;
        let state = self.run(program)?.state;
        Ok(observables
            .iter()
            .map(|o| Estimate {
                value: state.expectation(o),
                standard_error: 0.0,
            })
            .collect())
    }
}

#[cfg(test)]
#[path = "../../tst/engine/exact_tests.rs"]
mod tests;
