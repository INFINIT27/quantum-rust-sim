//! Running a program: compile it, build its device, run it on the engine asked for, and write
//! out what came of it.
//!
//! # What is printed
//!
//! The outcomes, the likeliest first, each as the program's bits in the order they were declared,
//! under a header naming them. Then each observable's expectation. From the exact engine every
//! number is exact. From `N` shots of a trajectory engine each comes with its standard error:
//!
//! - **An outcome's probability** is estimated by the fraction `p̂ = k/N` of shots that gave it.
//!   Each shot gives it or not, independently, with probability `p`, so `k` counts successes in
//!   `N` trials: its variance is `N·p(1 − p)`, and `p̂`'s is `p(1 − p)/N`. The standard error
//!   printed is `√(p̂(1 − p̂)/N)`, with `p̂` in place of the unknown `p`.
//! - **An expectation** is the average of the shots' own values, with the engine's standard
//!   error: their spread over `√N` ([`quantum_sim::Estimate`]).
//!
//! A true value lies within two standard errors of the estimate about 95% of the time, and within
//! five nearly always; the printed `±` is one.
//!
//! # Observables
//!
//! `--expect` takes a product of Paulis on the program's qubits, by name: `Z(a)`,
//! `X(q[0])*X(q[1])`. Its expectation `⟨P⟩ = Tr(ρP)` is between −1 and 1; `⟨Z(a)⟩` is
//! `P(a = 0) − P(a = 1)`.
//!
//! # Fitting to the device
//!
//! With `--transpile`, the program is first placed, routed and rewritten in the device's native
//! gates ([`quantum_sim::transpile`]), and the run prints what that cost: where each qubit was
//! placed and where it ended, the swaps added, and the gate counts and depth before and after.
//! Routing moves program qubits between physical ones, so an observable on a program qubit is
//! read on the physical qubit holding it at the end. It also prints the probability that a run
//! has no error at all, predicted from the device's numbers alone
//! ([`quantum_sim::noise::no_error_probability`]): set beside what the engine finds, it shows how
//! far a product of success rates gets.
//!
//! # Designing the chip
//!
//! With `--chip SHAPE`, there is no device file: a chip of that shape is designed for the program
//! ([`quantum_sim::chip`]), with a typical transmon's figures and the smallest layout that holds
//! the program's qubits. The run prints its plan first: each qubit's frequency, each coupler's
//! `ZZ` shift, the margin before the nearest collision, and the yield, the fraction of
//! `CHIP_YIELD_SAMPLES` chips made with every frequency off by a Gaussian of `CHIP_SCATTER_HZ`
//! that still have no collision. Then the program is fitted to the chip and run, as with
//! `--transpile`.
//!
//! # The circuit
//!
//! With `--circuit`, the circuit that runs is printed, one instruction a line in the order it
//! was built: after fitting, on the chip's qubits `Q0`, `Q1`, …; else on the program's own names.
//! Angles are in radians. A `sync` line is where the qubits it names wait for each other.

use std::collections::BTreeMap;

use quantum_gpu::GpuTrajectories;
use quantum_sim::chip::{design, fabrication_yield, typical_transmon, Design, Layout};
use quantum_sim::circuit::{Circuit, Condition, Gate, Instruction};
use quantum_sim::lang::{compile, read_device};
use quantum_sim::noise::no_error_probability;
use quantum_sim::transpile::{transpile, Counts, Transpiled};
use quantum_sim::{
    Device, Engine, Error, Estimate, Exact, NoiseModel, Outcomes, Pauli, PauliProduct, Program,
    Trajectories,
};

use crate::constants::{CHIP_SCATTER_HZ, CHIP_YIELD_SAMPLES};
use crate::options::{EngineChoice, Options};

/// The texts a run reads, each with the name it is reported under (its file name).
#[derive(Clone, Copy, Debug)]
pub struct Sources<'a> {
    /// The program's file name.
    pub program_name: &'a str,
    /// The program.
    pub program: &'a str,
    /// The device file's name and text; `None` for the ideal computation.
    pub device: Option<(&'a str, &'a str)>,
}

