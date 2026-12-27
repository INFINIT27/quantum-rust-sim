// The GPU engine's kernels: a 2×2 or 4×4 matrix applied to chosen qubits of the state, sums
// over the state, and the choices a run makes from those sums (an outcome, a noise operator). Each is derived in `kernels.rs`, next to the code that dispatches it; the
// `{NAME}` placeholders are filled from `constants.rs` when the shader is built.
//
// An amplitude is a `vec2<f32>`: `.x` the real part, `.y` the imaginary part. The state is cut into
// chunks of 2^L amplitudes, one buffer each: qubit q < L is bit q of an amplitude's place in its
// chunk, and qubit q ≥ L is bit q − L of the chunk's number. A dispatch binds up to four chunks,
// `s0` to `s3`, and `Params` says where each amplitude a thread works on lives.

const APPLY_SIZE: u32 = {APPLY_WORKGROUP_SIZE}u;
const REDUCE_SIZE: u32 = {REDUCE_WORKGROUP_SIZE}u;
// The ten entries of a sum: the upper triangle of a 4×4 local state. Not tunable.
const TERMS: u32 = 10u;
// Where `decided` keeps the chosen matrix: after the record's two words. Not tunable.
const MATRIX_AT: u32 = 2u;
// What `decide` decides (`pick.x`). Not tunable.
const MEASURE: u32 = 0u;
const RESET: u32 = 1u;
const KRAUS: u32 = 2u;

struct Params {
    // The matrix, row-major, entry (r, c) at r·4 + c, two complex numbers per vec4.
    m: array<vec4<f32>, 8>,
    // Member x of a thread's group (x = 0..size): the bound chunk it is in, and the bits it adds
    // to the group's base place in that chunk.
    slot: vec4<u32>,
    off: vec4<u32>,
    // How many groups the kernel visits.
    count: u32,
    // Threads per row of a two-dimensional dispatch.
    stride: u32,
    // How many of the gate's qubits are local (0, 1 or 2): a zero is inserted at `lo`, then `hi`.
    nloc: u32,
    // Members per group: 2 for one qubit, 4 for two.
    size: u32,
    lo: u32,
    hi: u32,
    // What `reduce` sums: 0, the local state of the group's qubits; 1, a Pauli expectation.
    mode: u32,
    // The Pauli product within a chunk: the bits it flips, the bits whose value gives a sign, and
    // the power of i (the chunk's own signs folded in).
    flips: u32,
    signs: u32,
    phase: u32,
    // Where `reduce` writes its workgroups' sums: after `out` earlier dispatches' worth. For
    // `decide`, how many sums it adds up.
    out: u32,
    // Where `apply` reads its matrix: 0, from `m`; 1, the one `decide` chose.
    matrix_from: u32,
    // For `decide`: the draws (the outcome's, the readout's) and the readout's flip probabilities
    // from 0 and from 1.
    draw: vec4<f32>,
    // For `decide`: what it decides, the classical bit it records, and the channel's first
    // operator in `operators` and how many it has.
    pick: vec4<u32>,
}

@group(0) @binding(0) var<storage, read_write> s0: array<vec2<f32>>;
@group(0) @binding(1) var<storage, read_write> s1: array<vec2<f32>>;
@group(0) @binding(2) var<storage, read_write> s2: array<vec2<f32>>;
@group(0) @binding(3) var<storage, read_write> s3: array<vec2<f32>>;
@group(0) @binding(4) var<uniform> p: Params;
@group(0) @binding(5) var<storage, read_write> partials: array<vec2<f32>>;
// The record's 64 bits in words 0 and 1, then the matrix `decide` chose, as the bits of its f32s.
@group(0) @binding(6) var<storage, read_write> decided: array<u32>;
// The program's noise operators: for each, K then K†K, 16 entries each (r·4 + c).
@group(0) @binding(7) var<storage, read> operators: array<vec2<f32>>;

var<workgroup> scratch: array<array<vec2<f32>, TERMS>, REDUCE_SIZE>;

fn load(slot: u32, i: u32) -> vec2<f32> {
    switch slot {
        case 0u: { return s0[i]; }
        case 1u: { return s1[i]; }
        case 2u: { return s2[i]; }
        default: { return s3[i]; }
    }
}

fn store(slot: u32, i: u32, v: vec2<f32>) {
    switch slot {
        case 0u: { s0[i] = v; }
        case 1u: { s1[i] = v; }
        case 2u: { s2[i] = v; }
        default: { s3[i] = v; }
    }
}

