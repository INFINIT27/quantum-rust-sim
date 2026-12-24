//! A calculator built from quantum circuits: type `13 × 7`, and the lab writes a program that
//! multiplies 13 by 7 with the language's library, runs it, and reads the product back out of the
//! measured bits.
//!
//! # Why a quantum computer can do ordinary arithmetic
//!
//! Every classical computation can be made of reversible steps, and the library's adders,
//! multiplier and divider are such steps. Each keeps its inputs and writes its answer into a
//! register of its own, because a quantum gate cannot forget anything (see `arithmetic.qsim`). When
//! the inputs are plain numbers rather than superpositions, every step takes one basis state to
//! another, so the answer comes out with certainty: on the ideal device, every shot reads the same
//! bits. On the noisy chip it does not, and the share of shots that still read the right answer
//! shows what the circuit's size costs.
//!
//! There is no speed-up in this. A classical computer does the same sum in one instruction; the
//! circuit takes hundreds of gates. What is gained is a view of what each operation costs on a
//! quantum computer, and these circuits are the pieces from which oracles (inside Grover's search,
//! say) are built, where the inputs are superpositions.
//!
//! # How big each register must be
//!
//! A register of `n` qubits holds `0` to `2ⁿ − 1`, and the library's gates work mod `2^len`, so
//! each answer register is made just long enough that nothing wraps. Write `bits(x)` for the
//! number of binary digits of `x` (at least 1, for `0`).
//!
//! - **`a + b`:** `a + b < 2·2^max = 2^(max + 1)`, with `max = max(bits(a), bits(b))`, so the sum
//!   register has `max + 1` qubits. It starts as `b`, and `add` adds `a` into it.
//! - **`a − b`:** `|a − b| < 2^max`, so `max + 1` qubits hold it with a sign: a register of `m`
//!   qubits counts mod `2^m`, and a value `v ≥ 2^(m−1)` is read as `v − 2^m`, the negative number
//!   it equals mod `2^m` (two's complement). It starts as `a`, and `sub` takes `b` away.
//! - **`a × b`:** `a < 2^bits(a)` and `b < 2^bits(b)`, so `a·b < 2^(bits(a) + bits(b))`: the
//!   product register has `bits(a) + bits(b)` qubits.
//! - **`a / b`:** `divide` needs `len(r) = len(d) + len(q)` and the quotient to fit,
//!   `a < b·2^len(q)`. With `b ≥ 2^(bits(b)−1)` and `a < 2^bits(a)`, `len(q) = bits(a) − bits(b) + 1`
//!   is enough: `b·2^len(q) ≥ 2^(bits(b)−1)·2^(bits(a)−bits(b)+1) = 2^bits(a) > a`. When `b` has
//!   more digits than `a`, the quotient is 0, and one qubit is enough. The remainder is left in
//!   `r`, of `bits(b) + len(q)` qubits.
//! - **`a < b`, `a > b`, `a = b`:** the comparisons need `a` and `b` of the same length, `max`
//!   qubits each, a helper and one answer qubit.

use std::fmt;

use quantum_sim::circuit::Instruction;
use quantum_sim::engine::Outcomes;
use quantum_sim::lang::compile;

use crate::constants::CALCULATOR_MAX_QUBITS;
use crate::lab::registers;

/// What the calculator can do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    /// `a + b`, with `arithmetic.add`.
    Add,
    /// `a − b`, with `arithmetic.sub`; may be negative.
    Subtract,
    /// `a × b`, with `arithmetic.mul`.
    Multiply,
    /// `a / b`, quotient and remainder, with `arithmetic.divide`.
    Divide,
    /// `a < b`, with `arithmetic.less`.
    Less,
    /// `a > b`, which is `b < a`.
    Greater,
    /// `a = b`, with `arithmetic.equal`.
    Equal,
}

impl Operation {
    /// The sign the calculator shows.
    pub fn symbol(self) -> &'static str {
        match self {
            Self::Add => "+",
            Self::Subtract => "−",
            Self::Multiply => "×",
            Self::Divide => "/",
            Self::Less => "<",
            Self::Greater => ">",
            Self::Equal => "=",
        }
    }

    /// The operation a typed sign stands for, with the signs a keyboard has (`-`, `*`, `x`).
    fn from_sign(sign: char) -> Option<Self> {
        Some(match sign {
            '+' => Self::Add,
            '-' | '−' => Self::Subtract,
            '*' | '×' | 'x' | 'X' => Self::Multiply,
            '/' | '÷' => Self::Divide,
            '<' => Self::Less,
            '>' => Self::Greater,
            '=' => Self::Equal,
            _ => return None,
        })
    }
}

