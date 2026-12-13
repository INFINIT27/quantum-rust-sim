//! An experiment that takes every engine to its limits: how a GHZ state's coherence dies as it
//! grows.
//!
//! ```text
//! qsim experiment ghz --sizes 2,4,8,12,16,20,24,27 --shots 200 --engines exact,trajectories,gpu
//! ```
//!
//! # The idea
//!
//! A GHZ state `(|00…0⟩ + |11…1⟩)/√2` is the most fragile entangled state there is: `n` qubits
//! either all 0 or all 1, in superposition. It is easy to make, with a Hadamard and a chain of
//! CNOTs, and its defining property, the coherence between its two halves, can be read off one
//! observable. Leaving it alone for a time `t` while each qubit dephases, it loses that coherence
//! `n` times as fast as one qubit does. The experiment checks that law at every size, from 2 qubits
//! to the largest each engine holds, and times each engine on the way. The law has a closed form,
//! so every size has an exact answer, and an engine that went wrong at scale would show it.
//!
//! # The prediction
//!
//! **The state.** `H` on qubit 0 gives `(|0⟩ + |1⟩)/√2 ⊗ |0…0⟩`; each `CNOT(q[i], q[i+1])` then
//! copies qubit `i` into qubit `i + 1`, so `|0…0⟩` stays and `|10…0⟩` becomes `|11…1⟩`. Its density
//! matrix has four entries, each `½`: `|0…0⟩⟨0…0|`, `|1…1⟩⟨1…1|`, and the two **coherences**
//! `|0…0⟩⟨1…1|` and `|1…1⟩⟨0…0|`. Write `c` for the first coherence; at the start `c = ½`.
//!
//! **What reads it.** `X⊗…⊗X` flips every qubit, so it swaps `|0…0⟩` and `|1…1⟩`, and
//! `⟨X⊗…⊗X⟩ = Tr(ρ·X⊗…⊗X) = ⟨1…1|ρ|0…0⟩ + ⟨0…0|ρ|1…1⟩ = 2·Re c`. It is 1 for the fresh state and
//! 0 for the half-and-half mixture of `|0…0⟩` and `|1…1⟩` that dephasing leaves behind, which has
//! the same populations and no coherence.
//!
//! **Dephasing.** With `T1` infinite, each qubit's relaxation over `t` leaves its populations alone
//! and multiplies its own coherence `|0⟩⟨1|` by `e^(−t/T2)` (`quantum_sim::noise::relaxation`). Its
//! operators are diagonal, `Kₖ = diag(xₖ, yₖ)` with `Σ xₖ·yₖ* = e^(−t/T2)`, and act on one qubit
//! each. On `|0…0⟩⟨1…1|`, qubit `k`'s factor is `|0⟩⟨1|`, which becomes `Σ xₖ·yₖ*·|0⟩⟨1|`, the same
//! entry times `e^(−t/T2)`; the other qubits' factors are untouched. All `n` qubits dephase, so
//! the entry is multiplied `n` times:
//!
//! ```text
//! ⟨X⊗…⊗X⟩(t) = e^(−n·t/T2)
//! ```
//!
//! **Why `n` times.** Each qubit's dephasing is a random phase `φₖ` between its `|0⟩` and `|1⟩`.
//! The two halves of the GHZ state differ in every qubit, so they pick up the sum `φ₁ + … + φₙ`.
//! Independent phases add their variances, so the phase between the halves spreads `n` times as
//! fast. That is why large entangled states are hard to keep: their coherence is one number that
//! every qubit's noise reaches.
//!
//! **What coupling does not do.** The always-on coupling `(ħζ/4)·Z⊗Z` of linked neighbours gives
//! a phase `e^(−iζt/4)` to a state where the two agree and `e^(iζt/4)` where they differ. In
//! `|0…0⟩` and in `|1…1⟩` every pair agrees, so both halves get the same phase, and their relative
//! phase, the coherence, is untouched: a GHZ state is blind to `ZZ` coupling
//! (`a_ghz_state_is_blind_to_zz_coupling`).
//!
//! # Why it pushes the engines
//!
//! Every size is one Hadamard, `n − 1` CNOTs, `n` dephasing steps and one expectation, so the work
//! is set by the size of the state each step passes over:
//!
//! - the exact engine holds the density matrix, `4ⁿ` entries of 16 bytes: 256 MiB at 12 qubits,
//!   its limit;
//! - the CPU trajectory engine holds a state vector, `2ⁿ` amplitudes of 16 bytes: 16 GiB at 30
//!   qubits, its limit;
//! - the GPU engine holds `2ⁿ` amplitudes of 8 bytes, in one buffer the card must bind: 1 GiB at
//!   27 qubits on an RTX 4070 SUPER.
//!
//! Each added qubit doubles a trajectory's memory and its time, so the times printed should
//! double from row to row once the state is too large for the caches.
//!
//! Every size's program and device are written as text and go through the language and the
//! device-file reader, so the whole path from text to engine is exercised at every size.