/// Run the program in `sources` as `options` say, and return what to print. An error is returned
/// as the message to print, with the file, line and column where the problem is.
pub fn run(sources: Sources, options: &Options) -> Result<String, String> {
    let compiled = compile(sources.program).map_err(|e| located(sources.program_name, e))?;
    // The device: a chip designed for the program, the device file, or none (ideal).
    let mut chip_report = String::new();
    let device: Option<(String, Device)> = match (options.chip, sources.device) {
        (Some(shape), _) => {
            let n = compiled.circuit.num_qubits();
            let made = typical_transmon()
                .and_then(|spec| {
                    let layout = Layout::for_qubits(shape, n)?;
                    let designed = design(layout, &spec)?;
                    let yields = fabrication_yield(
                        &designed.layout,
                        &spec,
                        &designed.plan.frequencies_hz,
                        CHIP_SCATTER_HZ,
                        CHIP_YIELD_SAMPLES,
                        options.seed,
                    )?;
                    Ok((designed, yields))
                })
                .map_err(|e| format!("designing a {} chip: {e}", shape.name()))?;
            let (designed, yields) = made;
            chip_report = plan_report(&designed, yields);
            let name = format!(
                "a {} chip of {} qubits, designed (typical transmon)",
                shape.name(),
                designed.layout.num_qubits()
            );
            Some((name, designed.device))
        }
        (None, None) => None,
        (None, Some((name, text))) => Some((
            name.to_string(),
            read_device(text).map_err(|e| located(name, e))?,
        )),
    };
    let fitted: Option<Transpiled> = match &device {
        Some((name, device)) if options.transpile => {
            Some(transpile(&compiled.circuit, device).map_err(|e| format!("{name}: {e}"))?)
        }
        _ => None,
    };
    let circuit = fitted
        .as_ref()
        .map_or(&compiled.circuit, |fit| &fit.circuit);
    let device_name = device
        .as_ref()
        .map_or("ideal (no noise)".to_string(), |(name, _)| name.clone());
    let program = match device {
        None => Program::ideal(circuit),
        Some((name, device)) => NoiseModel::for_device(device)
            .and_then(|model| model.compile(circuit))
            .map_err(|e| format!("{name}: {e}"))?,
    };
    // Where each program qubit is read at the end: itself, or where routing left it.
    let end: Vec<usize> = match &fitted {
        Some(fit) => fit.end.clone(),
        None => (0..compiled.qubit_names.len()).collect(),
    };
    let observables = options
        .expect
        .iter()
        .map(|text| observable(text, &compiled.qubit_names, &end))
        .collect::<Result<Vec<_>, String>>()?;

    let engine_error = |e: Error| match e {
        Error::TooManyQubits { requested, limit } if options.engine == EngineChoice::Exact => {
            format!(
                "the exact engine holds at most {limit} qubits, and this program has \
                 {requested}; try `--engine trajectories`"
            )
        }
        other => other.to_string(),
    };
    let (outcomes, expectations) = match options.engine {
        EngineChoice::Exact => (
            Exact.outcomes(&program).map_err(engine_error)?,
            Exact
                .expectations(&program, &observables)
                .map_err(engine_error)?,
        ),
        EngineChoice::Trajectories => {
            let engine = Trajectories {
                shots: options.shots,
                seed: options.seed,
            };
            let run = engine
                .run(&program, &observables, false)
                .map_err(engine_error)?;
            (sampled(&run.counts, program.num_bits), run.expectations)
        }
        EngineChoice::Gpu => {
            let engine = GpuTrajectories::new(options.shots, options.seed)
                .map_err(|e| format!("the GPU engine cannot start: {e}"))?;
            let run = engine.run(&program, &observables).map_err(engine_error)?;
            (sampled(&run.counts, program.num_bits), run.expectations)
        }
    };

    let mut out = String::new();
    out += &format!("program  {}\n", sources.program_name);
    out += &format!("device   {device_name}\n");
    out += &chip_report;
    out += &match options.engine {
        EngineChoice::Exact => "engine   exact\n".to_string(),
        engine => format!(
            "engine   {} ({} shots, seed {})\n",
            engine.name(),
            options.shots,
            options.seed
        ),
    };
    out += &format!(
        "size     {} qubits, {} bits, {} instructions\n",
        circuit.num_qubits(),
        compiled.bit_names.len(),
        circuit.instructions().len()
    );
    if let Some(fit) = &fitted {
        out += &fit_report(fit, &compiled.qubit_names);
        out += &format!(
            "predicted P(no error) = {:.4}, from the device's numbers\n",
            no_error_probability(&program)
        );
    }
    if options.circuit {
        let qubit_names: Vec<String> = match &fitted {
            Some(_) => (0..circuit.num_qubits()).map(|q| format!("Q{q}")).collect(),
            None => compiled.qubit_names.clone(),
        };
        out += &listing(circuit, &qubit_names, &compiled.bit_names);
    }
    out += &outcome_table(&outcomes, &compiled.bit_names, options.top);
    out += &expectation_table(&options.expect, &expectations, outcomes.shots.is_some());
    Ok(out)
}

/// An error at its place in a file: `file:line:column: message`.
fn located(file: &str, error: Error) -> String {
    match error {
        Error::Program {
            line,
            column,
            message,
        } => format!("{file}:{line}:{column}: {message}"),
        other => format!("{file}: {other}"),
    }
}

