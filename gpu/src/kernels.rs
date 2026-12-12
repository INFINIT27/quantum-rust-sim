//! The state vector on the GPU, and the kernels that change it and sum over it.
//!
//! # What runs on the GPU
//!
//! A trajectory's cost is its passes over the `2ⁿ` amplitudes: applying a matrix to one or two
//! qubits, and summing over the state (the local state of the qubits a measurement or a noise step
//! acts on, and expectations at the end). Those passes are the same arithmetic on every amplitude,
//! which is what a GPU does well, so they run here, in `kernels.wgsl`. Everything else (which op
//! comes next, the random draws, the conditions) stays on the CPU, which reads back only a few
//! numbers per sum.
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
//! # Sums that come out the same every time
//!
//! `reduce` sums, for every term `k`, ten complex numbers: the upper triangle of the local state
//! `σ[x][y] = Σ v(x, rest)·v(y, rest)*` of one or two qubits, or the terms of a Pauli expectation.
//! The work is cut the same way whatever the state's size: `REDUCE_WORKGROUPS` workgroups of
//! `REDUCE_WORKGROUP_SIZE` threads; each thread adds its terms in order, each workgroup adds its
//! threads in a fixed tree, and the CPU adds the workgroups' partial sums in order, in `f64`. No
//! step depends on timing, so the same state gives the same sum, bit for bit, every time: what
//! makes a run depend only on its seed.
//!
//! # Precision
//!
//! WGSL, the GPU's shading language, has no 64-bit floats, so amplitudes are `f32`, with a relative
//! rounding of about `6·10⁻⁸` per operation where the library has `10⁻¹⁶`. Two things keep that
//! from building up:
//!
//! - Every measurement and state-dependent noise step divides by the norm the sum just measured
//!   (`engine.rs`), so the state is put back to norm one at each of them instead of drifting.
//! - Sums are finished in `f64`, and each thread adds at most about a thousand terms in `f32`
//!   (`REDUCE_WORKGROUPS`).
//!
//! The probabilities that steer a run are then right to about `10⁻⁶`, far below the statistical
//! error of any feasible number of shots (`10⁻³` from a million). The engine's tests compare it
//! with the exact engine within its standard errors.

use std::sync::mpsc;

use quantum_sim::{Complex, Error, Matrix, PauliProduct};

use crate::constants::{APPLY_WORKGROUP_SIZE, REDUCE_WORKGROUPS, REDUCE_WORKGROUP_SIZE};

/// The entries `reduce` sums per term: the upper triangle of a 4×4 matrix. Not tunable.
const TERMS: usize = 10; // ALGORITHM CONSTANT: 4·5/2 entries of a 4×4 upper triangle

/// Bytes of one amplitude on the GPU: two `f32`.
const AMPLITUDE_BYTES: u64 = 8; // ALGORITHM CONSTANT: size of vec2<f32>

