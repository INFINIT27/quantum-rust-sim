//! The state vector on the GPU, and the kernels that change it and sum over it.
//!
//! # What runs on the GPU
//!
//! A trajectory's cost is its passes over the `2ⁿ` amplitudes: applying a matrix to one or two
//! qubits, and summing over the state (the local state of the qubits a measurement or a noise step
//! acts on, and expectations at the end). Those passes are the same arithmetic on every amplitude,
//! which is what a GPU does well, so they run here, in `kernels.wgsl`. Everything else (which op
//! comes next, the random draws, the conditions) stays on the CPU, and the choices made from a sum
//! run on the GPU too, so the CPU waits for the GPU only where it must know something (below).
//!
//! # Applying a matrix: one thread per pair or quadruple
//!
//! A 2×2 matrix on qubit `q` mixes each pair of amplitudes whose indices differ only in bit `q`
//! (as in the library's `engine/kernel.rs`). There are `2ⁿ⁻¹` pairs, so thread `k` takes pair `k`.
//! Its lower index is the `k`-th index whose bit `q` is clear: write `k` in binary and insert a 0
//! at bit `q`, `((k >> q) << (q + 1)) | (k mod 2^q)`, since the bits below `q` stay and the bits
//! from `q` up move one place higher. The upper index sets bit `q`. Different threads touch
//! different pairs, so they never race.
//!
//! A 4×4 matrix on qubits `a` (the more significant bit of its index) and `b` mixes quadruples:
//! thread `k` inserts a zero at the lower of the two bits, then at the higher (inserting at the
//! lower first leaves the higher bit's position as it was), and the four indices add `2^b`, `2^a`
//! or both: in the matrix's order, `x = 2·bit_a + bit_b`.
//!
//! A dispatch is a grid of workgroups at most `max_compute_workgroups_per_dimension` wide, so a
//! large state uses rows of workgroups: thread `(x, y)` is number `x + y·stride`, `stride` being
//! the threads in a row, and threads past the end do nothing.
//!
//! # Past one buffer: the state in chunks
//!
//! A shader reads its data through bindings, and a GPU limits how large one binding may be: on an
//! RTX 4070 SUPER just under 2 GiB, so one buffer holds at most `2²⁷` amplitudes of 8 bytes, while
//! the card has memory for `2³⁰`. So the state is cut into `2^s` *chunks* of `2^L` amplitudes, each
//! a buffer of its own, with `L` as large as one binding allows ([`Gpu::max_chunk_qubits`]) and
//! `s = n − L`. Amplitude `i` is entry `i mod 2^L` of chunk `⌊i / 2^L⌋`: the low `L` bits of an
//! index say where in a chunk, the high `s` bits which chunk. So a qubit below `L` (a *local*
//! qubit) is a bit of the place in a chunk, and a qubit from `L` up (a *global* one) is bit
//! `q − L` of the chunk's number.
//!
//! A gate still mixes the same pairs or quadruples; only where their members live changes. Take a
//! gate's member `x` (its row in the matrix): each of its bits belongs to one of the gate's qubits.
//! The bits of local qubits are a place within a chunk, the *offset* `off[x]`; the bits of global
//! qubits pick a chunk, the *pattern* `pattern[x]`. So:
//!
//! - **Every qubit local:** every member is in the same chunk, and the gate is the one-buffer
//!   kernel above, run once on each chunk.
//! - **Some qubit global:** the members are spread over `2^g` chunks (`g` global qubits of the
//!   gate, so 2 or 4): chunk `j` and the chunks `j | pattern`, for every `j` with the gate's
//!   global bits clear. A dispatch binds those chunks side by side, in up to four *slots*, and a
//!   thread finds member `x` in slot `slot[x]` (its pattern's) at place `base | off[x]`, where
//!   `base` is the thread's number with a zero inserted at each local qubit of the gate.
//!
//! One kernel covers every case: with all qubits local, `slot[x] = 0` and `off[x]` is the old
//! kernel's offsets; with all global, `base = k` and every member has a slot of its own. The pairs
//! and quadruples are exactly those of the one-buffer state, so the result is the same, and a
//! state of one chunk is the one-buffer state itself.
//!
//! Sums are cut the same way: each dispatch sums its chunks' groups, and their workgroups' sums
//! are added in a fixed order. A Pauli product flips the bits `F` and gives signs by the parity of
//! `i & S`. Write `F = (F_g, F_l)` and `S = (S_g, S_l)` by chunk number and place: amplitude
//! `(j, k)` pairs with `(j ⊕ F_g, k ⊕ F_l)`, and its sign is `(−1)^(parity(j & S_g))` times
//! `(−1)^(parity(k & S_l))`. The first is the same for a whole chunk, so it is folded into the
//! dispatch's power of `i`: one dispatch per chunk `j`, binding `j` and `j ⊕ F_g`.
//!
//! # Sums that come out the same every time
//!
//! `reduce` sums, for every term `k`, ten complex numbers: the upper triangle of the local state
//! `σ[x][y] = Σ v(x, rest)·v(y, rest)*` of one or two qubits, or the terms of a Pauli expectation.
//! The work is cut by the number of terms alone: one workgroup of `REDUCE_WORKGROUP_SIZE` threads
//! per that many terms, up to `REDUCE_WORKGROUPS` per dispatch (so a small state's sum launches
//! no idle workgroups); each thread adds its terms in order, each workgroup adds its threads in a
//! fixed tree, and the workgroups' partial sums are added in a fixed order, by the CPU in `f64`
//! or by `decide` on the GPU. No step depends on timing, so the same state cut into the
//! same chunks gives the same sum, bit for bit, every time: what makes a run depend only on its
//! seed. (Cut into other chunks, the sum is added in another order, and may differ in its last
//! bits.)
//!
//! # Parameters per dispatch
//!
//! Every dispatch reads its parameters (the matrix, the slots and offsets) from a uniform buffer.
//! A gate on local qubits is one dispatch per chunk, each with its own parameters for a sum, all in
//! one submission to the GPU. So the parameter buffer holds a *slot* per dispatch, and each
//! dispatch is told where its slot starts (a dynamic offset, a multiple of the device's uniform
//! alignment), up to [`PARAM_SLOTS`] dispatches per submission.
//!
//! # Waiting only where the CPU must know
//!
//! Each submission of work to the GPU costs some tens of microseconds, and each wait for a result
//! (the GPU finishing all it was given, then copying the numbers back) about a hundred and fifty,
//! whatever the state's size: at 16 qubits these, not the arithmetic, were a trajectory's time. So
//! the state *records* its work instead of sending it at once, and sends what it has recorded only
//! when the CPU needs an answer, or [`PARAM_SLOTS`] dispatches have piled up.
//!
//! The CPU needs answers less often than it seems. A measurement's outcome and a noise step's
//! operator depend on the state, through a sum, but the *rule* that turns the sum into a choice
//! does not: `P(1) = σ₁₁/(σ₀₀ + σ₁₁)` against the draw `u`, or the first operator whose running
//! weight passes `u·Tr σ`. And the draws themselves do not depend on the state: a run takes one
//! per noise step, two per measurement and one per reset, in program order, whatever happens
//! (`engine.rs`). So the CPU draws them as it goes and records them with the work, and a small
//! kernel, `decide`, adds up the sum's partial sums on the GPU and applies the rule there: it
//! writes the outcome into the record (the classical bits, kept on the GPU) and the chosen matrix,
//! already renormalised, where the next `apply` reads it. Only two things make the CPU wait: a
//! condition (`when`), which must read the record, and the end of a run, for its outcome.
//!
//! A program without feedback is then one wait per trajectory, however many measurements and
//! noise steps it has. A skipped instruction draws nothing, so the draws do depend on the record
//! once there are conditions; that is exactly where the CPU reads the record, so it always knows
//! which draws come next.
//!
//! # Precision
//!
//! WGSL, the GPU's shading language, has no 64-bit floats, so amplitudes are `f32`, with a relative
//! rounding of about `6·10⁻⁸` per operation where the library has `10⁻¹⁶`. Two things keep that
//! from building up:
//!
//! - Every measurement and state-dependent noise step divides by the norm the sum just measured
//!   (`engine.rs`), so the state is put back to norm one at each of them instead of drifting.
//! - Each thread adds at most about a thousand terms in `f32` (`REDUCE_WORKGROUPS`). Sums read back
//!   (local states, expectations) are finished in `f64` on the CPU; those `decide` uses, in `f32`
//!   on the GPU, in a fixed order, adding a few thousand partial sums in two more levels.
//!
//! The probabilities that steer a run are then right to about `10⁻⁶`, far below the statistical
//! error of any feasible number of shots (`10⁻³` from a million). The engine's tests compare it
//! with the exact engine within its standard errors.

