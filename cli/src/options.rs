//! The command line: what `qsim` was asked to do.
//!
//! ```text
//! qsim PROGRAM.qsim [--device FILE.qdev [--transpile] | --chip SHAPE] [--circuit]
//!                   [--engine exact|trajectories|gpu] [--shots N] [--seed S]
//!                   [--expect OBSERVABLE]... [--top N]
//! qsim experiment ghz [--sizes 2,4,8] [--shots N] [--seed S] [--engines exact,trajectories,gpu]
//! qsim --help
//! ```
//!
//! Read by hand rather than with a library: the arguments are a list of words, and each option is
//! a word followed by its value, so one pass over the list reads them all.

use std::path::PathBuf;

use quantum_sim::chip::Shape;

use crate::constants::{
    DEFAULT_SEED, DEFAULT_SHOTS, DEFAULT_TOP, EXPERIMENT_SHOTS, EXPERIMENT_SIZES,
};
use crate::experiment::ExperimentOptions;

/// What `qsim --help` prints.
pub const USAGE: &str = "\
qsim: run a quantum program on a simulated device.

usage: qsim PROGRAM.qsim [options]

options:
  --device FILE.qdev      the hardware, noise included (default: ideal, no noise)
  --transpile             fit the program to the device first: place its qubits, add swaps
                          where the wiring needs them, and rewrite every gate in the gates
                          the device runs; prints what that cost
  --chip SHAPE            design a chip of that shape for the program (line, ring, grid or
                          heavy-hex): a typical transmon chip just large enough, with a
                          frequency for every qubit that collides with none near it; prints
                          the plan, then fits the program to the chip and runs it
  --circuit               print the circuit that runs, gate by gate (after fitting, on the
                          chip's own qubits Q0, Q1, ...)
  --engine NAME           exact (default; up to 12 qubits), trajectories (up to 30),
                          or gpu (the trajectory engine on this machine's GPU)
  --shots N               shots for trajectories and gpu (default 1000)
  --seed S                the seed every shot draws from (default 1)
  --expect OBSERVABLE     a Pauli product to average, such as Z(a) or X(q[0])*X(q[1]);
                          may be given more than once
  --top N                 how many outcomes to print, likeliest first (default 16)
  --help                  this text

usage: qsim experiment ghz [options]

  How a GHZ state's coherence dies as it grows, at every size up to each engine's limit,
  against the prediction e^(-n t/T2), with each engine timed.
  --sizes 2,4,8,...       the GHZ sizes in qubits (default 2,4,8,12,16,20)
  --shots N               shots per size for the trajectory engines (default 400)
  --seed S                the seed (default 1)
  --engines a,b,...       which engines (default exact,trajectories,gpu; gpu is left out
                          where no GPU is found)
";

/// Which engine runs the program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EngineChoice {
    /// The exact density-matrix engine.
    Exact,
    /// The trajectory engine on the CPU.
    Trajectories,
    /// The trajectory engine on the GPU.
    Gpu,
}

impl EngineChoice {
    /// The engine's name on the command line.
    pub fn name(self) -> &'static str {
        match self {
            EngineChoice::Exact => "exact",
            EngineChoice::Trajectories => "trajectories",
            EngineChoice::Gpu => "gpu",
        }
    }
}

/// A run, as the command line asked for it.
#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    /// The program file.
    pub program: PathBuf,
    /// The device file; `None` for the ideal computation.
    pub device: Option<PathBuf>,
    /// Whether to fit the program to the device (place, route, synthesise) before running it.
    /// Always so with [`Options::chip`].
    pub transpile: bool,
    /// The shape of a chip to design for the program and run it on, in place of a device file.
    pub chip: Option<Shape>,
    /// Whether to print the circuit that runs, gate by gate.
    pub circuit: bool,
    /// The engine.
    pub engine: EngineChoice,
    /// Shots, for the trajectory engines.
    pub shots: usize,
    /// The seed, for the trajectory engines.
    pub seed: u64,
    /// The observables to average, as written.
    pub expect: Vec<String>,
    /// How many outcomes to print.
    pub top: usize,
}

/// What the command line asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// Print [`USAGE`].
    Help,
    /// Run the GHZ experiment.
    Experiment(ExperimentOptions),
    /// Run a program.
    Run(Options),
}