/// What `reduce` sums (`Params::mode` in `kernels.wgsl`).
#[derive(Clone, Copy)]
enum Mode {
    LocalOne = 0,
    LocalTwo = 1,
    Pauli = 2,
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
    params: wgpu::Buffer,
    partials: wgpu::Buffer,
    readback: wgpu::Buffer,
    max_state_bytes: u64,
    max_groups: u32,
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
            )
            .replace("{REDUCE_WORKGROUPS}", &REDUCE_WORKGROUPS.to_string());
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("kernels.wgsl"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let storage = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: false },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("state, params, partials"),
            entries: &[
                storage(0),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                storage(2),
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
        let (apply_one, apply_two, reduce) = (
            pipeline("apply_one"),
            pipeline("apply_two"),
            pipeline("reduce"),
        );
        let partial_bytes = u64::from(REDUCE_WORKGROUPS) * TERMS as u64 * AMPLITUDE_BYTES;
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("params"),
            size: PARAMS_BYTES as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let partials = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("partials"),
            size: partial_bytes,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("partials, read back"),
            size: partial_bytes,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Ok(Gpu {
            name: adapter.get_info().name,
            max_state_bytes: limits
                .max_buffer_size
                .min(limits.max_storage_buffer_binding_size),
            max_groups: limits.max_compute_workgroups_per_dimension,
            device,
            queue,
            layout,
            apply_one,
            apply_two,
            reduce,
            params,
            partials,
            readback,
        })
    }

    /// The adapter's name, as the driver reports it.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The most qubits a state may have on this GPU: the largest `n` whose `2ⁿ` amplitudes of 8
    /// bytes fit in one storage buffer. Kernel indices are 32-bit, which allows up to 31.
    pub fn max_qubits(&self) -> usize {
        let amplitudes = self.max_state_bytes / AMPLITUDE_BYTES;
        (amplitudes.max(1).ilog2() as usize).min(31)
    }

    /// `|0…0⟩` on `num_qubits` qubits. Errors beyond [`Gpu::max_qubits`].
    pub fn state(&self, num_qubits: usize) -> Result<GpuState<'_>, Error> {
        let limit = self.max_qubits();
        if num_qubits > limit {
            return Err(Error::TooManyQubits {
                requested: num_qubits,
                limit,
            });
        }
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("state"),
            size: (1u64 << num_qubits) * AMPLITUDE_BYTES,
            usage: wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::COPY_DST
                | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("state"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: self.params.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: self.partials.as_entire_binding(),
                },
            ],
        });
        let state = GpuState {
            gpu: self,
            buffer,
            bind_group,
            num_qubits,
        };
        state.set_to_zero();
        Ok(state)
    }

    /// Run one dispatch of `pipeline` with `params`, over `groups` workgroups laid out in rows.
    fn dispatch(&self, state: &GpuState, pipeline: &wgpu::ComputePipeline, mut params: Params) {
        let threads_per_group = if std::ptr::eq(pipeline, &self.reduce) {
            REDUCE_WORKGROUP_SIZE
        } else {
            APPLY_WORKGROUP_SIZE
        };
        let (x, y) = if std::ptr::eq(pipeline, &self.reduce) {
            (REDUCE_WORKGROUPS, 1)
        } else {
            let groups = params.count.div_ceil(threads_per_group).max(1);
            let x = groups.min(self.max_groups);
            (x, groups.div_ceil(x))
        };
        params.stride = x * threads_per_group;
        self.queue.write_buffer(&self.params, 0, &params.bytes());
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &state.bind_group, &[]);
            pass.dispatch_workgroups(x, y, 1);
        }
        if std::ptr::eq(pipeline, &self.reduce) {
            encoder.copy_buffer_to_buffer(&self.partials, 0, &self.readback, 0, None);
        }
        self.queue.submit([encoder.finish()]);
    }

    /// The partial sums of the last `reduce`, added in order in `f64`: `TERMS` complex numbers.
    fn read_sums(&self) -> [Complex; TERMS] {
        let floats = self.read(&self.readback);
        let mut sums = [Complex::new(0.0, 0.0); TERMS];
        for group in floats.chunks_exact(2 * TERMS) {
            for (j, sum) in sums.iter_mut().enumerate() {
                *sum += Complex::new(f64::from(group[2 * j]), f64::from(group[2 * j + 1]));
            }
        }
        sums
    }

    /// Wait for the GPU, then copy a mappable buffer's `f32`s out.
    fn read(&self, buffer: &wgpu::Buffer) -> Vec<f32> {
        let (sender, receiver) = mpsc::channel();
        buffer.map_async(wgpu::MapMode::Read, .., move |result| {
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
            let bytes = buffer
                .get_mapped_range(..)
                .expect("the buffer was just mapped");
            bytes
                .chunks_exact(4)
                .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
                .collect()
        };
        buffer.unmap();
        floats
    }
}

/// A state vector held by a [`Gpu`].
pub struct GpuState<'g> {
    gpu: &'g Gpu,
    buffer: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    num_qubits: usize,
}