use std::cell::RefCell;
use std::collections::HashMap;
use std::num::NonZeroU64;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

use quantum_sim::engine::constants::MAX_STATE_QUBITS;
use quantum_sim::{Complex, Error, Matrix, PauliProduct, ReadoutError};

use crate::constants::{
    APPLY_WORKGROUP_SIZE, PARAM_SLOTS, REDUCE_WORKGROUPS, REDUCE_WORKGROUP_SIZE,
};

/// The entries `reduce` sums per term: the upper triangle of a 4×4 matrix. Not tunable.
const TERMS: usize = 10; // ALGORITHM CONSTANT: 4·5/2 entries of a 4×4 upper triangle

/// Bytes of one amplitude on the GPU: two `f32`.
const AMPLITUDE_BYTES: u64 = 8; // ALGORITHM CONSTANT: size of vec2<f32>

/// The chunks a dispatch binds: the members of a two-qubit gate's group can be in four.
const SLOTS: usize = 4; // ALGORITHM CONSTANT: 2² members of a two-qubit group

/// Bytes of one workgroup's partial sum: `TERMS` amplitudes.
const GROUP_SUM_BYTES: u64 = TERMS as u64 * AMPLITUDE_BYTES;

/// Bytes of one dispatch's partial sums, at most: `REDUCE_WORKGROUPS` workgroups'.
const SUM_BYTES: u64 = REDUCE_WORKGROUPS as u64 * GROUP_SUM_BYTES;

/// The workgroups a sum over `count` terms runs on: one per `REDUCE_WORKGROUP_SIZE` terms, up to
/// `REDUCE_WORKGROUPS`, so a small state's sum launches no idle workgroups and leaves few partial
/// sums to add. It depends on the count alone, so a sum is still cut the same way every time.
fn reduce_groups(count: u32) -> u32 {
    count
        .div_ceil(REDUCE_WORKGROUP_SIZE)
        .clamp(1, REDUCE_WORKGROUPS)
}

/// Where `decided` keeps the chosen matrix, in 32-bit words: after the record's two.
const MATRIX_AT: usize = 2; // ALGORITHM CONSTANT: the record is 64 bits

/// Bytes of `decided`: the record, then a 4×4 complex matrix of `f32`.
const DECIDED_BYTES: u64 = (MATRIX_AT as u64 + 32) * 4; // ALGORITHM CONSTANT: layout of `decided`

/// What `decide` decides (`pick.x` in `kernels.wgsl`).
#[derive(Clone, Copy)]
enum Decision {
    Measure = 0,
    Reset = 1,
    Kraus = 2,
}

/// What `reduce` sums (`Params::mode` in `kernels.wgsl`).
#[derive(Clone, Copy)]
enum Mode {
    Local = 0,
    Pauli = 1,
}