/// Read the arguments after the command's own name. Errors with a message saying what is wrong.
pub fn parse_args(args: &[String]) -> Result<Command, String> {
    if args.first().map(String::as_str) == Some("experiment") {
        return parse_experiment(&args[1..]);
    }
    let mut program = None;
    let mut device = None;
    let mut transpile = false;
    let mut chip = None;
    let mut circuit = false;
    let mut engine = EngineChoice::Exact;
    let mut shots = DEFAULT_SHOTS;
    let mut seed = DEFAULT_SEED;
    let mut expect = Vec::new();
    let mut top = DEFAULT_TOP;
    let mut words = args.iter();
    while let Some(word) = words.next() {
        let mut value = |option: &str| {
            words
                .next()
                .cloned()
                .ok_or_else(|| format!("`{option}` needs a value after it"))
        };
        match word.as_str() {
            "--help" | "-h" => return Ok(Command::Help),
            "--device" => device = Some(PathBuf::from(value("--device")?)),
            "--transpile" => transpile = true,
            "--circuit" => circuit = true,
            "--chip" => {
                let name = value("--chip")?;
                chip = Some(Shape::from_name(&name).ok_or_else(|| {
                    format!("`{name}` is not a chip shape; use line, ring, grid or heavy-hex")
                })?);
            }
            "--engine" => {
                engine = match value("--engine")?.as_str() {
                    "exact" => EngineChoice::Exact,
                    "trajectories" => EngineChoice::Trajectories,
                    "gpu" => EngineChoice::Gpu,
                    other => {
                        return Err(format!(
                            "`{other}` is not an engine; use exact, trajectories or gpu"
                        ))
                    }
                }
            }
            "--shots" => shots = number("--shots", &value("--shots")?)?,
            "--seed" => seed = number("--seed", &value("--seed")?)?,
            "--expect" => expect.push(value("--expect")?),
            "--top" => top = number("--top", &value("--top")?)?,
            option if option.starts_with("--") => {
                return Err(format!("`{option}` is not an option; see `qsim --help`"))
            }
            file if program.is_none() => program = Some(PathBuf::from(file)),
            extra => return Err(format!("`{extra}` is a second program; give one")),
        }
    }
    let program = program.ok_or("give a program file to run, as in `qsim teleport.qsim`")?;
    if shots == 0 {
        return Err("`--shots` must be at least 1".to_string());
    }
    if chip.is_some() && device.is_some() {
        return Err("`--chip` designs the device; give it or `--device`, not both".to_string());
    }
    if transpile && device.is_none() && chip.is_none() {
        return Err(
            "`--transpile` fits a program to a device; give one with `--device`".to_string(),
        );
    }
    Ok(Command::Run(Options {
        program,
        device,
        transpile: transpile || chip.is_some(),
        chip,
        circuit,
        engine,
        shots,
        seed,
        expect,
        top,
    }))
}

/// The arguments after `experiment`: the experiment's name, then its options.
fn parse_experiment(args: &[String]) -> Result<Command, String> {
    match args.first().map(String::as_str) {
        Some("ghz") => {}
        Some(other) => {
            return Err(format!(
                "`{other}` is not an experiment; the one there is is `ghz`"
            ))
        }
        None => return Err("name the experiment: `qsim experiment ghz`".to_string()),
    }
    let mut options = ExperimentOptions {
        sizes: EXPERIMENT_SIZES.to_vec(),
        shots: EXPERIMENT_SHOTS,
        seed: DEFAULT_SEED,
        engines: vec![
            EngineChoice::Exact,
            EngineChoice::Trajectories,
            EngineChoice::Gpu,
        ],
    };
    let mut words = args[1..].iter();
    while let Some(word) = words.next() {
        let mut value = |option: &str| {
            words
                .next()
                .cloned()
                .ok_or_else(|| format!("`{option}` needs a value after it"))
        };
        match word.as_str() {
            "--help" | "-h" => return Ok(Command::Help),
            "--sizes" => {
                options.sizes = value("--sizes")?
                    .split(',')
                    .map(|s| number("--sizes", s.trim()))
                    .collect::<Result<_, _>>()?
            }
            "--shots" => options.shots = number("--shots", &value("--shots")?)?,
            "--seed" => options.seed = number("--seed", &value("--seed")?)?,
            "--engines" => {
                options.engines = value("--engines")?
                    .split(',')
                    .map(|name| match name.trim() {
                        "exact" => Ok(EngineChoice::Exact),
                        "trajectories" => Ok(EngineChoice::Trajectories),
                        "gpu" => Ok(EngineChoice::Gpu),
                        other => Err(format!(
                            "`{other}` is not an engine; use exact, trajectories or gpu"
                        )),
                    })
                    .collect::<Result<_, _>>()?
            }
            other => {
                return Err(format!(
                    "`{other}` is not an option of the experiment; see `qsim --help`"
                ))
            }
        }
    }
    if options.shots == 0 {
        return Err("`--shots` must be at least 1".to_string());
    }
    Ok(Command::Experiment(options))
}

/// A whole number given to `option`.
fn number<T: std::str::FromStr>(option: &str, text: &str) -> Result<T, String> {
    text.parse()
        .map_err(|_| format!("`{option}` takes a whole number, not `{text}`"))
}

#[cfg(test)]
#[path = "../tst/options_tests.rs"]
mod tests;
