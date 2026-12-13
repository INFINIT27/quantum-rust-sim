//! The language's limits.

/// How many instructions and loop turns one program may write out before the compiler stops.
///
/// **Why it exists:** loops and custom gates are written out in full (`compiler.rs`), so a short
/// text can stand for a huge circuit: `for i in 0..1e9 { … }`, or ten gates each calling the one
/// before it twice, which writes out the first `2¹⁰` times. The lab compiles on every keystroke,
/// so a half-typed bound must give an error at once, not a frozen window. A loop turn counts even
/// when its body writes nothing, so an empty loop of a billion turns stops too.
///
/// **Why this value:** the engines simulate up to 30 qubits, and a circuit that keeps every one of
/// them busy for a thousand layers is 30 000 instructions. 100 000 leaves room above that, and
/// writing out 100 000 instructions takes milliseconds.
///
/// **Used by:** `Compiler::step`, called for every instruction written and every loop turn.
///
/// **If it changes:** larger lets a mistyped bound stall the lab for longer before it is
/// reported; smaller than a few thousand rejects real programs, such as a QFT on 30 qubits.
pub const MAX_EXPANSION_STEPS: usize = 100_000;

/// The most qubits a device file may describe.
///
/// **Why it exists:** a qubit block can name a range (`qubit 0..5 { … }`), and a mistyped bound
/// (`0..5000000`) would otherwise build millions of qubit descriptions before anything else
/// is checked. A clear error at the range is better.
///
/// **Why this value:** the engines run at most 30 qubits (31 on the GPU), but a device file may
/// describe a whole chip of which a program uses the first few, and published chips reach a few
/// hundred qubits. 1024 holds any of them and costs nothing to check.
///
/// **Used by:** `device_file.rs`, for every qubit index and range.
///
/// **If it changes:** smaller rejects the description of a large real chip; larger only delays
/// the error for a mistyped range.
pub const MAX_DEVICE_QUBITS: usize = 1024;