/// Which kernel a dispatch runs.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kernel {
    Apply,
    Reduce,
    Decide,
}

/// What a submission copies out for the CPU to read, after its work.
#[derive(Clone, Copy, PartialEq, Eq)]
enum CopyOut {
    Nothing,
    /// This many workgroups' partial sums.
    Sums(usize),
    /// The record's two words.
    Record,
}

/// Why the GPU could not be set up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GpuError {
    /// No GPU adapter was found, with wgpu's reason.
    NoAdapter(String),
    /// The adapter refused to open a device, with wgpu's reason.
    NoDevice(String),
}

impl std::fmt::Display for GpuError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GpuError::NoAdapter(why) => write!(f, "no GPU adapter was found: {why}"),
            GpuError::NoDevice(why) => write!(f, "the GPU refused to open a device: {why}"),
        }
    }
}

impl std::error::Error for GpuError {}

/// A GPU, opened, with the kernels compiled.
pub struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    name: String,
    layout: wgpu::BindGroupLayout,
    apply_one: wgpu::ComputePipeline,
    apply_two: wgpu::ComputePipeline,
    reduce: wgpu::ComputePipeline,
    decide: wgpu::ComputePipeline,
    params: wgpu::Buffer,
    slot_bytes: u64,
    /// What a dispatch binds in a slot it does not use, one buffer per slot after the first.
    spare: [wgpu::Buffer; SLOTS - 1],
    max_chunk_qubits: usize,
    max_groups: u32,
    /// How many times the CPU has waited for this GPU's results.
    waits: AtomicUsize,
}

/// One dispatch: the chunks bound in its slots (slot 0 always used) and its parameters.
#[derive(Clone, Copy)]
struct Dispatch {
    chunks: [Option<usize>; SLOTS],
    params: Params,
}

