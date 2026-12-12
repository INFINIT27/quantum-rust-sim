// The GPU engine's kernels: a 2×2 or 4×4 matrix applied to chosen qubits of the state, and sums
// over the state. Each is derived in `kernels.rs`, next to the code that dispatches it; the
// `{NAME}` placeholders are filled from `constants.rs` when the shader is built.
//
// An amplitude is a `vec2<f32>`: `.x` the real part, `.y` the imaginary part. Qubit `q` is bit `q`
// of an amplitude's index, as in the library.

const APPLY_SIZE: u32 = {APPLY_WORKGROUP_SIZE}u;
const REDUCE_SIZE: u32 = {REDUCE_WORKGROUP_SIZE}u;
const REDUCE_GROUPS: u32 = {REDUCE_WORKGROUPS}u;
// The ten entries of a sum: the upper triangle of a 4×4 local state. Not tunable.
const TERMS: u32 = 10u;

struct Params {
    // The matrix, row-major, entry (r, c) at r·4 + c, two complex numbers per vec4.
    m: array<vec4<f32>, 8>,
    // How many pairs, quadruples or amplitudes the kernel visits.
    count: u32,
    // The qubit of a one-qubit kernel, or the more significant qubit of a two-qubit one.
    a: u32,
    // The less significant qubit of a two-qubit kernel.
    b: u32,
    // min(a, b) and max(a, b).
    lo: u32,
    hi: u32,
    // Threads per row of a two-dimensional dispatch.
    stride: u32,
    // What `reduce` sums: 0, one qubit's local state; 1, two qubits'; 2, a Pauli expectation.
    mode: u32,
    // The Pauli product: the bits it flips, the bits whose value gives a sign, and the power of i.
    flips: u32,
    signs: u32,
    phase: u32,
    pad0: u32,
    pad1: u32,
}

@group(0) @binding(0) var<storage, read_write> state: array<vec2<f32>>;
@group(0) @binding(1) var<uniform> p: Params;
@group(0) @binding(2) var<storage, read_write> partials: array<vec2<f32>>;

var<workgroup> scratch: array<array<vec2<f32>, TERMS>, REDUCE_SIZE>;

fn entry(r: u32, c: u32) -> vec2<f32> {
    let i = r * 4u + c;
    let v = p.m[i / 2u];
    return select(v.zw, v.xy, i % 2u == 0u);
}

fn cmul(x: vec2<f32>, y: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(x.x * y.x - x.y * y.y, x.x * y.y + x.y * y.x);
}

fn conj(x: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(x.x, -x.y);
}

// The k-th index whose bit `bit` is clear: k with a zero inserted at `bit`.
fn insert_zero(k: u32, bit: u32) -> u32 {
    let low = k & ((1u << bit) - 1u);
    return ((k >> bit) << (bit + 1u)) | low;
}

// The four indices of quadruple k, in the matrix's order: bit a is the more significant.
fn quad(k: u32) -> array<u32, 4> {
    let base = insert_zero(insert_zero(k, p.lo), p.hi);
    let ma = 1u << p.a;
    let mb = 1u << p.b;
    return array<u32, 4>(base, base | mb, base | ma, base | ma | mb);
}

@compute @workgroup_size(APPLY_SIZE)
fn apply_one(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = id.x + id.y * p.stride;
    if (k >= p.count) {
        return;
    }
    let i0 = insert_zero(k, p.a);
    let i1 = i0 | (1u << p.a);
    let x = state[i0];
    let y = state[i1];
    state[i0] = cmul(entry(0u, 0u), x) + cmul(entry(0u, 1u), y);
    state[i1] = cmul(entry(1u, 0u), x) + cmul(entry(1u, 1u), y);
}

@compute @workgroup_size(APPLY_SIZE)
fn apply_two(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = id.x + id.y * p.stride;
    if (k >= p.count) {
        return;
    }
    var idx = quad(k);
    var w: array<vec2<f32>, 4>;
    for (var c = 0u; c < 4u; c++) {
        w[c] = state[idx[c]];
    }
    for (var r = 0u; r < 4u; r++) {
        var s = vec2<f32>(0.0, 0.0);
        for (var c = 0u; c < 4u; c++) {
            s += cmul(entry(r, c), w[c]);
        }
        state[idx[r]] = s;
    }
}

// The terms term k adds to the sum `reduce` computes.
fn terms_of(k: u32) -> array<vec2<f32>, TERMS> {
    var t: array<vec2<f32>, TERMS>;
    if (p.mode == 0u) {
        // One qubit: |v0|², v0·v1*, |v1|², at (0,0), (0,1), (1,1).
        let i0 = insert_zero(k, p.a);
        let v0 = state[i0];
        let v1 = state[i0 | (1u << p.a)];
        t[0] = vec2<f32>(dot(v0, v0), 0.0);
        t[1] = cmul(v0, conj(v1));
        t[2] = vec2<f32>(dot(v1, v1), 0.0);
    } else if (p.mode == 1u) {
        // Two qubits: w[r]·w[c]* over the upper triangle, row by row.
        var idx = quad(k);
        var w: array<vec2<f32>, 4>;
        for (var c = 0u; c < 4u; c++) {
            w[c] = state[idx[c]];
        }
        var n = 0u;
        for (var r = 0u; r < 4u; r++) {
            for (var c = r; c < 4u; c++) {
                t[n] = cmul(w[r], conj(w[c]));
                n++;
            }
        }
    } else {
        // A Pauli product: ψ(k ⊕ flips)*·factor(k)·ψ(k), and |ψ(k)|² for the norm. The factor is
        // i^phase·(−1)^(parity of k & signs) = i^(phase + 2·parity).
        var powers = array<vec2<f32>, 4>(
            vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0), vec2<f32>(-1.0, 0.0), vec2<f32>(0.0, -1.0)
        );
        let v = state[k];
        let parity = countOneBits(k & p.signs) & 1u;
        let factor = powers[(p.phase + 2u * parity) % 4u];
        t[0] = cmul(conj(state[k ^ p.flips]), cmul(factor, v));
        t[1] = vec2<f32>(dot(v, v), 0.0);
    }
    return t;
}

@compute @workgroup_size(REDUCE_SIZE)
fn reduce(
    @builtin(local_invocation_id) lid: vec3<u32>,
    @builtin(workgroup_id) wid: vec3<u32>,
) {
    // Thread j of workgroup g takes terms g·REDUCE_SIZE + j, then every REDUCE_SIZE·REDUCE_GROUPS
    // further on, in order.
    var acc: array<vec2<f32>, TERMS>;
    for (var k = wid.x * REDUCE_SIZE + lid.x; k < p.count; k += REDUCE_SIZE * REDUCE_GROUPS) {
        let t = terms_of(k);
        for (var j = 0u; j < TERMS; j++) {
            acc[j] += t[j];
        }
    }
    scratch[lid.x] = acc;
    // A tree: halve the active threads each step, each adding the one half a span above it.
    for (var span = REDUCE_SIZE / 2u; span > 0u; span = span / 2u) {
        workgroupBarrier();
        if (lid.x < span) {
            for (var j = 0u; j < TERMS; j++) {
                scratch[lid.x][j] += scratch[lid.x + span][j];
            }
        }
    }
    if (lid.x == 0u) {
        for (var j = 0u; j < TERMS; j++) {
            partials[wid.x * TERMS + j] = scratch[0][j];
        }
    }
}