fn entry(r: u32, c: u32) -> vec2<f32> {
    let i = r * 4u + c;
    if (p.matrix_from == 1u) {
        let at = MATRIX_AT + 2u * i;
        return vec2<f32>(bitcast<f32>(decided[at]), bitcast<f32>(decided[at + 1u]));
    }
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

// Group k's base place in a chunk: k with a zero inserted at each local qubit of the gate, the
// lower first, so the higher one's position is still the qubit's own.
fn base_of(k: u32) -> u32 {
    var b = k;
    if (p.nloc > 0u) {
        b = insert_zero(b, p.lo);
    }
    if (p.nloc > 1u) {
        b = insert_zero(b, p.hi);
    }
    return b;
}

// A one-qubit gate on its pairs and a two-qubit gate on its quadruples. Two entry points of fixed
// size rather than one that reads the size, so the compiler can unroll the loops and keep the
// members in registers: the passes over the state are most of a run's time.
@compute @workgroup_size(APPLY_SIZE)
fn apply_one(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = id.x + id.y * p.stride;
    if (k >= p.count) {
        return;
    }
    let base = base_of(k);
    let i0 = base | p.off.x;
    let i1 = base | p.off.y;
    let x = load(p.slot.x, i0);
    let y = load(p.slot.y, i1);
    store(p.slot.x, i0, cmul(entry(0u, 0u), x) + cmul(entry(0u, 1u), y));
    store(p.slot.y, i1, cmul(entry(1u, 0u), x) + cmul(entry(1u, 1u), y));
}

@compute @workgroup_size(APPLY_SIZE)
fn apply_two(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = id.x + id.y * p.stride;
    if (k >= p.count) {
        return;
    }
    let base = base_of(k);
    var w: array<vec2<f32>, 4>;
    for (var c = 0u; c < 4u; c++) {
        w[c] = load(p.slot[c], base | p.off[c]);
    }
    for (var r = 0u; r < 4u; r++) {
        var s = vec2<f32>(0.0, 0.0);
        for (var c = 0u; c < 4u; c++) {
            s += cmul(entry(r, c), w[c]);
        }
        store(p.slot[r], base | p.off[r], s);
    }
}

// The terms group k adds to the sum `reduce` computes.
fn terms_of(k: u32) -> array<vec2<f32>, TERMS> {
    var t: array<vec2<f32>, TERMS>;
    if (p.mode == 0u) {
        // The local state: w[r]·w[c]* over the upper triangle, row by row. For one qubit that is
        // |w0|², w0·w1*, |w1|². Fixed sizes, so the loops unroll (as in `apply_one`, `apply_two`).
        let base = base_of(k);
        if (p.size == 2u) {
            let v0 = load(p.slot.x, base | p.off.x);
            let v1 = load(p.slot.y, base | p.off.y);
            t[0] = vec2<f32>(dot(v0, v0), 0.0);
            t[1] = cmul(v0, conj(v1));
            t[2] = vec2<f32>(dot(v1, v1), 0.0);
        } else {
            var w: array<vec2<f32>, 4>;
            for (var c = 0u; c < 4u; c++) {
                w[c] = load(p.slot[c], base | p.off[c]);
            }
            var n = 0u;
            for (var r = 0u; r < 4u; r++) {
                for (var c = r; c < 4u; c++) {
                    t[n] = cmul(w[r], conj(w[c]));
                    n++;
                }
            }
        }
    } else {
        // A Pauli product: ψ(k ⊕ flips)*·factor(k)·ψ(k), and |ψ(k)|² for the norm. The partner
        // lives in slot `slot.y`: the chunk the product's global flips lead to. The factor is
        // i^phase·(−1)^(parity of k & signs) = i^(phase + 2·parity).
        var powers = array<vec2<f32>, 4>(
            vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0), vec2<f32>(-1.0, 0.0), vec2<f32>(0.0, -1.0)
        );
        let v = load(0u, k);
        let parity = countOneBits(k & p.signs) & 1u;
        let factor = powers[(p.phase + 2u * parity) % 4u];
        t[0] = cmul(conj(load(p.slot.y, k ^ p.flips)), cmul(factor, v));
        t[1] = vec2<f32>(dot(v, v), 0.0);
    }
    return t;
}

@compute @workgroup_size(REDUCE_SIZE)
fn reduce(
    @builtin(local_invocation_id) lid: vec3<u32>,
    @builtin(workgroup_id) wid: vec3<u32>,
    @builtin(num_workgroups) groups: vec3<u32>,
) {
    // Thread j of workgroup g takes terms g·REDUCE_SIZE + j, then every REDUCE_SIZE·groups
    // further on, in order.
    var acc: array<vec2<f32>, TERMS>;
    for (var k = wid.x * REDUCE_SIZE + lid.x; k < p.count; k += REDUCE_SIZE * groups.x) {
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
        let at = (p.out * groups.x + wid.x) * TERMS;
        for (var j = 0u; j < TERMS; j++) {
            partials[at + j] = scratch[0][j];
        }
    }
}

