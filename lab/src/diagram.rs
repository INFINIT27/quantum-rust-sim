//! A circuit laid out as a diagram: one horizontal wire per qubit and per classical bit, and each
//! instruction a glyph in a column.
//!
//! This is the geometry only, in whole columns and wire numbers, so it is testable without a
//! window. `crate::app` turns it into pixels.
//!
//! # Wires
//!
//! Qubits come first, in their numbering (qubit 0 on top), then the classical bits: wire `q` is
//! qubit `q`, and wire `num_qubits + b` is bit `b`. A measurement draws a line down from its qubit
//! to its bit, and a conditioned instruction draws one from its bits up to its glyph, so the
//! classical wires sit below the quantum ones where those lines can reach them.
//!
//! # Columns
//!
//! Each instruction covers a vertical **span** of wires: from the highest to the lowest wire it
//! touches, including the bit of a measurement and the bits of a condition, because the vertical
//! line joining them crosses every wire in between. It goes in the first column to the right of
//! everything already placed on any wire of its span. Instructions on separate wires therefore
//! share a column, as they run at the same time, and two glyphs never overlap. On each wire the
//! glyphs keep the circuit's order, because a later instruction always lands to the right of an
//! earlier one that shares a wire with it.
//!
//! # Custom gates
//!
//! A call of a custom gate (`c.toffoli(a, b)`) becomes several instructions in the circuit, but it
//! is drawn as one item: a tall box from its highest wire to its lowest, named after the gate,
//! with each of its qubits' wires marked by the parameter it fills. The box is one glyph, so it
//! takes one column, and the step view shows the state before and after the whole gate. The
//! layout's two promises still hold, because the item covers every wire its instructions touch.
//! [`Item::instructions`] says which instructions an item stands for.

use std::f64::consts::PI;
use std::ops::Range;

use quantum_sim::lang::{Compiled, GateCall};
use quantum_sim::{Circuit, Gate, Instruction};

use crate::constants::ANGLE_LABEL_MAX_DENOMINATOR;

/// How one end of a two-qubit gate is drawn.
#[derive(Debug, Clone, PartialEq)]
pub enum Mark {
    /// A filled dot: a control.
    Dot,
    /// `⊕`: the target of a `CNOT`.
    Target,
    /// `×`: one end of a `SWAP`.
    Cross,
    /// A box with a label.
    Labelled(String),
}

/// What an instruction looks like.
#[derive(Debug, Clone, PartialEq)]
pub enum Glyph {
    /// A box with a label on one wire: a one-qubit gate, a reset, a wait.
    Box {
        /// The wire.
        wire: usize,
        /// What the box says.
        label: String,
    },
    /// A two-qubit gate: a mark on each wire, joined by a vertical line.
    Pair {
        /// The first qubit's wire, and its mark.
        first: (usize, Mark),
        /// The second qubit's wire, and its mark.
        second: (usize, Mark),
    },
    /// A measurement: a meter on the qubit's wire, and a line down to the bit's wire.
    Measure {
        /// The qubit's wire.
        qubit: usize,
        /// The bit's wire.
        bit: usize,
    },
    /// A sync: a dashed barrier across the listed wires.
    Barrier {
        /// The wires.
        wires: Vec<usize>,
    },
    /// A call of a custom gate: one box across its qubits' wires.
    Custom {
        /// The gate's name.
        label: String,
        /// Each qubit's wire, with the name of the parameter it fills, in parameter order.
        wires: Vec<(usize, String)>,
    },
}

impl Glyph {
    /// The wires the glyph itself sits on.
    pub fn wires(&self) -> Vec<usize> {
        match self {
            Glyph::Box { wire, .. } => vec![*wire],
            Glyph::Pair { first, second } => vec![first.0, second.0],
            Glyph::Measure { qubit, bit } => vec![*qubit, *bit],
            Glyph::Barrier { wires } => wires.clone(),
            Glyph::Custom { wires, .. } => wires.iter().map(|&(w, _)| w).collect(),
        }
    }
}

/// One instruction, placed.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    /// The column, counting from 0 at the left.
    pub column: usize,
    /// What is drawn.
    pub glyph: Glyph,
    /// For a conditioned instruction, each bit's wire it reads and the value it needs.
    pub condition: Vec<(usize, bool)>,
    /// The instructions of the circuit the item stands for: one, or a custom gate's call.
    pub instructions: Range<usize>,
}

