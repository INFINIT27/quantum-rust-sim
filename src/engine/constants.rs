//! The engines' size limits and how they divide work between threads.
//!
//! None of these changes a result. The sums that run in parallel are cut into fixed blocks (see
//! `kernel.rs`), so results do not depend on the thread count.

/// The most qubits a pure state may have.
///
/// **Why this value:** a state of `n` qubits is `2ⁿ` complex amplitudes of 16 bytes: 30 qubits is
/// 16 GiB, about what a well-equipped desktop can spare. Each extra qubit doubles it.
///
/// **Used by:** `State::new`, so the trajectory engine.
///
/// **If it changes:** larger lets a run ask for more memory than the machine has; raise it only on
/// a machine with the memory.
pub const MAX_STATE_QUBITS: usize = 30;

/// The most qubits a density matrix may have.
///
/// **Why this value:** a density matrix of `n` qubits has `4ⁿ` entries of 16 bytes: 12 qubits is
/// 256 MiB, and applying a channel holds a second copy per operator. The exact engine is the
/// reference for checking the trajectory engine on small circuits; 12 is ample for that without
/// letting a mistyped size allocate gigabytes.
///
/// **Used by:** `Density::new`, so the exact engine, and the trajectory engine's averaged density.
///
/// **If it changes:** each extra qubit multiplies the memory by four.
pub const MAX_DENSITY_QUBITS: usize = 12;

/// The most classical bits the exact engine reports a full distribution over.
///
/// **Why this value:** the distribution has `2^m` entries of 8 bytes: 20 bits is 8 MiB, and a
/// distribution over more outcomes than that is not readable anyway.
///
/// **Used by:** the exact engine.
///
/// **If it changes:** larger allocates `2^m` numbers for the result.
pub const MAX_EXACT_BITS: usize = 20;

/// The most density-matrix entries the exact engine may hold across all measurement histories.
///
/// **Why this value:** a measurement in mid-circuit splits each history in two, each a full
/// density matrix. `2²⁶` entries is 1 GiB: 64 histories of 10 qubits, or 65,536 of 5.
///
/// **Used by:** the exact engine, which errors with `TooManyHistories` beyond it.
///
/// **If it changes:** larger lets circuits with many mid-circuit measurements use more memory.
pub const MAX_EXACT_ENTRIES: usize = 1 << 26;

/// Measurement histories of the exact engine less likely than this are dropped.
///
/// **Why this value:** an outcome that cannot happen (reading `1` from a qubit that is certainly
/// `0`) comes out with a probability of about `1e-32` after rounding, not zero, and keeping it
/// would double the histories for nothing. `1e-14` is far above rounding and far below anything a
/// run could observe: it would take `10¹⁴` shots to see it once.
///
/// **Used by:** the exact engine, after each measurement.
///
/// **If it changes:** larger drops outcomes that are rare but real, and the distribution then adds
/// up to slightly less than one.
pub const NEGLIGIBLE_PROBABILITY: f64 = 1e-14;

/// The state size, in qubits, from which the kernels use several threads.
///
/// **Why this value:** one pass over `2¹⁴` amplitudes takes about 10 µs on one core, about the cost
/// of waking a thread pool. Below that one thread is faster, and the trajectory engine already
/// runs separate trajectories side by side.
///
/// **Used by:** the kernels in `kernel.rs`.
///
/// **If it changes:** smaller adds overhead to small states; larger leaves cores idle on medium
/// ones. Results are identical either way.
pub const PARALLEL_FROM_QUBITS: usize = 14;

/// The amplitudes one thread handles at a time, and the block length of the fixed-block sums.
///
/// **Why this value:** `2¹²` amplitudes is 64 KiB, which fits in a core's L2 cache and is a few
/// microseconds of work, well above the cost of handing out a task.
///
/// **Used by:** `kernel.rs`.
///
/// **If it changes:** sums change in their last bits (a different order of additions) but stay
/// independent of the thread count.
pub const BLOCK: usize = 1 << 12;

/// How many trajectories one task runs in a row.
///
/// **Why this value:** each task sums its trajectories in order and the task sums are combined in
/// order, so results do not depend on the thread count. 64 per task makes the cost of handing out
/// tasks negligible and, with the usual thousands of shots, still gives every core many tasks.
///
/// **Used by:** the trajectory engine.
///
/// **If it changes:** averages change in their last bits; counts do not change at all.
pub const TRAJECTORIES_PER_TASK: usize = 64;