/// The outcomes of `counts` from a sampled run: each probability the fraction of shots.
fn sampled(counts: &BTreeMap<u64, usize>, num_bits: usize) -> Outcomes {
    let shots: usize = counts.values().sum();
    Outcomes {
        num_bits,
        probabilities: counts
            .iter()
            .map(|(&k, &n)| (k, n as f64 / shots as f64))
            .collect(),
        shots: Some(shots),
    }
}

/// A Pauli product written as `P(name)` factors joined by `*`, on the named qubits.
fn observable(text: &str, qubit_names: &[String], end: &[usize]) -> Result<PauliProduct, String> {
    let wrong = |why: &str| {
        format!("`--expect {text}`: {why}; write Paulis on named qubits, as in `Z(a)*X(b)`")
    };
    let mut factors = Vec::new();
    for factor in text.split('*').map(str::trim) {
        let mut chars = factor.chars();
        let pauli = match chars.next() {
            Some('I') => Pauli::I,
            Some('X') => Pauli::X,
            Some('Y') => Pauli::Y,
            Some('Z') => Pauli::Z,
            _ => {
                return Err(wrong(&format!(
                    "`{factor}` does not start with I, X, Y or Z"
                )))
            }
        };
        let name = chars
            .as_str()
            .strip_prefix('(')
            .and_then(|rest| rest.strip_suffix(')'))
            .ok_or_else(|| wrong(&format!("`{factor}` needs its qubit in `( )`")))?
            .trim();
        let qubit = qubit_names
            .iter()
            .position(|n| n == name)
            .ok_or_else(|| wrong(&format!("the program has no qubit `{name}`")))?;
        factors.push((end[qubit], pauli));
    }
    PauliProduct::new(&factors).map_err(|e| wrong(&e.to_string()))
}

/// What fitting the program to the device cost: where each qubit went, the swaps, and the
/// counts before and after.
fn fit_report(fit: &Transpiled, qubit_names: &[String]) -> String {
    let places = |layout: &[usize]| {
        qubit_names
            .iter()
            .zip(layout)
            .map(|(name, p)| format!("{name}→{p}"))
            .collect::<Vec<_>>()
            .join(" ")
    };
    let change = |what: &str, before: usize, after: usize| format!("{what} {before} → {after}");
    let (b, a): (Counts, Counts) = (fit.before, fit.after);
    format!(
        "placed   {}\nended    {}\nfitted   {} swaps; {}, {} ({} turns about Z), {}\n",
        places(&fit.start),
        places(&fit.end),
        fit.swaps,
        change("two-qubit gates", b.two_qubit, a.two_qubit),
        change("one-qubit", b.one_qubit, a.one_qubit),
        a.z_turns,
        change("depth", b.depth, a.depth),
    )
}

/// A designed chip's plan: its layout, each qubit's frequency, each coupler's `ZZ`, the margin
/// and the yield.
fn plan_report(designed: &Design, yields: f64) -> String {
    let plan = &designed.plan;
    let layout = &designed.layout;
    let ghz = |f: f64| format!("{:.3}", f / 1e9);
    let mut out = format!(
        "chip     {} qubits, {} couplers, {} frequencies\n",
        layout.num_qubits(),
        layout.couplers().len(),
        plan.colours.iter().max().map_or(0, |c| c + 1)
    );
    out += "freq GHz ";
    out += &plan
        .frequencies_hz
        .iter()
        .enumerate()
        .map(|(q, &f)| format!("Q{q} {}", ghz(f)))
        .collect::<Vec<_>>()
        .join("  ");
    out += "\nZZ kHz   ";
    out += &layout
        .couplers()
        .iter()
        .zip(&plan.check.zz_hz)
        .map(|(&(a, b), zz)| match zz {
            Some(zz) => format!("{a}-{b} {:.0}", zz / 1e3),
            None => format!("{a}-{b} ?"),
        })
        .collect::<Vec<_>>()
        .join("  ");
    out += &format!(
        "\nplan     margin {:.0} MHz before the nearest collision, worst ZZ {:.0} kHz; \
         yield {yields:.3} ({} chips made {:.0} MHz off)\n",
        plan.check.margin_hz / 1e6,
        plan.check.worst_zz_hz / 1e3,
        CHIP_YIELD_SAMPLES,
        CHIP_SCATTER_HZ / 1e6,
    );
    out
}

/// The circuit, one instruction a line, on the named qubits and bits.
fn listing(circuit: &Circuit, qubits: &[String], bits: &[String]) -> String {
    let mut out = format!(
        "\ncircuit ({} instructions)\n",
        circuit.instructions().len()
    );
    let width = circuit.instructions().len().to_string().len();
    for (i, instruction) in circuit.instructions().iter().enumerate() {
        out += &format!("{:>width$}  {}\n", i + 1, line(instruction, qubits, bits));
    }
    out
}