use std::time::{Duration, Instant};

use quantum_gpu::GpuTrajectories;
use quantum_sim::engine::constants::{MAX_DENSITY_QUBITS, MAX_STATE_QUBITS};
use quantum_sim::lang::{compile, read_device};
use quantum_sim::{
    Engine, Estimate, Exact, NoiseModel, Pauli, PauliProduct, Program, Trajectories,
};

use crate::constants::{GHZ_T2_S, GHZ_WAIT_S};
use crate::options::EngineChoice;

/// An experiment, as the command line asked for it.
#[derive(Clone, Debug, PartialEq)]
pub struct ExperimentOptions {
    /// The GHZ sizes, in qubits.
    pub sizes: Vec<usize>,
    /// Shots per size, for the trajectory engines.
    pub shots: usize,
    /// The seed, for the trajectory engines.
    pub seed: u64,
    /// The engines to run, in the order of their columns.
    pub engines: Vec<EngineChoice>,
}

/// The program: a GHZ state of `n` qubits, then every qubit waits `wait_s` seconds.
pub fn ghz_program(n: usize, wait_s: f64) -> String {
    format!(
        "# A GHZ state of {n} qubits, left to dephase.\n\
         qubit q[{n}]\n\
         q[0].h\n\
         for i in 0..{last} {{ q[i].cnot(q[i + 1]) }}\n\
         q.wait({wait_s:e}s)\n",
        last = n.saturating_sub(1)
    )
}

/// The device: `n` qubits in a line, each with dephasing time `t2_s` and no energy relaxation,
/// ideal instant gates, and neighbours coupled at `zz_hz`.
pub fn ghz_device(n: usize, t2_s: f64, zz_hz: f64) -> String {
    let mut text = format!(
        "# {n} qubits in a line that only dephase.\n\
         qubit 0..{n} {{ t2 {t2_s:e}s }}\n\
         gate h, cnot {{}}\n"
    );
    for i in 1..n {
        text += &format!("link {}, {i} {{ zz {zz_hz:e}Hz }}\n", i - 1);
    }
    text
}

/// The prediction derived above: `⟨X⊗…⊗X⟩ = e^(−n·t/T2)`.
pub fn ghz_coherence(n: usize, wait_s: f64, t2_s: f64) -> f64 {
    (-(n as f64) * wait_s / t2_s).exp()
}

/// The experiment's program for `n` qubits, compiled through the language and a device file.
pub fn ghz_run(n: usize, wait_s: f64, t2_s: f64, zz_hz: f64) -> Result<Program, String> {
    let compiled = compile(&ghz_program(n, wait_s)).map_err(|e| format!("the program: {e}"))?;
    let device =
        read_device(&ghz_device(n, t2_s, zz_hz)).map_err(|e| format!("the device: {e}"))?;
    NoiseModel::for_device(device)
        .and_then(|model| model.compile(&compiled.circuit))
        .map_err(|e| e.to_string())
}

/// `X` on each of `n` qubits.
pub fn x_on_every_qubit(n: usize) -> PauliProduct {
    let factors: Vec<(usize, Pauli)> = (0..n).map(|q| (q, Pauli::X)).collect();
    PauliProduct::new(&factors).expect("each qubit once, below 64")
}