impl GpuState<'_> {
    /// The number of qubits.
    pub fn num_qubits(&self) -> usize {
        self.num_qubits
    }

    /// Back to `|0…0⟩`: every amplitude cleared, then the first set to one.
    pub fn set_to_zero(&self) {
        let mut encoder = self.gpu.device.create_command_encoder(&Default::default());
        encoder.clear_buffer(&self.buffer, 0, None);
        self.gpu.queue.submit([encoder.finish()]);
        self.gpu.queue.write_buffer(
            &self.buffer,
            0,
            &[1.0f32, 0.0].map(f32::to_le_bytes).concat(),
        );
    }

    /// Set the amplitudes, rounded to `f32`. For tests: a run starts from [`GpuState::set_to_zero`].
    /// Panics unless there are `2ⁿ` of them.
    pub fn upload(&self, amplitudes: &[Complex]) {
        assert_eq!(amplitudes.len(), 1 << self.num_qubits, "2ⁿ amplitudes");
        let bytes: Vec<u8> = amplitudes
            .iter()
            .flat_map(|z| [z.re as f32, z.im as f32])
            .flat_map(f32::to_le_bytes)
            .collect();
        self.gpu.queue.write_buffer(&self.buffer, 0, &bytes);
    }

    /// The amplitudes, in `f64`. For tests and small states: it copies the whole state back.
    pub fn download(&self) -> Vec<Complex> {
        let size = self.buffer.size();
        let staging = self.gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("state, read back"),
            size,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = self.gpu.device.create_command_encoder(&Default::default());
        encoder.copy_buffer_to_buffer(&self.buffer, 0, &staging, 0, None);
        self.gpu.queue.submit([encoder.finish()]);
        self.gpu
            .read(&staging)
            .chunks_exact(2)
            .map(|z| Complex::new(f64::from(z[0]), f64::from(z[1])))
            .collect()
    }

    /// Apply `matrix` (2×2 on one qubit, 4×4 on two, the first listed the more significant bit),
    /// rounded to `f32`. See the module documentation.
    pub fn apply(&self, matrix: &Matrix, qubits: &[usize]) {
        let mut params = Params::with_matrix(matrix);
        match *qubits {
            [q] => {
                params.a = q as u32;
                params.count = 1 << (self.num_qubits - 1);
                self.gpu.dispatch(self, &self.gpu.apply_one, params);
            }
            [a, b] => {
                params.set_pair(a, b);
                params.count = 1 << (self.num_qubits - 2);
                self.gpu.dispatch(self, &self.gpu.apply_two, params);
            }
            _ => unreachable!("every operation acts on one or two qubits, checked when built"),
        }
    }

    /// The state of one or two `qubits` alone, `σ[x][y] = Σ_rest v(x, rest)·v(y, rest)*`, the
    /// first listed the more significant bit, as the library's `kernel::local_state`. Its trace is
    /// the state's norm, one up to rounding.
    pub fn local_state(&self, qubits: &[usize]) -> Matrix {
        let mut params = Params::default();
        let pairs: &[(usize, usize)] = match *qubits {
            [q] => {
                params.mode = Mode::LocalOne as u32;
                params.a = q as u32;
                params.count = 1 << (self.num_qubits - 1);
                &[(0, 0), (0, 1), (1, 1)]
            }
            [a, b] => {
                params.mode = Mode::LocalTwo as u32;
                params.set_pair(a, b);
                params.count = 1 << (self.num_qubits - 2);
                &[
                    (0, 0),
                    (0, 1),
                    (0, 2),
                    (0, 3),
                    (1, 1),
                    (1, 2),
                    (1, 3),
                    (2, 2),
                    (2, 3),
                    (3, 3),
                ]
            }
            _ => unreachable!("every operation acts on one or two qubits, checked when built"),
        };
        self.gpu.dispatch(self, &self.gpu.reduce, params);
        let sums = self.gpu.read_sums();
        let mut m = Matrix::zeros(1 << qubits.len());
        for (&(x, y), &total) in pairs.iter().zip(&sums) {
            m.set(x, y, total);
            m.set(y, x, total.conj());
        }
        m
    }

    /// `⟨ψ|P|ψ⟩ / ⟨ψ|ψ⟩` for a Pauli product, by the library's formula
    /// `Σ_k ψ(k ⊕ flips)*·factor(k)·ψ(k)` (`State::expectation`), divided by the norm summed in
    /// the same pass.
    ///
    /// The kernel needs the factor as numbers: `factor(k) = i^m·(−1)^(parity of k & signs)`, with
    /// `i^m = factor(0)`, and bit `j` of `signs` set exactly when `factor(2ʲ) = −factor(0)`, since
    /// the sign depends on each set bit separately.
    pub fn expectation(&self, observable: &PauliProduct) -> f64 {
        let first = observable.factor(0);
        let powers = [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)];
        let phase = powers
            .iter()
            .position(|&(re, im)| first == Complex::new(re, im))
            .expect("a Pauli product's factor is a power of i");
        let signs = (0..self.num_qubits)
            .filter(|&j| observable.factor(1 << j) == -first)
            .fold(0u32, |s, j| s | (1 << j));
        let params = Params {
            mode: Mode::Pauli as u32,
            count: 1 << self.num_qubits,
            flips: observable.flips() as u32,
            signs,
            phase: phase as u32,
            ..Params::default()
        };
        self.gpu.dispatch(self, &self.gpu.reduce, params);
        let sums = self.gpu.read_sums();
        sums[0].re / sums[1].re
    }
}

/// The kernels' parameters, laid out as `Params` in `kernels.wgsl`: 32 `f32` of matrix, then 12
/// `u32`.
#[derive(Clone, Copy, Default)]
struct Params {
    m: [f32; 32],
    count: u32,
    a: u32,
    b: u32,
    lo: u32,
    hi: u32,
    stride: u32,
    mode: u32,
    flips: u32,
    signs: u32,
    phase: u32,
}

/// Bytes of `Params`: 32 `f32` and 12 `u32` (two of them padding to a multiple of 16, as a
/// uniform buffer's layout requires).
const PARAMS_BYTES: usize = 32 * 4 + 12 * 4; // ALGORITHM CONSTANT: layout of `Params`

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

    fn set_pair(&mut self, a: usize, b: usize) {
        self.a = a as u32;
        self.b = b as u32;
        self.lo = a.min(b) as u32;
        self.hi = a.max(b) as u32;
    }

    fn bytes(&self) -> Vec<u8> {
        let words = [
            self.count,
            self.a,
            self.b,
            self.lo,
            self.hi,
            self.stride,
            self.mode,
            self.flips,
            self.signs,
            self.phase,
            0,
            0,
        ];
        let mut bytes: Vec<u8> = self.m.iter().flat_map(|f| f.to_le_bytes()).collect();
        bytes.extend(words.iter().flat_map(|w| w.to_le_bytes()));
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
