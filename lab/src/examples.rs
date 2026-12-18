//! The example programs the lab offers, one file each in `examples/`.
//!
//! Each is a short program in the `quantum-sim` language with comments saying what it shows and
//! what result to expect, ideal and on the chip. They are compiled into the binary
//! (`include_str!`), so the lab needs no files at run time. A test compiles every one.

/// An example program.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Example {
    /// Two entangled qubits that always agree.
    Bell,
    /// Moving a qubit's state with an entangled pair and two classical bits.
    Teleport,
    /// Measure and flip back: feedback acting on a possibly misread bit.
    ActiveReset,
    /// Five qubits entangled together.
    Ghz,
    /// Loss of phase over time.
    Ramsey,
    /// A hidden string found in one query.
    BernsteinVazirani,
    /// Adding two numbers, one in superposition, column by column with carries.
    AdderCarries,
    /// Adding two numbers, one in superposition, as turns of phase, with no carries.
    AdderPhases,
    /// Subtracting through the complement: flip, add, flip back.
    Subtract,
    /// Multiplying two numbers, one in superposition: shift-and-add, in phases.
    Multiply,
    /// Long division: quotient and remainder of a superposition of two dividends.
    Divide,
    /// AND, OR and XOR on every pair of input bits at once: a whole truth table.
    LogicGates,
    /// Is a less than b, and equal to it, for every a at once.
    Compare,
    /// Grover's search: one marked item among 16, found in three queries.
    Grover,
    /// Shor's algorithm: 15 factored, by finding the period of 7^x mod 15.
    Shor15,
}

impl Example {
    /// Every example, in the order the lab lists them.
    pub const ALL: [Self; 15] = [
        Self::Bell,
        Self::Teleport,
        Self::ActiveReset,
        Self::Ghz,
        Self::Ramsey,
        Self::BernsteinVazirani,
        Self::AdderCarries,
        Self::AdderPhases,
        Self::Subtract,
        Self::Multiply,
        Self::Divide,
        Self::LogicGates,
        Self::Compare,
        Self::Grover,
        Self::Shor15,
    ];

    /// The example's name in the lab.
    pub fn name(self) -> &'static str {
        match self {
            Self::Bell => "Bell pair",
            Self::Teleport => "Teleportation",
            Self::ActiveReset => "Active reset",
            Self::Ghz => "GHZ state (5 qubits)",
            Self::Ramsey => "Ramsey (dephasing)",
            Self::BernsteinVazirani => "Bernstein–Vazirani",
            Self::AdderCarries => "Adding with carries",
            Self::AdderPhases => "Adding in phases",
            Self::Subtract => "Subtracting",
            Self::Multiply => "Multiplying",
            Self::Divide => "Dividing",
            Self::LogicGates => "Logic gates",
            Self::Compare => "Comparing numbers",
            Self::Grover => "Grover: search among 16",
            Self::Shor15 => "Shor: factoring 15",
        }
    }

    /// The program text.
    pub fn source(self) -> &'static str {
        match self {
            Self::Bell => include_str!("examples/bell.qsim"),
            Self::Teleport => include_str!("examples/teleport.qsim"),
            Self::ActiveReset => include_str!("examples/active_reset.qsim"),
            Self::Ghz => include_str!("examples/ghz.qsim"),
            Self::Ramsey => include_str!("examples/ramsey.qsim"),
            Self::BernsteinVazirani => include_str!("examples/bernstein_vazirani.qsim"),
            Self::AdderCarries => include_str!("examples/adder_carries.qsim"),
            Self::AdderPhases => include_str!("examples/adder_phases.qsim"),
            Self::Subtract => include_str!("examples/subtract.qsim"),
            Self::Multiply => include_str!("examples/multiply.qsim"),
            Self::Divide => include_str!("examples/divide.qsim"),
            Self::LogicGates => include_str!("examples/logic_gates.qsim"),
            Self::Compare => include_str!("examples/compare.qsim"),
            Self::Grover => include_str!("examples/grover.qsim"),
            Self::Shor15 => include_str!("examples/shor15.qsim"),
        }
    }
}

#[cfg(test)]
#[path = "../tst/examples_tests.rs"]
mod tests;