impl Gpu {
    /// Open the most capable GPU on this machine, with the largest buffers it allows. Errors if
    /// there is none, or it refuses.
    pub fn new() -> Result<Gpu, GpuError> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: false,
            compatible_surface: None,
            apply_limit_buckets: false,
        }))
        .map_err(|e| GpuError::NoAdapter(e.to_string()))?;
        let limits = adapter.limits();
        let (device, queue) = block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("quantum-gpu"),
            required_features: wgpu::Features::empty(),
            required_limits: limits.clone(),
            ..Default::default()
        }))
        .map_err(|e| GpuError::NoDevice(e.to_string()))?;

        let source = include_str!("kernels.wgsl")
            .replace("{APPLY_WORKGROUP_SIZE}", &APPLY_WORKGROUP_SIZE.to_string())
            .replace(
                "{REDUCE_WORKGROUP_SIZE}",
                &REDUCE_WORKGROUP_SIZE.to_string(),
            );
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("kernels.wgsl"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let storage_of = |binding, read_only| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let storage = |binding| storage_of(binding, false);
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("four chunks, params, partials, decided, operators"),
            entries: &[
                storage(0),
                storage(1),
                storage(2),
                storage(3),
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: NonZeroU64::new(PARAMS_BYTES as u64),
                    },
                    count: None,
                },
                storage(5),
                storage(6),
                storage_of(7, true),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = |entry: &str| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: Some(&pipeline_layout),
                module: &module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let (apply_one, apply_two, reduce, decide) = (
            pipeline("apply_one"),
            pipeline("apply_two"),
            pipeline("reduce"),
            pipeline("decide"),
        );
        // Each dispatch's parameters start at a multiple of the device's uniform alignment.
        let slot_bytes = (PARAMS_BYTES as u64)
            .next_multiple_of(u64::from(limits.min_uniform_buffer_offset_alignment));
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("params"),
            size: slot_bytes * PARAM_SLOTS as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let spare = [1, 2, 3].map(|slot| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(&format!("slot {slot}, unused")),
                size: AMPLITUDE_BYTES,
                usage: wgpu::BufferUsages::STORAGE,
                mapped_at_creation: false,
            })
        });
        let max_binding = limits
            .max_buffer_size
            .min(limits.max_storage_buffer_binding_size);
        Ok(Gpu {
            name: adapter.get_info().name,
            max_chunk_qubits: ((max_binding / AMPLITUDE_BYTES).max(1).ilog2() as usize).min(31),
            max_groups: limits.max_compute_workgroups_per_dimension,
            waits: AtomicUsize::new(0),
            device,
            queue,
            layout,
            apply_one,
            apply_two,
            reduce,
            decide,
            params,
            slot_bytes,
            spare,
        })
    }

    /// How many times the CPU has waited for this GPU to finish its work and copy a result back:
    /// for tests and measurements of the module documentation's "Waiting only where the CPU must
    /// know".
    pub fn waits(&self) -> usize {
        self.waits.load(Ordering::Relaxed)
    }

    /// The adapter's name, as the driver reports it.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The most qubits one chunk may have: the largest `L` whose `2^L` amplitudes of 8 bytes fit
    /// in one binding (27 on an RTX 4070 SUPER). Kernel indices are 32-bit, which allows up to 31.
    pub fn max_chunk_qubits(&self) -> usize {
        self.max_chunk_qubits
    }

    /// The most qubits a state may have: the library's limit for a state vector, since a state
    /// larger than one binding is split into chunks. Whether this GPU has the memory is found when
    /// a state is made ([`Gpu::state`]).
    pub fn max_qubits(&self) -> usize {
        MAX_STATE_QUBITS
    }

    /// `|0…0⟩` on `num_qubits` qubits, in as few chunks as this GPU allows. Errors beyond
    /// [`Gpu::max_qubits`], or if the GPU has not the memory for it, in which case the limit
    /// reported is one qubit fewer.
    pub fn state(&self, num_qubits: usize) -> Result<GpuState<'_>, Error> {
        self.state_in_chunks(num_qubits, num_qubits.min(self.max_chunk_qubits))
    }

    /// `|0…0⟩` on `num_qubits` qubits, cut into chunks of `chunk_qubits` qubits: for tests and
    /// measurements, which compare a state split into many chunks with one in a single chunk.
    /// Errors as [`Gpu::state`]. Panics if `chunk_qubits` exceeds `num_qubits` or
    /// [`Gpu::max_chunk_qubits`].
    pub fn state_in_chunks(
        &self,
        num_qubits: usize,
        chunk_qubits: usize,
    ) -> Result<GpuState<'_>, Error> {
        if num_qubits > MAX_STATE_QUBITS {
            return Err(Error::TooManyQubits {
                requested: num_qubits,
                limit: MAX_STATE_QUBITS,
            });
        }
        assert!(
            chunk_qubits <= num_qubits && chunk_qubits <= self.max_chunk_qubits,
            "a chunk of {chunk_qubits} qubits in a state of {num_qubits}, on a GPU that binds {}",
            self.max_chunk_qubits
        );
        let count = 1usize << (num_qubits - chunk_qubits);
        // A state dropped just before gives its memory back only once the GPU has finished with it
        // and the device is polled; wait for that, or a state about as large as the GPU's memory
        // would find the last one still holding it.
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("the GPU finishes the work it was given");
        let scope = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let chunks = (0..count)
            .map(|c| {
                self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(&format!("state, chunk {c}")),
                    size: (1u64 << chunk_qubits) * AMPLITUDE_BYTES,
                    usage: wgpu::BufferUsages::STORAGE
                        | wgpu::BufferUsages::COPY_DST
                        | wgpu::BufferUsages::COPY_SRC,
                    mapped_at_creation: false,
                })
            })
            .collect();
        // At most one sum per chunk: a dispatch per chunk for an expectation, fewer for a local
        // state with global qubits.
        let partials = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("partials"),
            size: SUM_BYTES * count as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let readback = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("partials, read back"),
            size: SUM_BYTES * count as u64,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let decided = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("record and chosen matrix"),
            size: DECIDED_BYTES,
            usage: wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::COPY_DST
                | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        if block_on(scope.pop()).is_some() {
            return Err(Error::TooManyQubits {
                requested: num_qubits,
                limit: num_qubits - 1,
            });
        }
        let state = GpuState {
            gpu: self,
            chunks,
            chunk_qubits,
            num_qubits,
            partials,
            readback,
            decided,
            operators: RefCell::new(self.operator_buffer(&[])),
            recording: RefCell::new(Vec::new()),
            bind_groups: RefCell::new(HashMap::new()),
        };
        state.set_to_zero();
        Ok(state)
    }

    /// A buffer of noise operators for `decide`: for each, `K` then `K†K`, 16 entries each.
    fn operator_buffer(&self, operators: &[&Matrix]) -> wgpu::Buffer {
        let mut bytes: Vec<u8> = Vec::new();
        for &k in operators {
            for m in [k.clone(), &k.adjoint() * k] {
                let entries = Params::with_matrix(&m).m;
                bytes.extend(entries.iter().flat_map(|f| f.to_le_bytes()));
            }
        }
        if bytes.is_empty() {
            bytes = vec![0; AMPLITUDE_BYTES as usize];
        }
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("noise operators"),
            size: bytes.len() as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.queue.write_buffer(&buffer, 0, &bytes);
        buffer
    }

    /// Send `recorded` to the GPU, each dispatch with its own parameter slot, in as few
    /// submissions as [`PARAM_SLOTS`] allows; then copy out what `copy` names, in the same
    /// submission, so an answer costs one submission, not two.
    fn submit(&self, state: &GpuState, recorded: &[(Kernel, Dispatch)], copy: CopyOut) {
        state.make_bind_groups(recorded.iter().map(|(_, d)| d.chunks));
        let groups = state.bind_groups.borrow();
        let slot = self.slot_bytes as usize;
        let batches = recorded.len().div_ceil(PARAM_SLOTS).max(1);
        for b in 0..batches {
            let batch = &recorded[(b * PARAM_SLOTS).min(recorded.len())
                ..((b + 1) * PARAM_SLOTS).min(recorded.len())];
            let mut bytes = vec![0u8; batch.len() * slot];
            let mut grids = Vec::with_capacity(batch.len());
            for (i, (kernel, d)) in batch.iter().enumerate() {
                let mut params = d.params;
                let threads = match kernel {
                    Kernel::Apply => APPLY_WORKGROUP_SIZE,
                    _ => REDUCE_WORKGROUP_SIZE,
                };
                let (x, y) = match kernel {
                    Kernel::Reduce => (reduce_groups(params.count), 1),
                    Kernel::Decide => (1, 1),
                    Kernel::Apply => {
                        let workgroups = params.count.div_ceil(threads).max(1);
                        let x = workgroups.min(self.max_groups);
                        (x, workgroups.div_ceil(x))
                    }
                };
                params.stride = x * threads;
                bytes[i * slot..i * slot + PARAMS_BYTES].copy_from_slice(&params.bytes());
                grids.push((x, y));
            }
            if !bytes.is_empty() {
                self.queue.write_buffer(&self.params, 0, &bytes);
            }
            let mut encoder = self.device.create_command_encoder(&Default::default());
            if !batch.is_empty() {
                let mut pass = encoder.begin_compute_pass(&Default::default());
                for (i, ((kernel, d), &(x, y))) in batch.iter().zip(&grids).enumerate() {
                    pass.set_pipeline(match kernel {
                        Kernel::Apply if d.params.size == 2 => &self.apply_one,
                        Kernel::Apply => &self.apply_two,
                        Kernel::Reduce => &self.reduce,
                        Kernel::Decide => &self.decide,
                    });
                    pass.set_bind_group(0, &groups[&d.chunks], &[(i * slot) as u32]);
                    pass.dispatch_workgroups(x, y, 1);
                }
            }
            if b + 1 == batches {
                match copy {
                    CopyOut::Nothing => {}
                    CopyOut::Sums(groups) => {
                        let bytes = GROUP_SUM_BYTES * groups as u64;
                        encoder.copy_buffer_to_buffer(
                            &state.partials,
                            0,
                            &state.readback,
                            0,
                            Some(bytes),
                        );
                    }
                    CopyOut::Record => encoder.copy_buffer_to_buffer(
                        &state.decided,
                        0,
                        &state.readback,
                        0,
                        Some(MATRIX_AT as u64 * 4),
                    ),
                }
            }
            self.queue.submit([encoder.finish()]);
        }
    }

    /// Wait for the GPU, then copy the first `bytes` of a mappable buffer out as `f32`s.
    fn read(&self, buffer: &wgpu::Buffer, bytes: u64) -> Vec<f32> {
        self.waits.fetch_add(1, Ordering::Relaxed);
        let (sender, receiver) = mpsc::channel();
        buffer.map_async(wgpu::MapMode::Read, ..bytes, move |result| {
            sender.send(result).expect("the receiver waits below");
        });
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("the GPU finishes the work it was given");
        receiver
            .recv()
            .expect("polling until idle runs the callback")
            .expect("a buffer made for reading maps");
        let floats = {
            let mapped = buffer
                .get_mapped_range(..bytes)
                .expect("the buffer was just mapped");
            mapped
                .chunks_exact(4)
                .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
                .collect()
        };
        buffer.unmap();
        floats
    }
}