impl Item {
    /// The highest and lowest wire the item covers, the condition's bits included.
    pub fn span(&self) -> (usize, usize) {
        let wires = self
            .glyph
            .wires()
            .into_iter()
            .chain(self.condition.iter().map(|&(wire, _)| wire));
        wires.fold((usize::MAX, 0), |(low, high), w| (low.min(w), high.max(w)))
    }
}

/// A whole circuit, laid out.
#[derive(Debug, Clone, PartialEq)]
pub struct Diagram {
    /// The label of each wire, qubits first, then bits.
    pub wires: Vec<String>,
    /// How many of the wires are qubits; the rest are classical bits.
    pub num_qubits: usize,
    /// Every instruction, in circuit order.
    pub items: Vec<Item>,
    /// How many columns the items use.
    pub columns: usize,
}

impl Diagram {
    /// Lay out a compiled program, with its names and its custom gates' calls.
    pub fn of(compiled: &Compiled) -> Diagram {
        Diagram::new(
            &compiled.circuit,
            &compiled.qubit_names,
            &compiled.bit_names,
            &compiled.gate_calls,
        )
    }

    /// Lay out `circuit`, labelling wires with `qubit_names` and `bit_names` (one per qubit and
    /// per bit; a missing name falls back to `q3` or `c1`), and drawing each of `gate_calls` as
    /// one box. See the module documentation.
    pub fn new(
        circuit: &Circuit,
        qubit_names: &[String],
        bit_names: &[String],
        gate_calls: &[GateCall],
    ) -> Diagram {
        let num_qubits = circuit.num_qubits();
        let bit = |b: usize| num_qubits + b;
        let wires: Vec<String> = (0..num_qubits)
            .map(|q| qubit_names.get(q).cloned().unwrap_or(format!("q{q}")))
            .chain(
                (0..circuit.num_bits())
                    .map(|b| bit_names.get(b).cloned().unwrap_or(format!("c{b}"))),
            )
            .collect();

        let instructions = circuit.instructions();
        let mut next_free = vec![0usize; wires.len()];
        let mut items = Vec::with_capacity(instructions.len());
        let mut calls = gate_calls.iter().peekable();
        let mut i = 0;
        while i < instructions.len() {
            let instruction = &instructions[i];
            // Every instruction of a call carries the same condition, the `when` around the call.
            let condition = instruction
                .condition()
                .map(|c| c.terms().iter().map(|&(b, v)| (bit(b), v)).collect())
                .unwrap_or_default();
            let call =
                calls.next_if(|call| call.instructions.start == i && !call.instructions.is_empty());
            let (glyph, range) = match call {
                Some(call) => (
                    Glyph::Custom {
                        label: call.name.clone(),
                        wires: call.qubits.clone(),
                    },
                    call.instructions.clone(),
                ),
                None => match instruction_glyph(instruction, bit) {
                    Some(glyph) => (glyph, i..i + 1),
                    None => {
                        i += 1;
                        continue;
                    }
                },
            };
            i = range.end;
            let mut item = Item {
                column: 0,
                glyph,
                condition,
                instructions: range,
            };
            let (low, high) = item.span();
            item.column = next_free[low..=high].iter().copied().max().unwrap_or(0);
            for slot in &mut next_free[low..=high] {
                *slot = item.column + 1;
            }
            items.push(item);
        }
        let columns = next_free.iter().copied().max().unwrap_or(0);
        Diagram {
            wires,
            num_qubits,
            items,
            columns,
        }
    }
}

/// The glyph of one instruction, with `bit` turning a bit's number into its wire; `None` for
/// what is never drawn.
fn instruction_glyph(instruction: &Instruction, bit: impl Fn(usize) -> usize) -> Option<Glyph> {
    Some(match instruction.action() {
        Instruction::Gate { gate, qubits } => gate_glyph(gate, qubits),
        Instruction::Measure { qubit, bit: b } => Glyph::Measure {
            qubit: *qubit,
            bit: bit(*b),
        },
        Instruction::Reset { qubit } => Glyph::Box {
            wire: *qubit,
            label: "|0⟩".to_string(),
        },
        Instruction::Wait { qubit, seconds } => Glyph::Box {
            wire: *qubit,
            label: format!("wait {}", seconds_label(*seconds)),
        },
        Instruction::Sync { qubits } => Glyph::Barrier {
            wires: qubits.clone(),
        },
        // A circuit rejects a `When` inside a `When`, so `action` never returns one.
        Instruction::When { .. } => return None,
    })
}