/// An answer, worked out classically or read from a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// A sum, difference or product.
    Number(i64),
    /// A quotient and its remainder.
    Division {
        /// `⌊a/b⌋`.
        quotient: u64,
        /// `a mod b`.
        remainder: u64,
    },
    /// The answer to a comparison.
    Truth(bool),
}

impl fmt::Display for Answer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Answer::Number(n) if *n < 0 => write!(f, "−{}", n.unsigned_abs()),
            Answer::Number(n) => write!(f, "{n}"),
            Answer::Division {
                quotient,
                remainder,
            } => write!(f, "{quotient} remainder {remainder}"),
            Answer::Truth(true) => write!(f, "true"),
            Answer::Truth(false) => write!(f, "false"),
        }
    }
}

/// A sum to work out: two whole numbers and an operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Calculation {
    /// The left number.
    pub a: u64,
    /// The operation.
    pub operation: Operation,
    /// The right number.
    pub b: u64,
}

/// What a circuit costs, counted in its compiled form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cost {
    /// Qubits.
    pub qubits: usize,
    /// Instructions after every loop and gate is written out.
    pub instructions: usize,
    /// Of those, gates on two qubits: the expensive and error-prone ones on a chip.
    pub two_qubit_gates: usize,
}

/// The number of binary digits of `x`, at least 1 (for `0`).
pub fn bits(x: u64) -> usize {
    (u64::BITS - x.leading_zeros()).max(1) as usize
}

/// How to write a sum, said when one cannot be read.
const HOW_TO_WRITE: &str =
    "Write two whole numbers with one of + − × / < > = between them, such as `13 × 7`.";

/// Read a sum such as `13 × 7`, `100/9` or `3 < 5`, and check that its circuit is small enough
/// to simulate.
pub fn parse(text: &str) -> Result<Calculation, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err(HOW_TO_WRITE.to_string());
    }
    // The first sign after the first character, so that a leading `-` is read as a sign of the
    // number (and refused below) rather than as the operation.
    let (at, sign) = text
        .char_indices()
        .skip(1)
        .find(|&(_, c)| Operation::from_sign(c).is_some())
        .ok_or_else(|| HOW_TO_WRITE.to_string())?;
    let operation = Operation::from_sign(sign).expect("found as a sign");
    let mut right = &text[at + sign.len_utf8()..];
    if operation == Operation::Equal {
        right = right.strip_prefix('=').unwrap_or(right);
    }
    let number = |part: &str| -> Result<u64, String> {
        let part = part.trim();
        part.parse::<u64>().map_err(|_| {
            if part.starts_with(['-', '−']) {
                "The calculator takes whole numbers from 0 up; a negative answer comes from \
                 subtracting, such as `3 − 5`."
                    .to_string()
            } else if part.is_empty() {
                HOW_TO_WRITE.to_string()
            } else {
                format!("`{part}` is not a whole number. {HOW_TO_WRITE}")
            }
        })
    };
    let calculation = Calculation {
        a: number(&text[..at])?,
        operation,
        b: number(right)?,
    };
    if operation == Operation::Divide && calculation.b == 0 {
        return Err("Dividing by 0 has no answer.".to_string());
    }
    let qubits = calculation.qubits();
    if qubits > CALCULATOR_MAX_QUBITS {
        return Err(format!(
            "{calculation} needs {qubits} qubits; the calculator simulates at most \
             {CALCULATOR_MAX_QUBITS}, since every qubit more doubles the time a run takes. Try \
             smaller numbers."
        ));
    }
    Ok(calculation)
}

impl fmt::Display for Calculation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {} {}", self.a, self.operation.symbol(), self.b)
    }
}

impl Calculation {
    /// The answer, worked out classically: what the circuit should give.
    pub fn expected(&self) -> Answer {
        let (a, b) = (self.a, self.b);
        match self.operation {
            Operation::Add => Answer::Number((a + b) as i64),
            Operation::Subtract => Answer::Number(a as i64 - b as i64),
            Operation::Multiply => Answer::Number((a * b) as i64),
            Operation::Divide => Answer::Division {
                quotient: a / b,
                remainder: a % b,
            },
            Operation::Less => Answer::Truth(a < b),
            Operation::Greater => Answer::Truth(a > b),
            Operation::Equal => Answer::Truth(a == b),
        }
    }