/// One instruction as text: `rz(1.5708) Q2`, `cz Q1, Q2`, `measure Q0 => m[0]`,
/// `when m[0] = 1: x Q1`.
fn line(instruction: &Instruction, qubits: &[String], bits: &[String]) -> String {
    let q = |i: &usize| qubits.get(*i).cloned().unwrap_or_else(|| format!("Q{i}"));
    let b = |i: &usize| bits.get(*i).cloned().unwrap_or_else(|| format!("bit {i}"));
    match instruction {
        Instruction::Gate { gate, qubits } => {
            let on = qubits.iter().map(q).collect::<Vec<_>>().join(", ");
            format!("{} {on}", gate_text(gate))
        }
        Instruction::Measure { qubit, bit } => format!("measure {} => {}", q(qubit), b(bit)),
        Instruction::Reset { qubit } => format!("reset {}", q(qubit)),
        Instruction::Wait { qubit, seconds } => {
            format!("wait {} {:.0} ns", q(qubit), seconds * 1e9)
        }
        Instruction::Sync { qubits } => {
            format!(
                "sync {}",
                qubits.iter().map(q).collect::<Vec<_>>().join(", ")
            )
        }
        Instruction::When {
            condition,
            instruction,
        } => format!(
            "when {}: {}",
            condition_text(condition, &b),
            line(instruction, qubits, bits)
        ),
    }
}

/// A gate's name, with its angle where it has one.
fn gate_text(gate: &Gate) -> String {
    let name = gate.kind().name();
    match gate {
        Gate::Phase(t) | Gate::Rx(t) | Gate::Ry(t) | Gate::Rz(t) | Gate::ControlledPhase(t) => {
            format!("{name}({t:.4})")
        }
        Gate::Rotation { axis, angle } => format!(
            "{name}(({:.3}, {:.3}, {:.3}), {angle:.4})",
            axis[0], axis[1], axis[2]
        ),
        _ => name.to_string(),
    }
}

/// A condition as `m[0] = 1 and m[1] = 0`.
fn condition_text(condition: &Condition, bit: &dyn Fn(&usize) -> String) -> String {
    condition
        .terms()
        .iter()
        .map(|(i, value)| format!("{} = {}", bit(i), u8::from(*value)))
        .collect::<Vec<_>>()
        .join(" and ")
}

/// The outcomes, likeliest first, at most `top` of them.
fn outcome_table(outcomes: &Outcomes, bit_names: &[String], top: usize) -> String {
    let mut out = String::new();
    if bit_names.is_empty() {
        return "\nno bits are measured\n".to_string();
    }
    let header = format!("outcome ({})", bit_names.join(" "));
    let digits = |k: u64| {
        (0..bit_names.len())
            .map(|b| if (k >> b) & 1 == 1 { "1" } else { "0" })
            .collect::<Vec<_>>()
            .join(" ")
    };
    let mut rows: Vec<(u64, f64)> = outcomes
        .probabilities
        .iter()
        .map(|(&k, &p)| (k, p))
        .collect();
    // Likeliest first; equal probabilities in the order of their outcome, so the order is fixed.
    rows.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    let width = header.chars().count().max(2 * bit_names.len() - 1);
    out += &format!("\n{header:<width$}  probability\n");
    for &(k, p) in rows.iter().take(top) {
        let error = match outcomes.shots {
            None => String::new(),
            Some(_) => format!(" ± {:.4}", outcomes.standard_error(k)),
        };
        out += &format!("{:<width$}  {p:.4}{error}\n", digits(k));
    }
    if rows.len() > top {
        let rest: f64 = rows.iter().skip(top).map(|r| r.1).sum();
        out += &format!(
            "… {} more outcomes, together {rest:.4} (`--top` shows more)\n",
            rows.len() - top
        );
    }
    out
}

/// Each observable as written, and its expectation.
fn expectation_table(written: &[String], estimates: &[Estimate], sampled: bool) -> String {
    if written.is_empty() {
        return String::new();
    }
    let width = written
        .iter()
        .map(|w| w.chars().count())
        .max()
        .unwrap_or(0)
        .max("expectation".len());
    let mut out = format!("\n{:<width$}  value\n", "expectation");
    for (w, e) in written.iter().zip(estimates) {
        let error = if sampled {
            format!(" ± {:.4}", e.standard_error)
        } else {
            String::new()
        };
        out += &format!("{w:<width$}  {:+.4}{error}\n", e.value);
    }
    out
}

#[cfg(test)]
#[path = "../tst/run_tests.rs"]
mod tests;