/// The glyph of `gate` on `qubits`.
fn gate_glyph(gate: &Gate, qubits: &[usize]) -> Glyph {
    let pair = |a: Mark, b: Mark| Glyph::Pair {
        first: (qubits[0], a),
        second: (qubits[1], b),
    };
    match gate {
        Gate::Cnot => pair(Mark::Dot, Mark::Target),
        Gate::Cz => pair(Mark::Dot, Mark::Dot),
        Gate::Swap => pair(Mark::Cross, Mark::Cross),
        Gate::ControlledPhase(angle) => pair(
            Mark::Dot,
            Mark::Labelled(format!("P({})", angle_label(*angle))),
        ),
        Gate::Unitary2(_) => pair(
            Mark::Labelled("U".to_string()),
            Mark::Labelled("U".to_string()),
        ),
        one => Glyph::Box {
            wire: qubits[0],
            label: gate_label(one),
        },
    }
}

/// The label of a one-qubit gate's box.
pub fn gate_label(gate: &Gate) -> String {
    match gate {
        Gate::Idle => "I".to_string(),
        Gate::X => "X".to_string(),
        Gate::Y => "Y".to_string(),
        Gate::Z => "Z".to_string(),
        Gate::H => "H".to_string(),
        Gate::S => "S".to_string(),
        Gate::SInverse => "S†".to_string(),
        Gate::T => "T".to_string(),
        Gate::TInverse => "T†".to_string(),
        Gate::Phase(a) => format!("P({})", angle_label(*a)),
        Gate::Rx(a) => format!("Rx({})", angle_label(*a)),
        Gate::Ry(a) => format!("Ry({})", angle_label(*a)),
        Gate::Rz(a) => format!("Rz({})", angle_label(*a)),
        Gate::Rotation { angle, .. } => format!("R({})", angle_label(*angle)),
        _ => "U".to_string(),
    }
}

/// An angle as a fraction of π when it is one with a small denominator (`π/2`, `-3π/4`, `2π/3`),
/// else in radians to three decimals.
pub fn angle_label(radians: f64) -> String {
    // How close the angle must be to a fraction to be written as one. Not tunable: it only absorbs
    // the rounding of an angle written as a fraction (`2pi/3` is 2π/3 to within 1e-15), and is
    // far coarser than that and far finer than any two distinct fractions of small denominator.
    const MATCH_TOLERANCE: f64 = 1e-9; // ALGORITHM CONSTANT: rounding of a written fraction
    if radians == 0.0 {
        return "0".to_string();
    }
    let turns = radians / PI;
    for denominator in 1..=ANGLE_LABEL_MAX_DENOMINATOR {
        let numerator = (turns * denominator as f64).round();
        if (turns * denominator as f64 - numerator).abs() < MATCH_TOLERANCE {
            let n = numerator as i64;
            let top = match n {
                1 => "π".to_string(),
                -1 => "-π".to_string(),
                n => format!("{n}π"),
            };
            return if denominator == 1 {
                top
            } else {
                format!("{top}/{denominator}")
            };
        }
    }
    format!("{radians:.3}")
}

/// A duration with the largest unit that keeps it at least 1: `200 ns`, `1.5 µs`, `2 ms`, `3 s`.
pub fn seconds_label(seconds: f64) -> String {
    let (value, unit) = if seconds == 0.0 || seconds >= 1.0 {
        (seconds, "s")
    } else if seconds >= 1e-3 {
        (seconds * 1e3, "ms")
    } else if seconds >= 1e-6 {
        (seconds * 1e6, "µs")
    } else {
        (seconds * 1e9, "ns")
    };
    // Up to three significant decimals, without trailing zeros.
    let text = format!("{value:.3}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    format!("{text} {unit}")
}

#[cfg(test)]
#[path = "../tst/diagram_tests.rs"]
mod tests;