    /// Each register the program declares, with its length, in the order declared (see the
    /// module documentation for why each is as long as it is).
    pub fn registers(&self) -> Vec<(&'static str, usize)> {
        let (la, lb) = (bits(self.a), bits(self.b));
        let wide = la.max(lb);
        match self.operation {
            Operation::Add => vec![("a", la), ("s", wide + 1)],
            Operation::Subtract => vec![("b", lb), ("s", wide + 1)],
            Operation::Multiply => vec![("a", la), ("b", lb), ("p", la + lb)],
            Operation::Divide => {
                let lq = (la + 1).saturating_sub(lb).max(1);
                vec![("r", lb + lq), ("d", lb), ("q", lq)]
            }
            Operation::Less | Operation::Greater | Operation::Equal => {
                vec![("a", wide), ("b", wide), ("c", 1), ("t", 1)]
            }
        }
    }

    /// The qubits the program uses.
    pub fn qubits(&self) -> usize {
        self.registers().iter().map(|&(_, n)| n).sum()
    }

    /// The program that works the sum out, with `##` lines saying what it is.
    pub fn program(&self) -> String {
        let (a, b) = (self.a, self.b);
        let registers = self.registers();
        let declare: Vec<String> = registers
            .iter()
            // The comparisons' helper and answer are single qubits, as `less` and `equal` take them.
            .map(|(name, n)| match *name {
                "c" | "t" => name.to_string(),
                _ => format!("{name}[{n}]"),
            })
            .collect();
        let length = |name: &str| {
            registers
                .iter()
                .find(|(r, _)| *r == name)
                .map_or(0, |&(_, n)| n)
        };
        let s = length("s");
        let (gates, how, body, read) = match self.operation {
            Operation::Add => (
                "set, arithmetic.add",
                format!(
                    "{a} is written into a, and {b} into s, of {s} qubits, so that the sum fits. \
                     add then adds a into s, held in phases while it adds, so no carries are \
                     needed."
                ),
                format!("a.set({a})\ns.set({b})\na.add(s)"),
                vec![("sum", "s")],
            ),
            Operation::Subtract => (
                "set, arithmetic.sub",
                format!(
                    "{a} is written into s, of {s} qubits, and {b} into b; sub takes b away from \
                     s. s counts mod 2^{s}, so a value of 2^{} or more is read as negative: that \
                     value minus 2^{s}, the same number mod 2^{s} (two's complement).",
                    s - 1
                ),
                format!("s.set({a})\nb.set({b})\nb.sub(s)"),
                vec![("difference", "s")],
            ),
            Operation::Multiply => (
                "set, arithmetic.mul",
                format!(
                    "{a} is written into a and {b} into b. mul adds a·b into p, of {} qubits at \
                     0, enough for any product of numbers this long: shift-and-add in phases, \
                     adding b shifted up to each place where a has a 1.",
                    length("p")
                ),
                format!("a.set({a})\nb.set({b})\na.mul(b, p)"),
                vec![("product", "p")],
            ),
            Operation::Divide => (
                "set, arithmetic.divide",
                format!(
                    "{a} is written into r, of {} qubits, and {b} into d. divide leaves the \
                     remainder in r and writes the quotient into q, of {} qubits, by long \
                     division in binary: at each place, take d away, and put it back if that went \
                     below zero.",
                    length("r"),
                    length("q")
                ),
                format!("r.set({a})\nd.set({b})\nr.divide(d, q)"),
                vec![("quotient", "q"), ("remainder", "r")],
            ),
            Operation::Less | Operation::Greater | Operation::Equal => {
                let (gate, call) = match self.operation {
                    Operation::Less => ("less", "a.less(b, c, t)"),
                    Operation::Greater => ("less", "b.less(a, c, t)"),
                    _ => ("equal", "a.equal(b, c, t)"),
                };
                (
                    if gate == "less" {
                        "set, arithmetic.less"
                    } else {
                        "set, arithmetic.equal"
                    },
                    format!(
                        "{a} is written into a and {b} into b. t starts at 0 and is flipped when \
                         the answer is true, read from the carry of an addition; the helper c \
                         ends at 0 again. It reads 1 for true."
                    ),
                    format!("a.set({a})\nb.set({b})\n{call}"),
                    vec![("answer", "t")],
                )
            }
        };
        let expected = self.expected();
        let bits_line: Vec<String> = read
            .iter()
            .map(|(bit, qubit)| match *qubit {
                "t" => bit.to_string(),
                _ => format!("{bit}[{}]", length(qubit)),
            })
            .collect();
        let measure: Vec<String> = read
            .iter()
            .map(|(bit, qubit)| format!("{qubit} => {bit}"))
            .collect();
        let certain = "The inputs are plain numbers, not superpositions, so every gate takes one \
                       basis state to another and the answer is certain: on the ideal device \
                       every shot reads the same bits. Each register is just long enough that \
                       nothing wraps.";
        format!(
            "## Calculator: {self}, worked out by a quantum circuit, on {} qubits.\n\
             ## Ideal: {} every time. On the chip, some shots read another answer.\n\
             #\n\
             # Written by the lab's calculator. {}\n\
             #\n\
             # {}\n\n\
             use arithmetic.{gates}\n\n\
             qubit {}\n\
             bit {}\n\n\
             {body}\n\
             {}\n",
            self.qubits(),
            describe(&read, expected),
            wrap(&how, "Written by the lab's calculator. ".len()),
            wrap(certain, 0),
            declare.join(", "),
            bits_line.join(", "),
            measure.join("\n"),
        )
    }