/// Where the members of a gate's groups live: see the module documentation.
struct Placement {
    /// Members per group: 2 or 4.
    size: usize,
    /// Each member's slot and offset.
    slot: [u32; SLOTS],
    off: [u32; SLOTS],
    /// The gate's local qubits, in increasing order.
    local: Vec<usize>,
    /// The chunk-number bits of each slot, and of all the gate's global qubits together.
    patterns: Vec<usize>,
    global: usize,
}

/// A state vector held by a [`Gpu`], in chunks of `2^L` amplitudes.
pub struct GpuState<'g> {
    gpu: &'g Gpu,
    chunks: Vec<wgpu::Buffer>,
    chunk_qubits: usize,
    num_qubits: usize,
    partials: wgpu::Buffer,
    readback: wgpu::Buffer,
    /// The record and the matrix `decide` chose: see `kernels.wgsl`.
    decided: wgpu::Buffer,
    /// The noise operators `decide` chooses from ([`GpuState::load_operators`]).
    operators: RefCell<wgpu::Buffer>,
    /// The work recorded and not yet sent (the module documentation).
    recording: RefCell<Vec<(Kernel, Dispatch)>>,
    /// A bind group for each set of chunks a dispatch has bound, made once.
    bind_groups: RefCell<HashMap<[Option<usize>; SLOTS], wgpu::BindGroup>>,
}

