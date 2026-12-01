//! A circuit: numbered qubits, numbered classical bits, and the instructions that act on them.
//!
//! This is what the language will compile into. Every instruction is checked as it is added, so a
//! [`Circuit`] that exists is well formed and the engines need not check it again.
//!
//! # Numbering
//!
//! Qubit `q` is bit `q` of a basis state's index: qubit 0 is the least significant. With this
//! choice, adding a qubit to a register only adds a higher bit, the indices of the existing basis
//! states keep their meaning, and "is qubit `q` set in state `k`" is `(k >> q) & 1`. Classical bits
//! are numbered the same way in a measurement outcome.
//!
//! # Conditioned instructions
//!
//! [`Instruction::When`] runs a gate, a measurement or a reset only if classical bits read given
//! values ([`Condition`]): classical feedback. A `Wait` or a `Sync` cannot be conditioned, because
//! the time an instruction takes is fixed before the run starts (the layout in `timing.rs`
//! happens once, for every shot), and a `When` inside a `When` is written as one `When` whose
//! condition is both conditions together ([`Condition::and`]).

use crate::circuit::condition::Condition;
use crate::circuit::gate::Gate;
use crate::error::{within, Error};

/// One step of a circuit.
#[derive(Clone, Debug, PartialEq)]
pub enum Instruction {
    /// A gate on the listed qubits, in the gate's order (for `CNOT`, control then target).
    Gate {
        /// The gate.
        gate: Gate,
        /// The qubits, as many as the gate acts on.
        qubits: Vec<usize>,
    },
    /// Measure a qubit in the `{|0⟩, |1⟩}` basis and write the outcome to a classical bit.
    Measure {
        /// The qubit.
        qubit: usize,
        /// The classical bit written.
        bit: usize,
    },
    /// Return a qubit to `|0⟩`, whatever its state.
    Reset {
        /// The qubit.
        qubit: usize,
    },
    /// Leave a qubit alone for a time. Nothing happens in an ideal run; on a device it decays.
    Wait {
        /// The qubit.
        qubit: usize,
        /// For how long, in seconds.
        seconds: f64,
    },
    /// Make the listed qubits wait for the last of them, so what follows starts together.
    Sync {
        /// The qubits.
        qubits: Vec<usize>,
    },
    /// Run `instruction` (a gate, a measurement or a reset) only if `condition` holds for the
    /// recorded classical bits at that point. See the module documentation.
    When {
        /// What must hold.
        condition: Condition,
        /// What runs if it does.
        instruction: Box<Instruction>,
    },
}

impl Instruction {
    /// The qubits the instruction involves.
    pub fn qubits(&self) -> Vec<usize> {
        match self {
            Instruction::Gate { qubits, .. } | Instruction::Sync { qubits } => qubits.clone(),
            Instruction::Measure { qubit, .. }
            | Instruction::Reset { qubit }
            | Instruction::Wait { qubit, .. } => vec![*qubit],
            Instruction::When { instruction, .. } => instruction.qubits(),
        }
    }

    /// What the instruction does, with any condition taken off: the inner instruction of a
    /// `When`, else the instruction itself.
    pub fn action(&self) -> &Instruction {
        match self {
            Instruction::When { instruction, .. } => instruction,
            other => other,
        }
    }

    /// The condition the instruction waits on, if it is a `When`.
    pub fn condition(&self) -> Option<&Condition> {
        match self {
            Instruction::When { condition, .. } => Some(condition),
            _ => None,
        }
    }

    /// The classical bit the instruction writes, if it is a measurement (conditioned or not).
    pub fn bit_written(&self) -> Option<usize> {
        match self.action() {
            Instruction::Measure { bit, .. } => Some(*bit),
            _ => None,
        }
    }

    /// The instruction's name, for messages: `gate`, `measure`, `reset`, `wait`, `sync` or `when`.
    pub fn name(&self) -> &'static str {
        match self {
            Instruction::Gate { .. } => "gate",
            Instruction::Measure { .. } => "measure",
            Instruction::Reset { .. } => "reset",
            Instruction::Wait { .. } => "wait",
            Instruction::Sync { .. } => "sync",
            Instruction::When { .. } => "when",
        }
    }
}

/// A checked circuit. See the module documentation.
#[derive(Clone, Debug, PartialEq)]
pub struct Circuit {
    num_qubits: usize,
    num_bits: usize,
    instructions: Vec<Instruction>,
}

impl Circuit {
    /// An empty circuit on `num_qubits` qubits, each starting in `|0⟩`, and `num_bits` classical
    /// bits, each starting at 0.
    pub fn new(num_qubits: usize, num_bits: usize) -> Circuit {
        Circuit {
            num_qubits,
            num_bits,
            instructions: Vec::new(),
        }
    }

    /// The number of qubits.
    pub fn num_qubits(&self) -> usize {
        self.num_qubits
    }

    /// The number of classical bits.
    pub fn num_bits(&self) -> usize {
        self.num_bits
    }

    /// The instructions, in order.
    pub fn instructions(&self) -> &[Instruction] {
        &self.instructions
    }

    /// Check an instruction and append it. A rejected instruction leaves the circuit unchanged.
    pub fn add(&mut self, instruction: Instruction) -> Result<&mut Self, Error> {
        self.check(&instruction)?;
        self.instructions.push(instruction);
        Ok(self)
    }

    /// Append a gate on the listed qubits.
    pub fn gate(&mut self, gate: Gate, qubits: &[usize]) -> Result<&mut Self, Error> {
        self.add(Instruction::Gate {
            gate,
            qubits: qubits.to_vec(),
        })
    }

