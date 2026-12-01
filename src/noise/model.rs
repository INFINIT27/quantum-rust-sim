//! Noise models, and compiling a circuit with one into a [`Program`] the engines run.
//!
//! A [`NoiseModel`] says which channels follow which operations. Two ways to build one:
//!
//! - **By hand**, to study one effect alone: "this channel after every `H`", "this readout error on
//!   qubit 2". Time plays no part, so `Wait` and `Sync` do nothing.
//! - **For a [`Device`]**, to simulate the hardware. Each gate is followed by the depolarizing
//!   noise of its infidelity and by relaxation over its duration; every idle stretch of every
//!   qubit relaxes; linked qubits idle together pick up their coupling; a reset is followed by its
//!   error; a measurement gets its readout error.
//!
//! # Time, with a device
//!
//! The circuit is laid out in time ([`crate::circuit::lay_out`]), and the timeline is cut at every
//! instant an instruction starts or ends. Between two cuts nothing starts or stops, so each qubit
//! is either busy (in a gate, a measurement or a reset) or idle throughout. Each idle qubit relaxes
//! for that stretch, and each pair of linked qubits both idle couples for it. Every qubit idles
//! until the whole circuit is over, as it would on hardware while the others finish.
//!
//! Three simplifications, each stated so it can be revisited:
//! - A gate's relaxation is applied after the ideal gate, for the gate's duration, rather than
//!   interleaved with it.
//! - The coupling between linked qubits is applied only while both idle: during a gate, the
//!   gate's own calibration is assumed to absorb it.
//! - No relaxation is added during a measurement or a reset; their own error figures are assumed
//!   to include it.
//!
//! # Conditioned instructions
//!
//! A conditioned instruction becomes its ops, each wrapped in [`Op::When`]: the gate and its
//! depolarizing noise happen only when the condition holds. Its slot in time is reserved either
//! way, so its qubits count as busy (no coupling) and relax for the slot's length, conditioned or
//! not. When the gate does not run, the qubits do in fact idle, and their coupling to idle
//! neighbours over that slot is left out: a fourth simplification, in the spirit of the second.

use std::collections::HashMap;

use crate::circuit::{lay_out, Circuit, Condition, GateKind, Instruction};
use crate::error::Error;
use crate::linalg::Matrix;
use crate::noise::channel::Channel;
use crate::noise::device::{depolarizing_for_infidelity, Device};
use crate::noise::readout::ReadoutError;

/// One operation of a compiled program.
#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    /// An ideal gate's matrix on its qubits.
    Gate {
        /// 2×2 or 4×4, the first listed qubit the more significant bit.
        matrix: Matrix,
        /// The qubits.
        qubits: Vec<usize>,
    },
    /// A noise channel on its qubits.
    Noise {
        /// The channel.
        channel: Channel,
        /// The qubits, as many as the channel acts on.
        qubits: Vec<usize>,
    },
    /// Measure `qubit` into classical bit `bit`, with the qubit's readout error.
    Measure {
        /// The qubit.
        qubit: usize,
        /// The classical bit.
        bit: usize,
    },
    /// Return `qubit` to `|0⟩`.
    Reset {
        /// The qubit.
        qubit: usize,
    },
    /// Run `op` only if `condition` holds for the recorded classical bits at this point: classical
    /// feedback ([`crate::circuit::Condition`]). The compiler puts only a `Gate`, a `Noise`, a
    /// `Measure` or a `Reset` inside; an engine meeting a `When` inside a `When` requires both
    /// conditions.
    When {
        /// What must hold.
        condition: Condition,
        /// What runs if it does.
        op: Box<Op>,
    },
}

impl Op {
    /// The conditions this op waits on, outermost first, and the op under them: `([], self)` for
    /// an op that is not a `When`. An op runs when every condition holds.
    pub fn split_conditions(&self) -> (Vec<&Condition>, &Op) {
        let mut conditions = Vec::new();
        let mut op = self;
        while let Op::When {
            condition,
            op: inner,
        } = op
        {
            conditions.push(condition);
            op = inner;
        }
        (conditions, op)
    }
}

/// A circuit with its noise, in the order it acts: what every engine runs.
#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    /// The number of qubits.
    pub num_qubits: usize,
    /// The number of classical bits.
    pub num_bits: usize,
    /// The operations, in order.
    pub ops: Vec<Op>,
    /// Qubit `q`'s readout error at index `q`; `None` for a perfect readout.
    pub readout: Vec<Option<ReadoutError>>,
    /// How long the circuit takes on the device, in seconds; zero without one.
    pub seconds: f64,
}

impl Program {
    /// The circuit with no noise.
    pub fn ideal(circuit: &Circuit) -> Program {
        NoiseModel::none()
            .compile(circuit)
            .expect("a model without noise compiles every checked circuit")
    }
}