impl GpuState<'_> {
    /// The number of qubits.
    pub fn num_qubits(&self) -> usize {
        self.num_qubits
    }

    /// The qubits of one chunk, `L`: qubits below it are local, the rest global.
    pub fn chunk_qubits(&self) -> usize {
        self.chunk_qubits
    }

    /// How many chunks the state is cut into, `2^(n − L)`.
    pub fn num_chunks(&self) -> usize {
        self.chunks.len()
    }

    /// Back to `|0…0⟩`, with every bit of the record 0: every amplitude cleared, then the first set
    /// to one.
    pub fn set_to_zero(&self) {
        self.flush(CopyOut::Nothing);
        self.gpu
            .queue
            .write_buffer(&self.decided, 0, &[0; MATRIX_AT * 4]);
        let mut encoder = self.gpu.device.create_command_encoder(&Default::default());
        for chunk in &self.chunks {
            encoder.clear_buffer(chunk, 0, None);
        }
        self.gpu.queue.submit([encoder.finish()]);
        self.gpu.queue.write_buffer(
            &self.chunks[0],
            0,
            &[1.0f32, 0.0].map(f32::to_le_bytes).concat(),
        );
    }

    /// Set the amplitudes, rounded to `f32`. For tests: a run starts from [`GpuState::set_to_zero`].
    /// Panics unless there are `2ⁿ` of them.
    pub fn upload(&self, amplitudes: &[Complex]) {
        assert_eq!(amplitudes.len(), 1 << self.num_qubits, "2ⁿ amplitudes");
        self.flush(CopyOut::Nothing);
        for (chunk, part) in self
            .chunks
            .iter()
            .zip(amplitudes.chunks(1 << self.chunk_qubits))
        {
            let bytes: Vec<u8> = part
                .iter()
                .flat_map(|z| [z.re as f32, z.im as f32])
                .flat_map(f32::to_le_bytes)
                .collect();
            self.gpu.queue.write_buffer(chunk, 0, &bytes);
        }
    }

    /// The amplitudes, in `f64`, chunk after chunk. For tests and small states: it copies the
    /// whole state back.
    pub fn download(&self) -> Vec<Complex> {
        self.flush(CopyOut::Nothing);
        let mut amplitudes = Vec::with_capacity(1 << self.num_qubits);
        for chunk in &self.chunks {
            let size = chunk.size();
            let staging = self.gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("chunk, read back"),
                size,
                usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let mut encoder = self.gpu.device.create_command_encoder(&Default::default());
            encoder.copy_buffer_to_buffer(chunk, 0, &staging, 0, None);
            self.gpu.queue.submit([encoder.finish()]);
            amplitudes.extend(
                self.gpu
                    .read(&staging, size)
                    .chunks_exact(2)
                    .map(|z| Complex::new(f64::from(z[0]), f64::from(z[1]))),
            );
        }
        amplitudes
    }

    /// Apply `matrix` (2×2 on one qubit, 4×4 on two, the first listed the more significant bit),
    /// rounded to `f32`. See the module documentation.
    /// Recorded, and sent with the next answer the CPU waits for (the module documentation).
    pub fn apply(&self, matrix: &Matrix, qubits: &[usize]) {
        self.record_apply(Params::with_matrix(matrix), qubits);
    }

    /// Record the dispatches of a gate on `qubits` with the matrix in `params`, or the one
    /// `decide` chose (`params.matrix_from`).
    fn record_apply(&self, mut params: Params, qubits: &[usize]) {
        let placement = self.placement(qubits);
        self.fill(&mut params, &placement);
        for chunks in self.chunk_sets(&placement) {
            self.push(Kernel::Apply, Dispatch { chunks, params });
        }
    }

    /// Record the sums of the local state of `qubits`, one per chunk set: how many, and the
    /// workgroups of each.
    fn record_local_state(&self, qubits: &[usize]) -> (usize, u32) {
        let placement = self.placement(qubits);
        let mut params = Params {
            mode: Mode::Local as u32,
            ..Params::default()
        };
        self.fill(&mut params, &placement);
        let sets = self.chunk_sets(&placement);
        for (i, &chunks) in sets.iter().enumerate() {
            let params = Params {
                out: i as u32,
                ..params
            };
            self.push(Kernel::Reduce, Dispatch { chunks, params });
        }
        (sets.len(), reduce_groups(params.count))
    }

    /// Record a decision from the local state of `qubits` (`decide` in `kernels.wgsl`), then the
    /// matrix it chooses applied to them.
    fn record_decision(&self, qubits: &[usize], draw: [f32; 4], pick: [u32; 4]) {
        let (sums, groups) = self.record_local_state(qubits);
        let params = Params {
            size: 1 << qubits.len(),
            out: sums as u32,
            count: groups,
            draw,
            pick,
            ..Params::default()
        };
        let chunks = [Some(0), None, None, None];
        self.push(Kernel::Decide, Dispatch { chunks, params });
        let params = Params {
            matrix_from: 1,
            ..Params::default()
        };
        self.record_apply(params, qubits);
    }

    /// Measure `qubit` with the draws `u` (the outcome) and `v` (the readout), and record the
    /// outcome, as read through `readout`, in classical bit `bit`, all on the GPU:
    /// `P(1) = σ₁₁/(σ₀₀ + σ₁₁)`, outcome 1 when `u < P(1)`, the kept half divided by `√P`; the
    /// readout wrong when `v` falls below its flip probability (`engine.rs`). Read the record with
    /// [`GpuState::record`].
    pub fn measure(
        &self,
        qubit: usize,
        bit: usize,
        [u, v]: [f64; 2],
        readout: Option<ReadoutError>,
    ) {
        let (f0, f1) = readout.map_or((0.0, 0.0), |r| (r.flip(false), r.flip(true)));
        let draw = [u as f32, v as f32, f0 as f32, f1 as f32];
        self.record_decision(&[qubit], draw, [Decision::Measure as u32, bit as u32, 0, 0]);
    }

    /// Reset `qubit` to `|0⟩` given the draw `u`: measure it, and turn a 1 into a 0.
    pub fn reset(&self, qubit: usize, u: f64) {
        let draw = [u as f32, 0.0, 0.0, 0.0];
        self.record_decision(&[qubit], draw, [Decision::Reset as u32, 0, 0, 0]);
    }

    /// Apply one of the operators `first..first + count` of [`GpuState::load_operators`] to
    /// `qubits`, given the draw `u`: operator `k` with probability `Tr(Kₖ†Kₖσ)/Tr σ`, then
    /// renormalised by `√Tr(Kₖ†Kₖσ)` (`engine.rs`).
    pub fn apply_one_of(&self, (first, count): (usize, usize), qubits: &[usize], u: f64) {
        let draw = [u as f32, 0.0, 0.0, 0.0];
        let pick = [Decision::Kraus as u32, 0, first as u32, count as u32];
        self.record_decision(qubits, draw, pick);
    }

    /// Hold `channels`' operators on the GPU for [`GpuState::apply_one_of`]: where each channel's
    /// first is, and how many it has.
    pub fn load_operators(&self, channels: &[&[Matrix]]) -> Vec<(usize, usize)> {
        self.flush(CopyOut::Nothing);
        let all: Vec<&Matrix> = channels.iter().flat_map(|c| c.iter()).collect();
        *self.operators.borrow_mut() = self.gpu.operator_buffer(&all);
        self.bind_groups.borrow_mut().clear();
        let mut first = 0;
        channels
            .iter()
            .map(|c| {
                first += c.len();
                (first - c.len(), c.len())
            })
            .collect()
    }

    /// The record: classical bit `b` is bit `b`. Waits for the GPU.
    pub fn record(&self) -> u64 {
        self.flush(CopyOut::Record);
        let words = self.gpu.read(&self.readback, MATRIX_AT as u64 * 4);
        u64::from(words[0].to_bits()) | (u64::from(words[1].to_bits()) << 32)
    }

    /// Record one dispatch, sending what is recorded once it fills the parameter slots.
    fn push(&self, kernel: Kernel, dispatch: Dispatch) {
        let full = {
            let mut recording = self.recording.borrow_mut();
            recording.push((kernel, dispatch));
            recording.len() == PARAM_SLOTS
        };
        if full {
            self.flush(CopyOut::Nothing);
        }
    }

    /// Send what is recorded, then copy out `copy`.
    fn flush(&self, copy: CopyOut) {
        let recorded = std::mem::take(&mut *self.recording.borrow_mut());
        if recorded.is_empty() && copy == CopyOut::Nothing {
            return;
        }
        self.gpu.submit(self, &recorded, copy);
    }

    /// The state of one or two `qubits` alone, `σ[x][y] = Σ_rest v(x, rest)·v(y, rest)*`, the
    /// first listed the more significant bit, as the library's `kernel::local_state`. Its trace is
    /// the state's norm, one up to rounding.
    pub fn local_state(&self, qubits: &[usize]) -> Matrix {
        let (dispatches, groups) = self.record_local_state(qubits);
        let groups = dispatches * groups as usize;
        self.flush(CopyOut::Sums(groups));
        let sums = self.read_sums(groups);
        let size = 1 << qubits.len();
        let mut m = Matrix::zeros(size);
        let upper = (0..size).flat_map(|r| (r..size).map(move |c| (r, c)));
        for ((r, c), &total) in upper.zip(&sums) {
            m.set(r, c, total);
            m.set(c, r, total.conj());
        }
        m
    }

    /// `⟨ψ|P|ψ⟩ / ⟨ψ|ψ⟩` for a Pauli product, by the library's formula
    /// `Σ_k ψ(k ⊕ flips)*·factor(k)·ψ(k)` (`State::expectation`), divided by the norm summed in
    /// the same pass.
    ///
    /// The kernel needs the factor as numbers: `factor(k) = i^m·(−1)^(parity of k & signs)`, with
    /// `i^m = factor(0)`, and bit `j` of `signs` set exactly when `factor(2ʲ) = −factor(0)`, since
    /// the sign depends on each set bit separately. Over chunks, the flips and signs split into
    /// their chunk-number and place bits (the module documentation).
    pub fn expectation(&self, observable: &PauliProduct) -> f64 {
        let first = observable.factor(0);
        let powers = [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)];
        let phase = powers
            .iter()
            .position(|&(re, im)| first == Complex::new(re, im))
            .expect("a Pauli product's factor is a power of i");
        let signs = (0..self.num_qubits)
            .filter(|&j| observable.factor(1 << j) == -first)
            .fold(0usize, |s, j| s | (1 << j));
        let place = (1usize << self.chunk_qubits) - 1;
        let flips = observable.flips();
        let (flips_global, signs_global) = (flips >> self.chunk_qubits, signs >> self.chunk_qubits);
        let dispatches: Vec<Dispatch> = (0..self.num_chunks())
            .map(|j| {
                let partner = flips_global != 0;
                let parity = (j & signs_global).count_ones() as usize % 2;
                Dispatch {
                    chunks: [Some(j), partner.then_some(j ^ flips_global), None, None],
                    params: Params {
                        mode: Mode::Pauli as u32,
                        count: 1 << self.chunk_qubits,
                        flips: (flips & place) as u32,
                        signs: (signs & place) as u32,
                        phase: ((phase + 2 * parity) % 4) as u32,
                        slot: [0, u32::from(partner), 0, 0],
                        out: j as u32,
                        ..Params::default()
                    },
                }
            })
            .collect();
        let groups = dispatches.len() * reduce_groups(1 << self.chunk_qubits) as usize;
        for d in dispatches {
            self.push(Kernel::Reduce, d);
        }
        self.flush(CopyOut::Sums(groups));
        let sums = self.read_sums(groups);
        sums[0].re / sums[1].re
    }

    /// Where the members of a gate on `qubits` live (the module documentation). Bit `t` of member
    /// `x` belongs to the qubit listed `t`-th from the end.
    fn placement(&self, qubits: &[usize]) -> Placement {
        let l = self.chunk_qubits;
        let size = 1 << qubits.len();
        let mut local: Vec<usize> = qubits.iter().copied().filter(|&q| q < l).collect();
        local.sort_unstable();
        let global = qubits
            .iter()
            .filter(|&&q| q >= l)
            .fold(0, |m, &q| m | 1 << (q - l));
        let (mut slot, mut off) = ([0u32; SLOTS], [0u32; SLOTS]);
        let mut patterns: Vec<usize> = Vec::new();
        for x in 0..size {
            let (mut offset, mut pattern) = (0usize, 0usize);
            for (i, &q) in qubits.iter().enumerate() {
                if (x >> (qubits.len() - 1 - i)) & 1 == 1 {
                    if q < l {
                        offset |= 1 << q;
                    } else {
                        pattern |= 1 << (q - l);
                    }
                }
            }
            let s = patterns
                .iter()
                .position(|&p| p == pattern)
                .unwrap_or_else(|| {
                    patterns.push(pattern);
                    patterns.len() - 1
                });
            slot[x] = s as u32;
            off[x] = offset as u32;
        }
        Placement {
            size,
            slot,
            off,
            local,
            patterns,
            global,
        }
    }

    /// The parameters a placement sets: the members' slots and offsets, the local qubits, and how
    /// many groups each dispatch visits, `2^(L − local qubits)`.
    fn fill(&self, params: &mut Params, placement: &Placement) {
        params.size = placement.size as u32;
        params.slot = placement.slot;
        params.off = placement.off;
        params.nloc = placement.local.len() as u32;
        params.lo = placement.local.first().copied().unwrap_or(0) as u32;
        params.hi = placement.local.last().copied().unwrap_or(0) as u32;
        params.count = 1 << (self.chunk_qubits - placement.local.len());
    }

    /// The chunks each dispatch binds, in order: for every chunk `j` with the gate's global bits
    /// clear, `j | pattern` in each slot.
    fn chunk_sets(&self, placement: &Placement) -> Vec<[Option<usize>; SLOTS]> {
        (0..self.num_chunks())
            .filter(|j| j & placement.global == 0)
            .map(|j| {
                let mut chunks = [None; SLOTS];
                for (s, &pattern) in placement.patterns.iter().enumerate() {
                    chunks[s] = Some(j | pattern);
                }
                chunks
            })
            .collect()
    }

    /// Make the bind group of each set of chunks not bound before. A slot left empty binds a
    /// spare buffer of its own, so no buffer is ever bound twice.
    fn make_bind_groups(&self, sets: impl Iterator<Item = [Option<usize>; SLOTS]>) {
        let mut groups = self.bind_groups.borrow_mut();
        let operators = self.operators.borrow();
        for set in sets {
            groups.entry(set).or_insert_with(|| {
                let buffer = |s: usize| match set[s] {
                    Some(c) => &self.chunks[c],
                    None => &self.gpu.spare[s - 1],
                };
                let mut entries: Vec<wgpu::BindGroupEntry> = (0..SLOTS)
                    .map(|s| wgpu::BindGroupEntry {
                        binding: s as u32,
                        resource: buffer(s).as_entire_binding(),
                    })
                    .collect();
                entries.push(wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &self.gpu.params,
                        offset: 0,
                        size: NonZeroU64::new(PARAMS_BYTES as u64),
                    }),
                });
                entries.push(wgpu::BindGroupEntry {
                    binding: 5,
                    resource: self.partials.as_entire_binding(),
                });
                entries.push(wgpu::BindGroupEntry {
                    binding: 6,
                    resource: self.decided.as_entire_binding(),
                });
                entries.push(wgpu::BindGroupEntry {
                    binding: 7,
                    resource: operators.as_entire_binding(),
                });
                self.gpu
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some("chunks"),
                        layout: &self.gpu.layout,
                        entries: &entries,
                    })
            });
        }
    }

    /// The last sums' `groups` partial sums (copied out by [`Gpu::submit`]), added in order in
    /// `f64`: `TERMS` complex numbers.
    fn read_sums(&self, groups: usize) -> [Complex; TERMS] {
        let bytes = GROUP_SUM_BYTES * groups as u64;
        let floats = self.gpu.read(&self.readback, bytes);
        let mut sums = [Complex::new(0.0, 0.0); TERMS];
        for group in floats.chunks_exact(2 * TERMS) {
            for (j, sum) in sums.iter_mut().enumerate() {
                *sum += Complex::new(f64::from(group[2 * j]), f64::from(group[2 * j + 1]));
            }
        }
        sums
    }
}

