//! The lab's state: the program being edited, what it compiles to, the run settings, and the
//! last result.
//!
//! The program is compiled on every edit, which takes microseconds, so the diagram follows the
//! text as it is typed, and a mistake shows its line and column at once. While the text does not
//! compile, the diagram of the last version that did stays up, so the picture does not vanish at
//! every half-typed word.
//!
//! A run happens on its own thread. A trajectory run of a large program can take seconds, and the
//! window stays responsive meanwhile, so the program can be read and edited. [`Lab::poll`]
//! collects the result when it is ready. One run at a time: [`Lab::run`] does nothing while one
//! is going.
//!
//! The GPU engine is opened once, on a thread of its own when the app starts ([`Lab::find_gpu`]):
//! finding a GPU and compiling its kernels takes a moment, and is never worth doing again. The
//! engine is offered only once a GPU is found, and every run after uses the same one.
//!
//! On a device that runs only its native gates between neighbours ([`DevicePreset::fits`]), the
//! program is fitted to it on every edit ([`crate::fitting`]), and a run runs the fitted circuit.

use std::panic::{self, AssertUnwindSafe};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Instant;

use quantum_gpu::GpuTrajectories;
use quantum_sim::lang::{self, Compiled};
use quantum_sim::{Circuit, Engine, Error, Exact, NoiseModel, Outcomes, Trajectories};

use crate::constants::{
    DEFAULT_SHOTS, MAX_OUTCOME_ROWS, MAX_SHOTS, STEP_VIEW_MAX_QUBITS, TRAJECTORY_SEED,
};
use crate::device::DevicePreset;
use crate::diagram::{seconds_label, Diagram};
use crate::examples::Example;
use crate::fitting::{fit, Fit};
use crate::steps::{snapshots, Snapshot};

/// Which engine runs the program.
#[derive(Debug, Default, Copy, Clone, PartialEq, Eq)]
pub enum EngineChoice {
    /// The density matrix: exact probabilities, no sampling error, small programs only.
    #[default]
    Exact,
    /// Random pure-state runs, one per shot: probabilities with a standard error, up to 30
    /// qubits.
    Trajectories,
    /// The same runs with the state on the GPU: the same draws from the same seed, so the same
    /// counts, and faster from about 15 qubits.
    Gpu,
}

impl EngineChoice {
    /// Every engine, in the order the lab lists them.
    pub const ALL: [Self; 3] = [Self::Exact, Self::Trajectories, Self::Gpu];

    /// The engine's name in the lab.
    pub fn name(self) -> &'static str {
        match self {
            Self::Exact => "Exact (density matrix)",
            Self::Trajectories => "Trajectories (shots)",
            Self::Gpu => "Trajectories on the GPU (shots)",
        }
    }

    /// One sentence on the engine, for its hover text.
    pub fn description(self) -> &'static str {
        match self {
            Self::Exact => {
                "Every probability exactly, from the density matrix. Up to 12 qubits, fewer when \
                 many qubits are measured."
            }
            Self::Trajectories => {
                "One random run of the state per shot; each probability comes with its standard \
                 error. Up to 30 qubits."
            }
            Self::Gpu => {
                "The trajectory engine with the state on the GPU: the same draws, so the same \
                 counts. Faster from about 15 qubits, slower below, where waiting for the card \
                 costs more than the run. Up to 30 qubits, as the GPU's memory allows."
            }
        }
    }

    /// Whether the engine samples shots, so a run states how many.
    pub fn takes_shots(self) -> bool {
        self != Self::Exact
    }
}

/// One outcome in the results.
#[derive(Debug, Clone, PartialEq)]
pub struct OutcomeRow {
    /// The recorded bits, the first declared bit first: `"011"` for `m0 = 0, m1 = 1, out = 1`.
    pub bits: String,
    /// The same bits read as whole numbers, one per register: `"sum = 7, seen = 4"`. See
    /// [`numbers`].
    pub numbers: String,
    /// Its probability.
    pub probability: f64,
    /// The probability's standard error: zero from the exact engine.
    pub standard_error: f64,
}