/// Which channels follow which operations. See the module documentation.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NoiseModel {
    after_gate: HashMap<GateKind, Vec<Channel>>,
    readout: HashMap<usize, ReadoutError>,
    after_reset: HashMap<usize, Channel>,
    device: Option<Device>,
}

impl NoiseModel {
    /// No noise.
    pub fn none() -> NoiseModel {
        NoiseModel::default()
    }

    /// Follow every gate of `kind` with `channel`, on the gate's qubits; several channels on one
    /// kind act in the order added. Errors if the channel and the gate act on different numbers of
    /// qubits.
    pub fn after_gate(&mut self, kind: GateKind, channel: Channel) -> Result<&mut Self, Error> {
        if channel.qubits() != kind.qubits() {
            return Err(Error::WrongQubitCount {
                expected: kind.qubits(),
                given: channel.qubits(),
            });
        }
        self.after_gate.entry(kind).or_default().push(channel);
        Ok(self)
    }

    /// Give `qubit` a readout error, replacing any it had.
    pub fn readout(&mut self, qubit: usize, error: ReadoutError) -> &mut Self {
        self.readout.insert(qubit, error);
        self
    }

    /// Follow every reset of `qubit` with `channel`, replacing any it had. Errors unless the channel
    /// acts on one qubit.
    pub fn after_reset(&mut self, qubit: usize, channel: Channel) -> Result<&mut Self, Error> {
        if channel.qubits() != 1 {
            return Err(Error::WrongQubitCount {
                expected: 1,
                given: channel.qubits(),
            });
        }
        self.after_reset.insert(qubit, channel);
        Ok(self)
    }

    /// The model of a device: gate, readout and reset errors from its numbers, and relaxation and
    /// coupling from its timing. Errors if the device fails [`Device::check`].
    pub fn for_device(device: Device) -> Result<NoiseModel, Error> {
        device.check()?;
        let mut model = NoiseModel::none();
        let mut gates: Vec<_> = device.gates.iter().collect();
        gates.sort_by_key(|(kind, _)| **kind);
        for (&kind, spec) in gates {
            if spec.infidelity > 0.0 {
                let p = depolarizing_for_infidelity(spec.infidelity, kind.qubits());
                model.after_gate(kind, Channel::depolarizing(kind.qubits(), p)?)?;
            }
        }
        for (q, spec) in device.qubits.iter().enumerate() {
            if spec.readout != ReadoutError::perfect() {
                model.readout(q, spec.readout);
            }
            if spec.reset_error > 0.0 {
                model.after_reset(q, Channel::bit_flip(spec.reset_error)?)?;
            }
        }
        model.device = Some(device);
        Ok(model)
    }

    /// The device the model was built for, if any.
    pub fn device(&self) -> Option<&Device> {
        self.device.as_ref()
    }

    /// Compile `circuit` with this model's noise. With a device, errors if the circuit has more
    /// qubits than the device, uses a gate kind the device does not run, or puts a two-qubit gate
    /// on qubits that are not linked.
    pub fn compile(&self, circuit: &Circuit) -> Result<Program, Error> {
        let mut readout = vec![None; circuit.num_qubits()];
        for (&q, &error) in &self.readout {
            if let Some(slot) = readout.get_mut(q) {
                *slot = Some(error);
            }
        }
        let (ops, seconds) = match &self.device {
            None => {
                let mut ops = Vec::new();
                for instruction in circuit.instructions() {
                    self.push_ops(instruction, &mut ops);
                }
                (ops, 0.0)
            }
            Some(device) => self.timed(circuit, device)?,
        };
        Ok(Program {
            num_qubits: circuit.num_qubits(),
            num_bits: circuit.num_bits(),
            ops,
            readout,
            seconds,
        })
    }

    /// Push an instruction's ops, with the noise that follows it but no relaxation.
    fn push_ops(&self, instruction: &Instruction, ops: &mut Vec<Op>) {
        match instruction {
            Instruction::Gate { gate, qubits } => {
                ops.push(Op::Gate {
                    matrix: gate.matrix(),
                    qubits: qubits.clone(),
                });
                for channel in self.after_gate.get(&gate.kind()).into_iter().flatten() {
                    ops.push(Op::Noise {
                        channel: channel.clone(),
                        qubits: qubits.clone(),
                    });
                }
            }
            Instruction::Measure { qubit, bit } => ops.push(Op::Measure {
                qubit: *qubit,
                bit: *bit,
            }),
            Instruction::Reset { qubit } => {
                ops.push(Op::Reset { qubit: *qubit });
                if let Some(channel) = self.after_reset.get(qubit) {
                    ops.push(Op::Noise {
                        channel: channel.clone(),
                        qubits: vec![*qubit],
                    });
                }
            }
            Instruction::Wait { .. } | Instruction::Sync { .. } => {}
            Instruction::When {
                condition,
                instruction,
            } => {
                // The inner instruction's ops, its noise included, each under the condition: if
                // the gate does not run, neither does the error that comes with running it.
                let mut inner = Vec::new();
                self.push_ops(instruction, &mut inner);
                ops.extend(inner.into_iter().map(|op| Op::When {
                    condition: condition.clone(),
                    op: Box::new(op),
                }));
            }
        }
    }

