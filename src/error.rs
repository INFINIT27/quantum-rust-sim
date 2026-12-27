//! The crate's error type.
//!
//! One enum for the whole crate: running a circuit can fail in any layer (a qubit out of range, a
//! noise parameter outside its physical range, a device without a duration for a gate, a state too
//! large to hold), and a caller wants to handle all of them in one `match`.

use std::fmt;

/// What went wrong, carrying the values that made it wrong.
#[derive(Clone, Debug, PartialEq)]
pub enum Error {
    /// A qubit index at or above the number of qubits.
    QubitOutOfRange {
        /// The index given.
        qubit: usize,
        /// How many qubits there are.
        num_qubits: usize,
    },
    /// A classical bit index at or above the number of classical bits.
    BitOutOfRange {
        /// The index given.
        bit: usize,
        /// How many classical bits there are.
        num_bits: usize,
    },
    /// The same qubit given twice to one operation.
    RepeatedQubit(usize),
    /// An operation given the wrong number of qubits.
    WrongQubitCount {
        /// How many it acts on.
        expected: usize,
        /// How many were given.
        given: usize,
    },
    /// A matrix of the wrong size.
    WrongSize {
        /// The side length required.
        expected: usize,
        /// The side length given.
        given: usize,
    },
    /// A value that must be finite was `NaN` or infinite.
    NotFinite(&'static str),
    /// A value outside its allowed range.
    OutOfRange {
        /// What the value is.
        name: &'static str,
        /// The value given.
        value: f64,
        /// The smallest allowed.
        min: f64,
        /// The largest allowed.
        max: f64,
    },
    /// A matrix that must be unitary is not, within `UNITARY_TOLERANCE`.
    NotUnitary,
    /// Kraus operators that do not preserve probability: `Σ K†K ≠ I` within `KRAUS_TOLERANCE`.
    NotProbabilityPreserving,
    /// Probabilities that do not add up to one, within `PROBABILITY_TOLERANCE`.
    ProbabilitiesDoNotSumToOne(f64),
    /// The device has no duration for a gate the circuit uses.
    NoGateDuration(&'static str),
    /// A two-qubit gate on qubits the device does not connect.
    NotConnected(usize, usize),
    /// A gate the device's native gates cannot make, named.
    CannotSynthesize(&'static str),
    /// An instruction with no unitary (a measurement, reset, wait or condition), named, where only
    /// gates are allowed.
    NotAGate(&'static str),
    /// No frequency plan for a chip avoids every collision with every `ZZ` within budget.
    NoFrequencyPlan {
        /// The smallest largest `ZZ`, in hertz, of a plan with no collision; infinite if every
        /// plan has one.
        smallest_zz_hz: f64,
    },
    /// More qubits than an engine can hold.
    TooManyQubits {
        /// How many were asked for.
        requested: usize,
        /// The engine's limit.
        limit: usize,
    },
    /// More classical bits than an engine can report on.
    TooManyBits {
        /// How many the program has.
        requested: usize,
        /// The engine's limit.
        limit: usize,
    },
    /// So many measurement histories that the exact engine would exceed its memory budget.
    TooManyHistories(usize),
    /// A run asked for no shots.
    NoShots,
    /// An instruction that cannot be conditioned on classical bits (a `wait`, a `sync`, or a
    /// `when` inside a `when`), named.
    CannotCondition(&'static str),
    /// A program's text is wrong at a place: a syntax error, an unknown name, or an instruction
    /// the circuit rejects.
    Program {
        /// The line, counting from 1.
        line: usize,
        /// The column, counting characters from 1.
        column: usize,
        /// What is wrong.
        message: String,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::QubitOutOfRange { qubit, num_qubits } => {
                write!(f, "qubit {qubit} does not exist; there are {num_qubits}")
            }
            Error::BitOutOfRange { bit, num_bits } => {
                write!(
                    f,
                    "classical bit {bit} does not exist; there are {num_bits}"
                )
            }
            Error::RepeatedQubit(q) => write!(f, "qubit {q} is given twice to one operation"),
            Error::WrongQubitCount { expected, given } => {
                write!(f, "the operation acts on {expected} qubits, not {given}")
            }
            Error::WrongSize { expected, given } => {
                write!(
                    f,
                    "the matrix must be {expected}×{expected}, not {given}×{given}"
                )
            }
            Error::NotFinite(name) => write!(f, "`{name}` must be a finite number"),
            Error::OutOfRange {
                name,
                value,
                min,
                max,
            } => write!(f, "`{name}` is {value}; it must be between {min} and {max}"),
            Error::NotUnitary => write!(f, "the matrix is not unitary"),
            Error::NotProbabilityPreserving => {
                write!(
                    f,
                    "the Kraus operators do not preserve probability (Σ K†K ≠ I)"
                )
            }
            Error::ProbabilitiesDoNotSumToOne(sum) => {
                write!(f, "the probabilities add up to {sum}, not 1")
            }
            Error::NoGateDuration(gate) => {
                write!(f, "the device gives no duration for the `{gate}` gate")
            }
            Error::NotConnected(a, b) => write!(f, "qubits {a} and {b} are not connected"),
            Error::CannotSynthesize(gate) => {
                write!(f, "the device's native gates cannot make the `{gate}` gate")
            }
            Error::NotAGate(name) => {
                write!(
                    f,
                    "a `{name}` has no unitary; only a circuit of gates has one"
                )
            }
            Error::NoFrequencyPlan { smallest_zz_hz } => {
                if smallest_zz_hz.is_finite() {
                    write!(
                        f,
                        "no frequency plan keeps every ZZ shift within budget; the best has {} kHz",
                        smallest_zz_hz / 1e3
                    )
                } else {
                    write!(f, "no frequency plan in the band avoids every collision")
                }
            }
            Error::TooManyQubits { requested, limit } => {
                write!(
                    f,
                    "{requested} qubits is more than this engine's limit of {limit}"
                )
            }
            Error::TooManyBits { requested, limit } => {
                write!(
                    f,
                    "{requested} classical bits is more than this engine's limit of {limit}"
                )
            }
            Error::TooManyHistories(limit) => write!(
                f,
                "the measurements create more than {limit} histories for the exact engine"
            ),
            Error::NoShots => write!(f, "a run needs at least one shot"),
            Error::CannotCondition(name) => {
                write!(f, "a `{name}` cannot be conditioned on classical bits")
            }
            Error::Program {
                line,
                column,
                message,
            } => write!(f, "line {line}, column {column}: {message}"),
        }
    }
}

impl std::error::Error for Error {}

/// `value` if it is finite, else an error naming it.
pub(crate) fn finite(name: &'static str, value: f64) -> Result<f64, Error> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(Error::NotFinite(name))
    }
}

/// `value` if it is finite and within `[min, max]`, else an error naming it.
pub(crate) fn within(name: &'static str, value: f64, min: f64, max: f64) -> Result<f64, Error> {
    finite(name, value)?;
    if value < min || value > max {
        return Err(Error::OutOfRange {
            name,
            value,
            min,
            max,
        });
    }
    Ok(value)
}

/// `value` if it is positive, possibly infinite (a time of "never"), else an error naming it.
pub(crate) fn positive(name: &'static str, value: f64) -> Result<f64, Error> {
    if value.is_nan() || value <= 0.0 {
        return Err(Error::OutOfRange {
            name,
            value,
            min: 0.0,
            max: f64::INFINITY,
        });
    }
    Ok(value)
}