/// What a run gives the lab.
#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    /// The engine and device, as the lab names them.
    pub title: String,
    /// The bits' names, in the order the rows' characters follow.
    pub bit_names: Vec<String>,
    /// The most likely outcomes, at most [`MAX_OUTCOME_ROWS`], in outcome order.
    pub rows: Vec<OutcomeRow>,
    /// How many outcomes occurred but are not in `rows`.
    pub hidden: usize,
    /// The distribution itself, for analyses such as Shor's post-processing.
    pub outcomes: Outcomes,
    /// One line on the run: operations, time on the device, time taken.
    pub summary: String,
}

/// Turn `outcomes` into rows: the `max_rows` most likely, listed in outcome order with each
/// key's bits written first declared bit first, and a count of the rest.
pub fn report(
    outcomes: &Outcomes,
    bit_names: &[String],
    max_rows: usize,
) -> (Vec<OutcomeRow>, usize) {
    let mut by_likelihood: Vec<(u64, f64)> = outcomes
        .probabilities
        .iter()
        .map(|(&k, &p)| (k, p))
        .filter(|&(_, p)| p > 0.0)
        .collect();
    by_likelihood.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    let hidden = by_likelihood.len().saturating_sub(max_rows);
    by_likelihood.truncate(max_rows);
    by_likelihood.sort_by_key(|&(k, _)| k);
    let groups = registers(bit_names);
    let rows = by_likelihood
        .into_iter()
        .map(|(k, p)| OutcomeRow {
            bits: (0..bit_names.len())
                .map(|b| if (k >> b) & 1 == 1 { '1' } else { '0' })
                .collect(),
            numbers: numbers(k, &groups),
            probability: p,
            standard_error: outcomes.standard_error(k),
        })
        .collect();
    (rows, hidden)
}

/// A program's bits gathered into registers, in the order declared: each register's name and,
/// for each of its bits, the bit's place in the record and its weight's power of two.
///
/// A bit named `sum[k]` belongs to register `sum` and is worth `2^k`: the language's convention
/// (bit 0 the lowest) that the library's arithmetic follows, so `sum[0] = sum[1] = sum[2] = 1`
/// reads as `1 + 2 + 4 = 7`. A bit declared on its own (`helper`) is a register of one bit,
/// worth 1.
pub fn registers(bit_names: &[String]) -> Vec<(String, Vec<(usize, u32)>)> {
    let mut groups: Vec<(String, Vec<(usize, u32)>)> = Vec::new();
    for (place, name) in bit_names.iter().enumerate() {
        let (register, power) = match name.split_once('[') {
            Some((register, rest)) => (
                register,
                rest.trim_end_matches(']').parse::<u32>().unwrap_or(0),
            ),
            None => (name.as_str(), 0),
        };
        match groups.iter_mut().find(|(r, _)| r == register) {
            Some((_, bits)) => bits.push((place, power)),
            None => groups.push((register.to_string(), vec![(place, power)])),
        }
    }
    groups
}

/// For each bit, in the order declared, the index of its register in [`registers`]: the lab
/// paints every bit of one register in one colour, so `sum`'s bits can be told from `seen`'s in
/// a row such as `1110010`.
pub fn register_of_each_bit(bit_names: &[String]) -> Vec<usize> {
    let mut owners = vec![0; bit_names.len()];
    for (index, (_, bits)) in registers(bit_names).iter().enumerate() {
        for &(place, _) in bits {
            owners[place] = index;
        }
    }
    owners
}