    /// Append `X` on `q`.
    pub fn x(&mut self, q: usize) -> Result<&mut Self, Error> {
        self.gate(Gate::X, &[q])
    }

    /// Append `Y` on `q`.
    pub fn y(&mut self, q: usize) -> Result<&mut Self, Error> {
        self.gate(Gate::Y, &[q])
    }

    /// Append `Z` on `q`.
    pub fn z(&mut self, q: usize) -> Result<&mut Self, Error> {
        self.gate(Gate::Z, &[q])
    }

    /// Append `H` on `q`.
    pub fn h(&mut self, q: usize) -> Result<&mut Self, Error> {
        self.gate(Gate::H, &[q])
    }

    /// Append a rotation about X by `angle` on `q`.
    pub fn rx(&mut self, angle: f64, q: usize) -> Result<&mut Self, Error> {
        self.gate(Gate::Rx(angle), &[q])
    }

    /// Append a rotation about Y by `angle` on `q`.
    pub fn ry(&mut self, angle: f64, q: usize) -> Result<&mut Self, Error> {
        self.gate(Gate::Ry(angle), &[q])
    }

    /// Append a rotation about Z by `angle` on `q`.
    pub fn rz(&mut self, angle: f64, q: usize) -> Result<&mut Self, Error> {
        self.gate(Gate::Rz(angle), &[q])
    }

    /// Append `CNOT` from `control` to `target`.
    pub fn cnot(&mut self, control: usize, target: usize) -> Result<&mut Self, Error> {
        self.gate(Gate::Cnot, &[control, target])
    }

    /// Append `CZ` on `a` and `b`.
    pub fn cz(&mut self, a: usize, b: usize) -> Result<&mut Self, Error> {
        self.gate(Gate::Cz, &[a, b])
    }

    /// Append a measurement of `qubit` into classical bit `bit`.
    pub fn measure(&mut self, qubit: usize, bit: usize) -> Result<&mut Self, Error> {
        self.add(Instruction::Measure { qubit, bit })
    }

    /// Measure qubit `q` into classical bit `q`, for every qubit. Errors at the first qubit with no
    /// classical bit of its number.
    pub fn measure_all(&mut self) -> Result<&mut Self, Error> {
        for q in 0..self.num_qubits {
            self.measure(q, q)?;
        }
        Ok(self)
    }

    /// Append a reset of `qubit`.
    pub fn reset(&mut self, qubit: usize) -> Result<&mut Self, Error> {
        self.add(Instruction::Reset { qubit })
    }

    /// Leave `qubit` alone for `seconds`.
    pub fn wait(&mut self, qubit: usize, seconds: f64) -> Result<&mut Self, Error> {
        self.add(Instruction::Wait { qubit, seconds })
    }

    /// Make the listed qubits wait for each other.
    pub fn sync(&mut self, qubits: &[usize]) -> Result<&mut Self, Error> {
        self.add(Instruction::Sync {
            qubits: qubits.to_vec(),
        })
    }

    /// Append `instruction`, to run only if `condition` holds. Errors if `instruction` is a `Wait`,
    /// a `Sync` or a `When`, or the condition reads a classical bit that does not exist.
    pub fn when(
        &mut self,
        condition: Condition,
        instruction: Instruction,
    ) -> Result<&mut Self, Error> {
        self.add(Instruction::When {
            condition,
            instruction: Box::new(instruction),
        })
    }

    /// Make every qubit wait for every other.
    pub fn sync_all(&mut self) -> Result<&mut Self, Error> {
        let all: Vec<usize> = (0..self.num_qubits).collect();
        self.sync(&all)
    }

    fn check(&self, instruction: &Instruction) -> Result<(), Error> {
        if let Instruction::When {
            condition,
            instruction: inner,
        } = instruction
        {
            if !matches!(
                **inner,
                Instruction::Gate { .. } | Instruction::Measure { .. } | Instruction::Reset { .. }
            ) {
                return Err(Error::CannotCondition(inner.name()));
            }
            self.check_bits(condition.bits())?;
            return self.check(inner);
        }
        let qubits = instruction.qubits();
        for &q in &qubits {
            if q >= self.num_qubits {
                return Err(Error::QubitOutOfRange {
                    qubit: q,
                    num_qubits: self.num_qubits,
                });
            }
        }
        for (i, q) in qubits.iter().enumerate() {
            if qubits[..i].contains(q) {
                return Err(Error::RepeatedQubit(*q));
            }
        }
        match instruction {
            Instruction::Gate { gate, qubits } => {
                gate.check()?;
                if qubits.len() != gate.qubits() {
                    return Err(Error::WrongQubitCount {
                        expected: gate.qubits(),
                        given: qubits.len(),
                    });
                }
            }
            Instruction::Measure { bit, .. } => self.check_bits([*bit])?,
            Instruction::Wait { seconds, .. } => {
                within("seconds", *seconds, 0.0, f64::MAX)?;
            }
            Instruction::Reset { .. } | Instruction::Sync { .. } | Instruction::When { .. } => {}
        }
        Ok(())
    }

    fn check_bits(&self, bits: impl IntoIterator<Item = usize>) -> Result<(), Error> {
        for bit in bits {
            if bit >= self.num_bits {
                return Err(Error::BitOutOfRange {
                    bit,
                    num_bits: self.num_bits,
                });
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "../../tst/circuit/circuit_tests.rs"]
mod tests;
