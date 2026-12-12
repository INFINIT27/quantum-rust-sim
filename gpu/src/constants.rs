//! How the GPU engine divides its work between threads.
//!
//! None of these changes what a run computes, only how fast; but the sums' rounding depends on how
//! they are cut, so a change shifts results in their last bits (always the same for a given value,
//! so runs stay reproducible).

/// Threads per workgroup of the two apply kernels.
///
/// **Why this value:** 256 is a multiple of every GPU's warp or wavefront (32 or 64 threads), so
/// no lane idles, and is well within the 256 threads every WebGPU device must allow per workgroup.
///
/// **Used by:** `kernels.rs`, filled into `kernels.wgsl`'s `apply_one` and `apply_two`.
///
/// **If it changes:** above 256 some devices refuse the shader; below 32 lanes go unused.
pub const APPLY_WORKGROUP_SIZE: u32 = 256;

/// Threads per workgroup of the sum kernel.
///
/// **Why this value:** each thread keeps ten complex sums in the workgroup's shared memory, 80
/// bytes, so 64 threads use 5 KiB, a third of the 16 KiB every WebGPU device must offer. It must be
/// a power of two, since the tree halves it at each step.
///
/// **Used by:** `kernels.rs`, filled into `kernels.wgsl`'s `reduce`.
///
/// **If it changes:** at 256 it needs 20 KiB and some devices refuse it; it must stay a power of
/// two.
pub const REDUCE_WORKGROUP_SIZE: u32 = 64;

/// How many workgroups every sum is cut into, whatever the state's size.
///
/// **Why this value:** `4096 · 64 = 2¹⁸` threads, so a 28-qubit state gives each thread 1024 terms
/// to add in `f32`: few enough that their rounding (about `1024 · 6·10⁻⁸` relative at worst) stays
/// far below anything a run could notice, and enough threads to fill a large GPU. The partial sums
/// read back are `4096 · 10` complex numbers, 320 KiB.
///
/// **Used by:** `kernels.rs` and `kernels.wgsl`'s `reduce`.
///
/// **If it changes:** fewer gives each thread more terms and more rounding; more makes every read
/// back longer.
pub const REDUCE_WORKGROUPS: u32 = 4096;