/// The outcome `key` (bit `b` of the record in bit `b` of the key) read as one whole number per
/// register: `"sum = 7, seen = 4"`. Each register's value is the sum of `2^k` over its bits `[k]`
/// that read 1.
pub fn numbers(key: u64, registers: &[(String, Vec<(usize, u32)>)]) -> String {
    registers
        .iter()
        .map(|(name, bits)| {
            let value: u64 = bits
                .iter()
                .filter(|&&(place, _)| (key >> place) & 1 == 1)
                .map(|&(_, power)| 1u64 << power)
                .sum();
            format!("{name} = {value}")
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Run `compiled` on `device` with `engine` (taking `shots` shots for trajectories), and report.
/// Errors, as a message, when the device or the engine refuses the program. The GPU engine needs
/// a GPU, which [`run_program_on`] is given; here it is refused.
pub fn run_program(
    compiled: &Compiled,
    device: DevicePreset,
    engine: EngineChoice,
    shots: usize,
) -> Result<Report, String> {
    run_program_on(compiled, device, engine, shots, None)
}

/// [`run_program`], with the GPU engine that [`EngineChoice::Gpu`] runs on, if one was found.
pub fn run_program_on(
    compiled: &Compiled,
    device: DevicePreset,
    engine: EngineChoice,
    shots: usize,
    gpu: Option<&mut GpuTrajectories>,
) -> Result<Report, String> {
    let started = Instant::now();
    let fitted = fit(compiled, device)?;
    let circuit: &Circuit = fitted
        .as_ref()
        .map_or(&compiled.circuit, |f| &f.transpiled.circuit);
    // A fitted circuit runs on the very chip it was fitted to (a designed chip may have spare
    // qubits, so its size is not the program's).
    let model = match &fitted {
        Some(f) => NoiseModel::for_device(f.device.clone()),
        None => device.noise_model(circuit.num_qubits()),
    }
    .map_err(|e| e.to_string())?;
    let program = model.compile(circuit).map_err(|e| e.to_string())?;
    let outcomes = match engine {
        EngineChoice::Exact => Exact.outcomes(&program),
        EngineChoice::Trajectories => Trajectories {
            shots,
            seed: TRAJECTORY_SEED,
        }
        .outcomes(&program),
        EngineChoice::Gpu => {
            let gpu = gpu.ok_or("no GPU was found on this machine")?;
            (gpu.shots, gpu.seed) = (shots, TRAJECTORY_SEED);
            gpu.outcomes(&program)
        }
    }
    .map_err(|e| e.to_string())?;
    let (rows, hidden) = report(&outcomes, &compiled.bit_names, MAX_OUTCOME_ROWS);
    let title = if engine.takes_shots() {
        format!("{}, {} shots, {}", engine.name(), shots, device.name())
    } else {
        format!("{}, {}", engine.name(), device.name())
    };
    let on_device = if program.seconds > 0.0 {
        format!(", {} on the device", seconds_label(program.seconds))
    } else {
        String::new()
    };
    let mut summary = format!(
        "{} operations{on_device}; simulated in {}",
        program.ops.len(),
        seconds_label(started.elapsed().as_secs_f64())
    );
    if let Some(fit) = &fitted {
        summary = format!("{}\n{summary}", fit.summary());
    }
    Ok(Report {
        title,
        bit_names: compiled.bit_names.clone(),
        rows,
        hidden,
        summary,
        outcomes,
    })
}

/// Where a job on its own thread leaves its result, or why it failed.
type Job<T> = Arc<Mutex<Option<Result<T, String>>>>;

/// Where a running run leaves its report.
type Pending = Job<Report>;

/// Where the job working out the snapshots leaves them.
type StepsPending = Job<Vec<Snapshot>>;

/// The GPU engine, shared with the thread that opens it and the runs that use it.
type GpuSlot = Arc<Mutex<GpuStatus>>;

/// Whether the lab has a GPU engine.
enum GpuStatus {
    /// Not looked for yet, or being looked for.
    Unknown,
    /// Found and opened, with the GPU's name.
    Found(String, Box<GpuTrajectories>),
    /// Looked for and not found, with why.
    Absent(String),
}

impl std::fmt::Debug for GpuStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GpuStatus::Unknown => write!(f, "Unknown"),
            GpuStatus::Found(name, _) => write!(f, "Found({name:?})"),
            GpuStatus::Absent(why) => write!(f, "Absent({why:?})"),
        }
    }
}