impl Drop for GpuState<'_> {
    /// Free the chunks at once rather than whenever wgpu next tidies up: a state can be most of
    /// the GPU's memory, and the next one needs it back.
    fn drop(&mut self) {
        for chunk in &self.chunks {
            chunk.destroy();
        }
        self.partials.destroy();
        self.readback.destroy();
        self.decided.destroy();
        self.operators.borrow().destroy();
    }
}

/// The kernels' parameters, laid out as `Params` in `kernels.wgsl`: 32 `f32` of matrix, two
/// `vec4<u32>`, 12 `u32`, a `vec4<f32>` and a `vec4<u32>`.
#[derive(Clone, Copy, Default)]
struct Params {
    m: [f32; 32],
    slot: [u32; SLOTS],
    off: [u32; SLOTS],
    count: u32,
    stride: u32,
    nloc: u32,
    size: u32,
    lo: u32,
    hi: u32,
    mode: u32,
    flips: u32,
    signs: u32,
    phase: u32,
    out: u32,
    matrix_from: u32,
    draw: [f32; 4],
    pick: [u32; 4],
}

/// Bytes of `Params`: 32 `f32`, 8 `u32` in two vectors, 12 `u32`, then a vector of four `f32` and
/// one of four `u32` (each vector starting at a multiple of 16, as a uniform buffer's layout
/// requires).
const PARAMS_BYTES: usize = 32 * 4 + 8 * 4 + 12 * 4 + 16 + 16; // ALGORITHM CONSTANT: layout of `Params`