    /// The sum with `answer` as its result, as a sentence: `13 × 7 = 91`, or `5 < 12 is true`.
    pub fn says(&self, answer: Answer) -> String {
        match answer {
            Answer::Truth(_) => format!("{self} is {answer}"),
            _ => format!("{self} = {answer}"),
        }
    }

    /// What the program costs once compiled.
    pub fn cost(&self) -> Result<Cost, String> {
        let compiled = compile(&self.program()).map_err(|e| e.to_string())?;
        let instructions = compiled.circuit.instructions();
        Ok(Cost {
            qubits: compiled.circuit.num_qubits(),
            instructions: instructions.len(),
            two_qubit_gates: instructions
                .iter()
                .filter(|i| matches!(i, Instruction::Gate { qubits, .. } if qubits.len() == 2))
                .count(),
        })
    }

    /// The answer an outcome holds, its bits named `bit_names` (as compiled), or `None` if the
    /// outcome does not have the answer's registers (it came from another program).
    pub fn read(&self, outcome: u64, bit_names: &[String]) -> Option<Answer> {
        let groups = registers(bit_names);
        let value = |name: &str| -> Option<(u64, usize)> {
            let (_, bits) = groups.iter().find(|(r, _)| r == name)?;
            let value = bits
                .iter()
                .filter(|&&(place, _)| (outcome >> place) & 1 == 1)
                .map(|&(_, power)| 1u64 << power)
                .sum();
            Some((value, bits.len()))
        };
        Some(match self.operation {
            Operation::Add => Answer::Number(value("sum")?.0 as i64),
            Operation::Multiply => Answer::Number(value("product")?.0 as i64),
            Operation::Subtract => {
                let (v, m) = value("difference")?;
                let signed = if v >= 1 << (m - 1) {
                    v as i64 - (1i64 << m)
                } else {
                    v as i64
                };
                Answer::Number(signed)
            }
            Operation::Divide => Answer::Division {
                quotient: value("quotient")?.0,
                remainder: value("remainder")?.0,
            },
            Operation::Less | Operation::Greater | Operation::Equal => {
                Answer::Truth(value("answer")?.0 == 1)
            }
        })
    }

    /// Every answer a run's outcomes hold, with how often it came up, most frequent first.
    /// Outcomes that read the same answer are counted together.
    pub fn answers(&self, outcomes: &Outcomes, bit_names: &[String]) -> Vec<(Answer, f64)> {
        let mut found: Vec<(Answer, f64)> = Vec::new();
        for (&outcome, &p) in &outcomes.probabilities {
            let Some(answer) = self.read(outcome, bit_names) else {
                continue;
            };
            match found.iter_mut().find(|(a, _)| *a == answer) {
                Some((_, total)) => *total += p,
                None => found.push((answer, p)),
            }
        }
        found.sort_by(|x, y| y.1.total_cmp(&x.1));
        found
    }
}

/// The ideal reading, in the words of the bit registers that hold it.
fn describe(read: &[(&str, &str)], expected: Answer) -> String {
    match (expected, read) {
        (
            Answer::Division {
                quotient,
                remainder,
            },
            _,
        ) => format!("quotient = {quotient}, remainder = {remainder}"),
        (Answer::Truth(t), [(bit, _)]) => format!("{bit} = {}", u8::from(t)),
        (Answer::Number(n), [(bit, _)]) if n < 0 => {
            format!("{bit} reads as {}", Answer::Number(n))
        }
        (answer, [(bit, _)]) => format!("{bit} = {answer}"),
        (answer, _) => answer.to_string(),
    }
}

/// `text` broken into comment lines of the width the examples use, its first line starting
/// `first` characters into the line.
fn wrap(text: &str, first: usize) -> String {
    let mut lines: Vec<String> = vec![String::new()];
    let mut taken = first;
    for word in text.split_whitespace() {
        let line = lines.last_mut().expect("never empty");
        // "# " and the text, within 100 columns, as in every program of the lab.
        if !line.is_empty() && taken + line.chars().count() + 1 + word.chars().count() > 98 {
            lines.push(word.to_string());
            taken = 0;
        } else {
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
    }
    lines.join("\n# ")
}

#[cfg(test)]
#[path = "../tst/calculator_tests.rs"]
mod tests;