/// A job's result, if it has finished. A poisoned lock means the job's thread panicked while
/// holding it, which is reported as a result too.
fn take<T>(pending: &Option<Job<T>>) -> Option<Result<T, String>> {
    match pending.as_ref()?.lock() {
        Ok(mut slot) => slot.take(),
        Err(_) => Some(Err("the job stopped unexpectedly".to_string())),
    }
}

/// The lab. See the module documentation.
#[derive(Debug)]
pub struct Lab {
    source: String,
    compiled: Result<Compiled, Error>,
    diagram: Option<Diagram>,
    fit: Option<Result<Fit, String>>,
    show_fitted: bool,
    device: DevicePreset,
    engine: EngineChoice,
    shots: usize,
    pending: Option<Pending>,
    result: Option<Result<Report, String>>,
    steps: Option<Result<Vec<Snapshot>, String>>,
    steps_pending: Option<StepsPending>,
    steps_generation: Arc<AtomicU64>,
    selected_step: Option<usize>,
    gpu: GpuSlot,
    gpu_name: Option<String>,
    looking_for_gpu: bool,
}

impl Default for Lab {
    fn default() -> Self {
        Lab::new()
    }
}

impl Lab {
    /// A lab holding the first example, on the ideal device, with the exact engine.
    pub fn new() -> Lab {
        let mut lab = Lab {
            source: String::new(),
            compiled: lang::compile(""),
            diagram: None,
            fit: None,
            show_fitted: false,
            device: DevicePreset::default(),
            engine: EngineChoice::default(),
            shots: DEFAULT_SHOTS,
            pending: None,
            result: None,
            steps: None,
            steps_pending: None,
            steps_generation: Arc::new(AtomicU64::new(0)),
            selected_step: None,
            gpu: Arc::new(Mutex::new(GpuStatus::Unknown)),
            gpu_name: None,
            looking_for_gpu: false,
        };
        lab.set_source(Example::ALL[0].source().to_string());
        lab
    }

    /// The program text.
    pub fn source(&self) -> &str {
        &self.source
    }

    /// Replace the program text and compile it. The last result is kept until the next run.
    pub fn set_source(&mut self, source: String) {
        if source == self.source && self.diagram.is_some() {
            return;
        }
        self.source = source;
        self.compiled = lang::compile(&self.source);
        if let Ok(compiled) = &self.compiled {
            self.diagram = Some(Diagram::of(compiled));
            self.refresh_fit();
            self.refresh_steps();
        }
    }

    /// Fit the current program to the device, if the device needs it.
    fn refresh_fit(&mut self) {
        if let Ok(compiled) = &self.compiled {
            self.fit = fit(compiled, self.device).transpose();
        }
    }

    /// The program fitted to the device, or why it could not be; `None` on a device that runs
    /// programs as written.
    pub fn fit(&self) -> Option<&Result<Fit, String>> {
        self.fit.as_ref()
    }

    /// Whether the circuit panel shows the fitted circuit instead of the program's.
    pub fn show_fitted(&self) -> bool {
        self.show_fitted && self.fit.is_some()
    }

    /// Show the fitted circuit, or the program's.
    pub fn set_show_fitted(&mut self, show: bool) {
        self.show_fitted = show;
    }

