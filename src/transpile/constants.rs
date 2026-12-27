//! The back-end's tunable values.

/// The most qubits whose whole unitary [`crate::transpile::circuit_unitary`] will build.
///
/// **Why this value:** the unitary of `n` qubits is a `2ⁿ × 2ⁿ` matrix of 16-byte entries, built
/// by running the circuit once per column: 10 qubits is 16 MiB and a million entries per gate,
/// a second or so for the circuits the tests check. Equivalence is a check on small circuits;
/// the engines run the large ones.
///
/// **Used by:** `circuit_unitary`, so the equivalence checks and their tests.
///
/// **If it changes:** each extra qubit multiplies memory by four and time by four per gate.
pub const MAX_UNITARY_QUBITS: usize = 10;

/// The smallest rotation angle, in radians, that synthesis writes out; a smaller one (after
/// wrapping into `(−π, π]`) is dropped as doing nothing.
///
/// **Why this value:** the Euler angles of a gate come out of `atan2` and `arg` with rounding of
/// about `1e-15`; a gate that should be the identity then gives angles of that size, and writing
/// them out would put a useless gate, with its time and error, on the chip. `1e-12` is far above
/// that rounding and far below any angle a program means.
///
/// **Used by:** `synthesis.rs`, for every rotation it writes.
///
/// **If it changes:** smaller keeps rounding noise as gates; much larger (`1e-6`, say) would drop
/// small turns a program means, such as the tiny phases of a large Fourier transform.
pub const SMALLEST_ANGLE_RAD: f64 = 1e-12;

/// How many of the next two-qubit gates routing weighs when it picks a swap.
///
/// **Why this value:** each later gate counts half as much as the one before
/// (`ROUTING_LOOKAHEAD_DECAY`), so the twentieth weighs `2⁻¹⁹`, a millionth of the first: further
/// gates could not change a choice, and the cost of a choice stays a short sum.
///
/// **Used by:** `route.rs`, for every swap it chooses.
///
/// **If it changes:** zero is the plain rule (move a gate's first qubit along a shortest path,
/// blind to what follows); a few gates already capture most of the gain.
pub const ROUTING_LOOKAHEAD_GATES: usize = 20;

/// How much less each further gate counts when routing picks a swap, as a factor per gate.
///
/// **Why this value:** the layout changes again with every swap, so a gate far ahead is likely to
/// be served by later swaps anyway; halving keeps the next gate dominant (it outweighs all the rest
/// together, since `½ + ¼ + … < 1`) while still breaking its ties by the ones after.
///
/// **Used by:** `route.rs`.
///
/// **If it changes:** near 0, only the next gate counts; near 1, every gate ahead counts alike,
/// and a swap good for the far future can make the next gate wait longer.
pub const ROUTING_LOOKAHEAD_DECAY: f64 = 0.5;

/// How far, as a `phase_distance`, a one-qubit gate may be from a single turn about X or Y and
/// still be written as that one turn.
///
/// **Why this value:** it is compared with the largest difference of entries once the global phase
/// is removed (`entry_distance`), which grows in proportion to how far a gate is from the turn. A
/// gate that is a turn, rebuilt from rounded products of `sin` and `cos`, is within a few times
/// `1e-16`, on any machine's maths library; a gate that is not, off by `δ` radians, is about `δ/2`
/// away. `1e-12` is four orders above the first and accepts no gate off by more than `2e-12`
/// radians, far below any error a chip has.
///
/// It used to be `1e-15` on `phase_distance`, which grows as the square of the difference: true
/// turns then came out up to `6.7e-16` on Windows, three rounding steps below the line, and on
/// Linux, whose `sin` and `cos` round differently, some crossed it and were written as three
/// turns.
///
/// **Used by:** `synthesis.rs`, before it falls back to three Euler turns.
///
/// **If it changes:** much smaller, a true turn may be missed and written as three gates; much
/// larger, a gate that is close to a turn is replaced by it, a real (if small) change.
pub const ONE_TURN_TOLERANCE: f64 = 1e-12;

/// How close two eigenvalues of `Re(UᵀU)` must be to count as one, when the two-qubit
/// decomposition diagonalises its real and imaginary parts together (`two_qubit.rs`).
///
/// **Why this value:** the eigenvalues lie in `[−1, 1]`. Equal ones come out of a gate like
/// `CNOT` or `SWAP` equal to rounding, about `1e-15`. Two that differ by `δ` have eigenvectors
/// found only to about `1e-16/δ`; treating them as one instead disturbs the result by about `δ`.
/// The two errors balance near `√1e-16 = 1e-8`, so every gate is rebuilt to about `1e-8` or
/// better, and in practice (no near-tie) to rounding.
///
/// **Used by:** `two_qubit.rs`, through `linalg::diagonalize_together`.
///
/// **If it changes:** much smaller, a gate with a near-tie is decomposed with mixed-up
/// eigenvectors; much larger, distinct eigenvalues are lumped together and the rebuilt gate is
/// off by up to this much.
pub const EIGENVALUE_TIE: f64 = 1e-8;

/// How close a coordinate of a two-qubit gate's core, `N(a, b, c)`, must be to zero (or `a` and
/// `b` to zero and `c` to `π/4`) for the gate to be made with fewer entangling gates.
///
/// **Why this value:** a coordinate leaves the core's entries changed by about its size when
/// dropped. Gates that truly need fewer (a `CNOT`, a controlled phase, a product of one-qubit
/// gates) come out of the decomposition with coordinates right to about `1e-14`; `1e-10` takes
/// all of them and changes nothing by more than a ten-billionth, far below any chip's error.
///
/// **Used by:** `two_qubit.rs`.
///
/// **If it changes:** much smaller, rounding can keep a `CNOT` costing two; much larger, a gate
/// that differs slightly from a cheaper one is replaced by it, a real change.
pub const CORE_ZERO_TOLERANCE_RAD: f64 = 1e-10;