    /// The ops of `circuit` on `device`, in time order, and the circuit's duration. See the module
    /// documentation.
    fn timed(&self, circuit: &Circuit, device: &Device) -> Result<(Vec<Op>, f64), Error> {
        let n = circuit.num_qubits();
        if n > device.qubits.len() {
            return Err(Error::QubitOutOfRange {
                qubit: n - 1,
                num_qubits: device.qubits.len(),
            });
        }
        let instructions = circuit.instructions();
        for instruction in instructions {
            if let Instruction::Gate { qubits, .. } = instruction.action() {
                if let [a, b] = qubits[..] {
                    if device.link(a, b).is_none() {
                        return Err(Error::NotConnected(a, b));
                    }
                }
            }
        }
        let timeline = lay_out(circuit, |instruction| match instruction.action() {
            Instruction::Gate { gate, .. } => device
                .gates
                .get(&gate.kind())
                .map(|g| g.seconds)
                .ok_or(Error::NoGateDuration(gate.kind().name())),
            Instruction::Measure { .. } => Ok(device.measure_seconds),
            Instruction::Reset { .. } => Ok(device.reset_seconds),
            Instruction::Wait { seconds, .. } => Ok(*seconds),
            // A `When` inside a `When` is rejected when the circuit is built.
            Instruction::Sync { .. } | Instruction::When { .. } => Ok(0.0),
        })?;
        let slots = &timeline.slots;

        // Every instant something starts or ends, in order.
        let mut cuts: Vec<f64> = vec![0.0, timeline.end];
        cuts.extend(slots.iter().flat_map(|s| [s.start, s.end]));
        cuts.sort_by(f64::total_cmp);
        cuts.dedup();
        let piece_of = |t: f64| cuts.partition_point(|&c| c < t);

        // busy[k][q]: qubit q is in a gate, measurement or reset during piece k (cuts[k]..cuts[k+1]).
        let pieces = cuts.len() - 1;
        let mut busy = vec![vec![false; n]; pieces];
        for (instruction, slot) in instructions.iter().zip(slots) {
            // A conditioned instruction holds its qubits whether or not it runs: the slot is
            // reserved before the run, when the outcome is not yet known.
            let occupies = matches!(
                instruction.action(),
                Instruction::Gate { .. } | Instruction::Measure { .. } | Instruction::Reset { .. }
            );
            if occupies {
                for piece in &mut busy[piece_of(slot.start)..piece_of(slot.end)] {
                    for q in instruction.qubits() {
                        piece[q] = true;
                    }
                }
            }
        }

        // Instructions by start time; the sort is stable, so instructions starting together keep
        // circuit order, which on any one qubit is also time order.
        let mut by_start: Vec<usize> = (0..instructions.len()).collect();
        by_start.sort_by(|&i, &j| slots[i].start.total_cmp(&slots[j].start));
        let mut next = by_start.iter().peekable();

        let mut ops = Vec::new();
        for (k, &t) in cuts.iter().enumerate() {
            while let Some(&&i) = next.peek() {
                if slots[i].start > t {
                    break;
                }
                self.push_ops(&instructions[i], &mut ops);
                // The gate's relaxation is not conditioned: whether the gate runs or not, its
                // qubits spend the slot and relax for its length, and the relaxation applied after
                // a gate is already the idle one (the first simplification above).
                if let Instruction::Gate { qubits, .. } = instructions[i].action() {
                    let length = slots[i].end - slots[i].start;
                    if length > 0.0 {
                        for &q in qubits {
                            ops.push(relax(device, q, length)?);
                        }
                    }
                }
                next.next();
            }
            if k == pieces {
                break;
            }
            let length = cuts[k + 1] - t;
            for q in (0..n).filter(|&q| !busy[k][q]) {
                ops.push(relax(device, q, length)?);
            }
            for link in &device.links {
                let both_idle = link.a < n && link.b < n && !busy[k][link.a] && !busy[k][link.b];
                if link.zz_rad_per_s != 0.0 && both_idle {
                    ops.push(Op::Noise {
                        channel: Channel::zz_coupling(link.zz_rad_per_s, length)?,
                        qubits: vec![link.a, link.b],
                    });
                }
            }
        }
        Ok((ops, timeline.end))
    }
}

/// Qubit `q` relaxing for `seconds`, by the device's numbers.
fn relax(device: &Device, q: usize, seconds: f64) -> Result<Op, Error> {
    Ok(Op::Noise {
        channel: device.qubits[q].relaxation.over(seconds)?,
        qubits: vec![q],
    })
}

#[cfg(test)]
#[path = "../../tst/noise/model_tests.rs"]
mod tests;