    /// Start working out the snapshots of the current program on the current device, on a thread
    /// of its own (`crate::steps`). A job already going for an older version stops at its next
    /// snapshot, and its result is never shown. The old snapshots stay until the new ones are
    /// ready, so the step view does not blink at every keystroke.
    fn refresh_steps(&mut self) {
        let (Ok(compiled), Some(diagram)) = (&self.compiled, &self.diagram) else {
            return;
        };
        if let Some(step) = self.selected_step {
            self.selected_step = (diagram.columns > 0).then(|| step.min(diagram.columns - 1));
        }
        let generation = self.steps_generation.fetch_add(1, Ordering::SeqCst) + 1;
        let n = compiled.circuit.num_qubits();
        if self.device.fits() {
            self.steps = Some(Err(format!(
                "The step view follows the program as written, and the {} runs a fitted circuit \
                 instead; choose another device to step through it.",
                self.device.name()
            )));
            self.steps_pending = None;
            return;
        }
        if n > STEP_VIEW_MAX_QUBITS {
            self.steps = Some(Err(format!(
                "The step view follows up to {STEP_VIEW_MAX_QUBITS} qubits; this program has {n}."
            )));
            self.steps_pending = None;
            return;
        }
        let pending: StepsPending = Arc::new(Mutex::new(None));
        let slot = Arc::clone(&pending);
        let current = Arc::clone(&self.steps_generation);
        let (circuit, diagram, device) = (compiled.circuit.clone(), diagram.clone(), self.device);
        thread::spawn(move || {
            let stale = || current.load(Ordering::SeqCst) != generation;
            let result = panic::catch_unwind(AssertUnwindSafe(|| {
                match device.noise_model(circuit.num_qubits()) {
                    Ok(model) => snapshots(&circuit, &diagram, &model, stale),
                    Err(error) => Some(Err(error.to_string())),
                }
            }))
            .unwrap_or_else(|_| Some(Err("working out the steps stopped unexpectedly".into())));
            if let (Some(result), Ok(mut slot)) = (result, slot.lock()) {
                *slot = Some(result);
            }
        });
        self.steps_pending = Some(pending);
    }

    /// The snapshots between the diagram's columns (`columns + 1` of them), or why there are
    /// none; `None` before the first are ready. They may belong to the previous version of the
    /// program for a moment after an edit: check their count against the diagram's columns.
    pub fn steps(&self) -> Option<&Result<Vec<Snapshot>, String>> {
        self.steps.as_ref()
    }

    /// Whether snapshots are being worked out.
    pub fn working_out_steps(&self) -> bool {
        self.steps_pending.is_some()
    }

    /// The selected column, whose step the lab shows before and after.
    pub fn selected_step(&self) -> Option<usize> {
        self.selected_step
    }

    /// Select a column, or none; a column past the diagram's last selects the last.
    pub fn select_step(&mut self, step: Option<usize>) {
        let columns = self.diagram.as_ref().map_or(0, |d| d.columns);
        self.selected_step = step.and_then(|s| (columns > 0).then(|| s.min(columns - 1)));
    }

    /// The compile error, if the text does not compile: line, column and message.
    pub fn error(&self) -> Option<&Error> {
        self.compiled.as_ref().err()
    }

    /// The diagram of the program, or of the last version that compiled.
    pub fn diagram(&self) -> Option<&Diagram> {
        self.diagram.as_ref()
    }

    /// The device runs simulate.
    pub fn device(&self) -> DevicePreset {
        self.device
    }

    /// Choose the device.
    pub fn set_device(&mut self, device: DevicePreset) {
        if device != self.device {
            self.device = device;
            self.refresh_fit();
            self.refresh_steps();
        }
    }

    /// The engine runs use.
    pub fn engine(&self) -> EngineChoice {
        self.engine
    }

    /// Choose the engine.
    pub fn set_engine(&mut self, engine: EngineChoice) {
        self.engine = engine;
    }

    /// Shots per trajectory run.
    pub fn shots(&self) -> usize {
        self.shots
    }

    /// Set the shots per trajectory run, between 1 and [`MAX_SHOTS`].
    pub fn set_shots(&mut self, shots: usize) {
        self.shots = shots.clamp(1, MAX_SHOTS);
    }

    /// Whether the program compiles and no run is going, so [`Lab::run`] would start one.
    pub fn can_run(&self) -> bool {
        self.compiled.is_ok() && self.pending.is_none()
    }