impl Params {
    /// The matrix, rounded to `f32`, entry `(r, c)` at `r·4 + c` whatever its size.
    fn with_matrix(matrix: &Matrix) -> Params {
        let mut params = Params::default();
        for r in 0..matrix.size() {
            for c in 0..matrix.size() {
                let z = matrix.at(r, c);
                let i = r * 4 + c;
                params.m[2 * i] = z.re as f32;
                params.m[2 * i + 1] = z.im as f32;
            }
        }
        params
    }

    fn bytes(&self) -> Vec<u8> {
        let words = [
            self.count,
            self.stride,
            self.nloc,
            self.size,
            self.lo,
            self.hi,
            self.mode,
            self.flips,
            self.signs,
            self.phase,
            self.out,
            self.matrix_from,
        ];
        let mut bytes: Vec<u8> = self.m.iter().flat_map(|f| f.to_le_bytes()).collect();
        bytes.extend(self.slot.iter().flat_map(|w| w.to_le_bytes()));
        bytes.extend(self.off.iter().flat_map(|w| w.to_le_bytes()));
        bytes.extend(words.iter().flat_map(|w| w.to_le_bytes()));
        bytes.extend(self.draw.iter().flat_map(|f| f.to_le_bytes()));
        bytes.extend(self.pick.iter().flat_map(|w| w.to_le_bytes()));
        debug_assert_eq!(bytes.len(), PARAMS_BYTES);
        bytes
    }
}

/// Run a future to completion on this thread. wgpu's futures on a desktop resolve as soon as they
/// are polled, so polling them in a loop, with a waker that does nothing, is enough: no async
/// runtime needed.
fn block_on<F: std::future::Future>(future: F) -> F::Output {
    let mut future = std::pin::pin!(future);
    let mut context = std::task::Context::from_waker(std::task::Waker::noop());
    loop {
        if let std::task::Poll::Ready(value) = future.as_mut().poll(&mut context) {
            return value;
        }
        std::thread::yield_now();
    }
}

#[cfg(test)]
#[path = "../tst/kernels_tests.rs"]
mod tests;