// Entry (r, c) of an n×n local state from the upper triangle `reduce` summed, row by row: row r
// starts after r·n − r(r − 1)/2 entries. Below the diagonal, the conjugate of its mirror.
fn sigma(t: array<vec2<f32>, TERMS>, n: u32, r: u32, c: u32) -> vec2<f32> {
    let lo = min(r, c);
    let hi = max(r, c);
    let v = t[lo * n - lo * (lo - 1u) / 2u + hi - lo];
    return select(v, conj(v), r > c);
}

fn choose(r: u32, c: u32, z: vec2<f32>) {
    let at = MATRIX_AT + 2u * (r * 4u + c);
    decided[at] = bitcast<u32>(z.x);
    decided[at + 1u] = bitcast<u32>(z.y);
}

// Re Tr(A·σ) for the operator product A = K†K of operator `k`.
fn weight(t: array<vec2<f32>, TERMS>, n: u32, k: u32) -> f32 {
    var w = 0.0;
    for (var i = 0u; i < n; i++) {
        for (var j = 0u; j < n; j++) {
            w += cmul(operators[k * 32u + 16u + i * 4u + j], sigma(t, n, j, i)).x;
        }
    }
    return w;
}

// Add up the last `p.out` sums `reduce` left, of `p.count` workgroups each, then decide from them, in `engine.rs`'s formulas:
// a measurement's outcome (and what is recorded) or which noise operator acts. The matrix that
// carries the decision out, renormalised, goes into `decided` for the next `apply`.
@compute @workgroup_size(REDUCE_SIZE)
fn decide(@builtin(local_invocation_id) lid: vec3<u32>) {
    var acc: array<vec2<f32>, TERMS>;
    for (var g = lid.x; g < p.out * p.count; g += REDUCE_SIZE) {
        for (var j = 0u; j < TERMS; j++) {
            acc[j] += partials[g * TERMS + j];
        }
    }
    scratch[lid.x] = acc;
    for (var span = REDUCE_SIZE / 2u; span > 0u; span = span / 2u) {
        workgroupBarrier();
        if (lid.x < span) {
            for (var j = 0u; j < TERMS; j++) {
                scratch[lid.x][j] += scratch[lid.x + span][j];
            }
        }
    }
    if (lid.x != 0u) {
        return;
    }
    let t = scratch[0];
    let n = p.size;
    for (var i = 0u; i < 16u; i++) {
        choose(i / 4u, i % 4u, vec2<f32>(0.0, 0.0));
    }
    if (p.pick.x == KRAUS) {
        // Operator k with probability Tr(K†K·σ)/Tr σ: the first whose running total passes
        // u·Tr σ, else the last that can happen at all. Then K/√Tr(K†K·σ).
        var norm = 0.0;
        for (var x = 0u; x < n; x++) {
            norm += sigma(t, n, x, x).x;
        }
        var total = 0.0;
        var chosen = p.pick.w;
        var last = 0u;
        for (var k = 0u; k < p.pick.w; k++) {
            let w = weight(t, n, p.pick.z + k);
            if (w > 0.0) {
                last = k;
            }
            total += w;
            if (chosen == p.pick.w && p.draw.x * norm < total) {
                chosen = k;
            }
        }
        if (chosen == p.pick.w) {
            chosen = last;
        }
        let k = p.pick.z + chosen;
        let s = 1.0 / sqrt(weight(t, n, k));
        for (var i = 0u; i < 16u; i++) {
            choose(i / 4u, i % 4u, s * operators[k * 32u + i]);
        }
        return;
    }
    // A measurement: P(1) = σ₁₁/(σ₀₀ + σ₁₁), the kept half divided by √P. A reset then turns a 1
    // into a 0: X·diag(0, s) moves the amplitude of |1⟩ to |0⟩.
    let p0 = t[0].x;
    let p1 = t[2].x;
    let truth = p.draw.x < p1 / (p0 + p1);
    let s = vec2<f32>(1.0 / sqrt(select(p0, p1, truth)), 0.0);
    if (!truth) {
        choose(0u, 0u, s);
    } else if (p.pick.x == RESET) {
        choose(0u, 1u, s);
    } else {
        choose(1u, 1u, s);
    }
    if (p.pick.x == MEASURE) {
        // Recorded wrongly when the readout's draw falls below the flip probability.
        let recorded = truth != (p.draw.y < select(p.draw.z, p.draw.w, truth));
        let word = p.pick.y / 32u;
        let bit = 1u << (p.pick.y % 32u);
        decided[word] = select(decided[word] & ~bit, decided[word] | bit, recorded);
    }
}