    /// Look for a GPU on a thread of its own, and open the GPU engine on it if there is one. Call
    /// once, when the app starts; until it is done, and if no GPU is found, the GPU engine is not
    /// offered ([`Lab::gpu_name`]).
    pub fn find_gpu(&mut self) {
        self.looking_for_gpu = true;
        let slot = Arc::clone(&self.gpu);
        thread::spawn(move || {
            let found = panic::catch_unwind(|| GpuTrajectories::new(1, TRAJECTORY_SEED));
            let status = match found {
                Ok(Ok(engine)) => {
                    GpuStatus::Found(engine.gpu().name().to_string(), Box::new(engine))
                }
                Ok(Err(e)) => GpuStatus::Absent(e.to_string()),
                Err(_) => GpuStatus::Absent("opening the GPU stopped unexpectedly".to_string()),
            };
            if let Ok(mut slot) = slot.lock() {
                *slot = status;
            }
        });
    }

    /// The GPU's name, once [`Lab::find_gpu`] has found one (and [`Lab::poll`] has seen it).
    pub fn gpu_name(&self) -> Option<&str> {
        self.gpu_name.as_deref()
    }

    /// Whether a run is going.
    pub fn running(&self) -> bool {
        self.pending.is_some()
    }

    /// Start a run of the current program on its own thread, if [`Lab::can_run`].
    pub fn run(&mut self) {
        let Ok(compiled) = &self.compiled else {
            return;
        };
        if self.pending.is_some() {
            return;
        }
        let pending: Pending = Arc::new(Mutex::new(None));
        let slot = Arc::clone(&pending);
        let (compiled, device, engine, shots) =
            (compiled.clone(), self.device, self.engine, self.shots);
        let gpu = Arc::clone(&self.gpu);
        thread::spawn(move || {
            // A panic in the simulator must still leave a result, or the lab would wait forever.
            let result = panic::catch_unwind(AssertUnwindSafe(|| {
                if engine != EngineChoice::Gpu {
                    return run_program(&compiled, device, engine, shots);
                }
                let mut status = gpu
                    .lock()
                    .map_err(|_| "the GPU engine stopped unexpectedly")?;
                let engine_on = match &mut *status {
                    GpuStatus::Found(_, engine) => Some(&mut **engine),
                    _ => None,
                };
                run_program_on(&compiled, device, engine, shots, engine_on)
            }))
            .unwrap_or_else(|_| Err("the run stopped unexpectedly".to_string()));
            if let Ok(mut slot) = slot.lock() {
                *slot = Some(result);
            }
        });
        self.pending = Some(pending);
    }

    /// Whether a run or the snapshots are being worked out, so the window should keep polling.
    pub fn busy(&self) -> bool {
        self.running() || self.working_out_steps() || self.looking_for_gpu
    }

    /// Collect a finished run's result and finished snapshots. Call once a frame; does nothing
    /// while the jobs go on.
    pub fn poll(&mut self) {
        if let Some(result) = take(&self.pending) {
            self.result = Some(result);
            self.pending = None;
        }
        if self.looking_for_gpu {
            if let Ok(status) = self.gpu.try_lock() {
                match &*status {
                    GpuStatus::Unknown => {}
                    GpuStatus::Found(name, _) => {
                        self.gpu_name = Some(name.clone());
                        self.looking_for_gpu = false;
                    }
                    GpuStatus::Absent(_) => self.looking_for_gpu = false,
                }
            }
        }
        if let Some(steps) = take(&self.steps_pending) {
            self.steps = Some(steps);
            self.steps_pending = None;
        }
    }

    /// The last finished run's report, or why it failed.
    pub fn result(&self) -> Option<&Result<Report, String>> {
        self.result.as_ref()
    }
}

#[cfg(test)]
#[path = "../tst/lab_tests.rs"]
mod tests;