/// Run the GHZ experiment and pass each line of the table to `emit` as soon as it is ready, so a
/// long sweep shows its progress.
pub fn run_ghz(options: &ExperimentOptions, emit: &mut dyn FnMut(&str)) -> Result<(), String> {
    if let Some(&n) = options.sizes.iter().find(|&&n| n == 0) {
        return Err(format!("a GHZ state needs at least one qubit, not {n}"));
    }
    let gpu = if options.engines.contains(&EngineChoice::Gpu) {
        match GpuTrajectories::new(options.shots, options.seed) {
            Ok(engine) => Some(engine),
            Err(e) => {
                emit(&format!(
                    "gpu: not available ({e}); its column is left out\n"
                ));
                None
            }
        }
    } else {
        None
    };
    let engines: Vec<EngineChoice> = options
        .engines
        .iter()
        .copied()
        .filter(|&e| e != EngineChoice::Gpu || gpu.is_some())
        .collect();

    emit(&format!(
        "GHZ coherence after {} of dephasing, T2 = {} on every qubit, T1 infinite\n\
         prediction ⟨X⊗…⊗X⟩ = e^(−n·t/T2); trajectories: {} shots, seed {}\n",
        seconds(GHZ_WAIT_S),
        seconds(GHZ_T2_S),
        options.shots,
        options.seed
    ));
    if let Some(engine) = &gpu {
        emit(&format!(
            "gpu: {} (up to {} qubits)\n",
            engine.gpu().name(),
            engine.gpu().max_qubits()
        ));
    }
    let mut header = format!("\n{:>6}  {:>10}  {:>9}", "qubits", "state", "predicted");
    for engine in &engines {
        header += &format!("  {:<36}", format!("{} (z, time per run)", engine.name()));
    }
    emit(&format!("{}\n", header.trim_end()));

    for &n in &options.sizes {
        let program = ghz_run(n, GHZ_WAIT_S, GHZ_T2_S, 0.0)?;
        let observable = [x_on_every_qubit(n)];
        let truth = ghz_coherence(n, GHZ_WAIT_S, GHZ_T2_S);
        let mut row = format!("{n:>6}  {:>10}  {truth:>9.4}", bytes(16u128 << n.min(120)));
        for &engine in &engines {
            let text = match engine {
                EngineChoice::Exact if n > MAX_DENSITY_QUBITS => {
                    format!("over {MAX_DENSITY_QUBITS} qubits")
                }
                EngineChoice::Exact => {
                    let start = Instant::now();
                    let estimate = Exact
                        .expectations(&program, &observable)
                        .map_err(|e| e.to_string())?[0];
                    cell(estimate, truth, start.elapsed(), 1)
                }
                EngineChoice::Trajectories if n > MAX_STATE_QUBITS => {
                    format!("over {MAX_STATE_QUBITS} qubits")
                }
                EngineChoice::Trajectories => {
                    let start = Instant::now();
                    let run = Trajectories {
                        shots: options.shots,
                        seed: options.seed,
                    }
                    .run(&program, &observable, false)
                    .map_err(|e| e.to_string())?;
                    cell(run.expectations[0], truth, start.elapsed(), options.shots)
                }
                EngineChoice::Gpu => {
                    let engine = gpu
                        .as_ref()
                        .expect("the gpu column is kept only with a GPU");
                    let limit = engine.gpu().max_qubits();
                    if n > limit {
                        format!("over {limit} qubits")
                    } else {
                        let start = Instant::now();
                        let run = engine
                            .run(&program, &observable)
                            .map_err(|e| e.to_string())?;
                        cell(run.expectations[0], truth, start.elapsed(), options.shots)
                    }
                }
            };
            row += &format!("  {text:<36}");
        }
        emit(&format!("{}\n", row.trim_end()));
    }
    emit(
        "\nstate: the CPU engine's state vector, 2ⁿ amplitudes of 16 bytes.\n\
         z: (estimate − prediction)/standard error; a correct engine stays within ±5.\n",
    );
    Ok(())
}

/// One engine's result: its estimate, how far it is from the prediction in standard errors (none
/// for the exact engine, whose answer is exact), and the time per run.
fn cell(estimate: Estimate, truth: f64, elapsed: Duration, runs: usize) -> String {
    let per_run = seconds(elapsed.as_secs_f64() / runs as f64);
    if estimate.standard_error > 0.0 {
        let z = (estimate.value - truth) / estimate.standard_error;
        format!(
            "{:.4} ± {:.4} ({z:+.1})  {per_run}",
            estimate.value, estimate.standard_error
        )
    } else {
        format!("{:.4}  {per_run}", estimate.value)
    }
}

/// A time in seconds, written with the unit that keeps it between 1 and 1000.
fn seconds(s: f64) -> String {
    if s >= 1.0 {
        format!("{s:.2} s")
    } else if s >= 1e-3 {
        format!("{:.1} ms", s * 1e3)
    } else {
        format!("{:.1} µs", s * 1e6)
    }
}

/// A size in bytes, in binary units.
fn bytes(b: u128) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"]; // ALGORITHM CONSTANT: binary prefixes
    let mut value = b as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.0} {}", UNITS[unit])
}

#[cfg(test)]
#[path = "../tst/experiment_tests.rs"]
mod tests;
