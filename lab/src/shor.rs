//! The classical half of Shor's algorithm: from a measured outcome to the period, and from the
//! period to the factors.
//!
//! # What the quantum half hands over
//!
//! Phase estimation of `U|y⟩ = |a·y mod N⟩` with `t` counting qubits measures an integer `m` with
//! `m / 2ᵗ ≈ s/r`, where `r` is the period of `aˣ mod N` and `s` is a random integer from `0` to
//! `r − 1`. The example `shor15.qsim` derives why, for `N = 15`, `a = 7`.
//!
//! # From `m` to `r`: continued fractions
//!
//! Any fraction `m / 2ᵗ` can be written as `c₀ + 1/(c₁ + 1/(c₂ + …))`. The terms come from Euclid's
//! algorithm: `cₖ` is the quotient at step `k` of dividing `2ᵗ` and `m` repeatedly. Cutting the
//! expansion after `k` terms gives the **convergents** `hₖ/kₖ`, with
//!
//! ```text
//! hₖ = cₖ·hₖ₋₁ + hₖ₋₂,   kₖ = cₖ·kₖ₋₁ + kₖ₋₂,   starting from h₋₁ = 1, k₋₁ = 0, h₋₂ = 0, k₋₂ = 1
//! ```
//!
//! (the recurrence follows by induction on the number of terms). A theorem of number theory
//! (Legendre's) says that a fraction `s/r` closer to `x` than `1/(2r²)` is a convergent of `x`.
//! Phase estimation with enough counting qubits (`2ᵗ ≥ N²`) lands that close, so `s/r` is among
//! the convergents of `m / 2ᵗ`. With fewer qubits, an exact period still shows up whenever `r`
//! divides `2ᵗ`, as in the example.
//!
//! A convergent comes out in lowest terms. If `s` and `r` share a factor `g`, its denominator is
//! `r/g`, not `r`, so each denominator `d` is tried with a few multiples, `d, 2d, …` up to
//! `SHOR_MAX_MULTIPLE · d` and no further than `N`. The first that satisfies `aʳ = 1 mod N` is
//! the period. Only a few: trying every
//! multiple of a small `d` would search all exponents up to `N` classically, which finds any
//! period whatever the measurement said, and so would prove nothing about the quantum part. A
//! convergent with numerator 0, or denominator 1, stands for a phase of 0 and says nothing about
//! `r`, so it is skipped.
//!
//! An exponent `e` with `aᵉ = 1` is a multiple of the period: dividing `e` by `r` leaves a
//! remainder `ρ < r` with `a^ρ = aᵉ·(aʳ)^(−q) = 1`, so `ρ = 0` by the minimality of `r`. So the
//! period is found from any such `e` by dividing out each prime factor `p` of `e` while
//! `a^(e/p) = 1` still holds ([`smallest_exponent_dividing`]).
//!
//! # From `r` to the factors
//!
//! `aʳ = 1 mod N` means `N` divides `aʳ − 1`. If `r` is even,
//! `aʳ − 1 = (a^(r/2) − 1)(a^(r/2) + 1)`. `N` does not divide `a^(r/2) − 1`, because `r` is the smallest exponent giving 1. If it does not
//! divide `a^(r/2) + 1` either (that is, `a^(r/2) ≠ −1 mod N`), then `N`'s prime factors are split
//! between the two brackets. So `gcd(a^(r/2) − 1, N)` is a factor of `N` other than 1 and `N`. An
//! odd `r`, or `a^(r/2) = −1`, means trying another `a`.
//!
//! # The quantum half for any `N`
//!
//! [`program`] writes Shor's circuit for a chosen `N` and `a`. It takes `c_mult_mod` from the
//! language's library (`use arithmetic.c_mult_mod`): multiplication by a constant mod `N`, built
//! from adders that hold numbers as phases, each derived in the library module. Then phase
//! estimation, with one counting qubit used again for every bit of `m` ([`counting_round`]).
//! What it works out classically, before the circuit runs, are the constants each round
//! multiplies by: `A = a^(2^p) mod N` by squaring `p` times, and `A⁻¹ mod N` ([`mod_inverse`]).
//! Every real implementation of Shor's algorithm does the same: those numbers depend only on `a`
//! and `N`, not on the period.
//!
//! # Reading the phase with one counting qubit
//!
//! Phase estimation with `t` counting qubits leaves qubit `k` turned by `2π·φ·2ᵏ`, where `φ` is
//! the phase of `U` (`φ = s/r`). The inverse Fourier transform then reads `m`, with `m/2ᵗ` close
//! to `φ`. Write `m = m₀ + 2m₁ + 4m₂ + …`. The qubit of `U^(2^(t−1))` holds `π·m₀` alone, the
//! one of `U^(2^(t−2))` holds `π·m₁ + (π/2)·m₀`, and so on: the qubit for bit `l` holds `π·mₗ`
//! plus `π·mᵢ/2^(l−i)` for each lower bit `i`.
//!
//! The inverse transform takes those extra turns off with phases controlled by qubits that
//! already hold their bits, and measures each qubit right after. A phase controlled by a qubit
//! that is measured next is the same as measuring it first and applying the phase only if it
//! read 1. The gate is diagonal in that qubit's 0/1 basis, so it cannot change what is read
//! there, and once it is read, "controlled by it" means "if it read 1". So the counting qubits
//! never need to exist together. One qubit does every round, highest power first:
//!
//! ```text
//! c.h; U^(2^(t−1−l)) controlled by c; when mᵢ { c.phase(−π/2^(l−i)) } for each i < l;
//! c.h => m[l]; c.reset
//! ```
//!
//! The answer's distribution is exactly that of `t` counting qubits, with `t − 1` fewer qubits:
//! `2n + 3` in all for `N` of `n` bits (13 for 21) instead of `3n + 2`.

use quantum_sim::Outcomes;

use crate::constants::{SHOR_MAX_MULTIPLE, SHOR_MAX_WORK_BITS};

/// The greatest common divisor, by Euclid's algorithm.
pub fn gcd(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

/// `baseᵉˣᵖ mod modulus`, by repeated squaring: `bᵉ` is `(b²)^(e/2)`, times `b` when `e` is odd.
/// Products are taken in `u128`, so no `u64` modulus overflows.
pub fn mod_pow(base: u64, exponent: u64, modulus: u64) -> u64 {
    if modulus == 1 {
        return 0;
    }
    let m = u128::from(modulus);
    let (mut result, mut b, mut e) = (1u128, u128::from(base) % m, exponent);
    while e > 0 {
        if e & 1 == 1 {
            result = result * b % m;
        }
        b = b * b % m;
        e >>= 1;
    }
    result as u64
}

/// The convergents `(h, k)` of `numerator / denominator`, in order. See the module documentation.
pub fn convergents(numerator: u64, denominator: u64) -> Vec<(u64, u64)> {
    let (mut p, mut q) = (numerator, denominator);
    let (mut h, mut h_prev) = (1u64, 0u64);
    let (mut k, mut k_prev) = (0u64, 1u64);
    let mut all = Vec::new();
    while q != 0 {
        let c = p / q;
        (h, h_prev) = (c.saturating_mul(h).saturating_add(h_prev), h);
        (k, k_prev) = (c.saturating_mul(k).saturating_add(k_prev), k);
        all.push((h, k));
        (p, q) = (q, p % q);
    }
    all
}

/// Why `n` and `a` cannot be used, if they cannot: `n` must be at least 3 and odd, `a` between 2
/// and `n − 2`, and `a` must share no factor with `n` (if it does, the gcd is already a factor and
/// no period is needed).
pub fn check_inputs(n: u64, a: u64) -> Result<(), String> {
    if n < 3 || n.is_multiple_of(2) {
        return Err(format!(
            "N = {n}: Shor's algorithm needs an odd N of at least 3."
        ));
    }
    if a < 2 || a > n - 2 {
        return Err(format!(
            "a = {a}: choose a between 2 and N − 2 = {}.",
            n - 2
        ));
    }
    let shared = gcd(a, n);
    if shared != 1 {
        return Err(format!(
            "gcd({a}, {n}) = {shared}: a already shares a factor with N, so {n} = {shared} × {}, \
             no period needed. Choose an a with no common factor.",
            n / shared
        ));
    }
    Ok(())
}

/// The period read from outcome `m` of `t` counting bits, for `aˣ mod n`: the convergent of
/// `m / 2ᵗ` it came from, and the period: the first multiple of the convergent's denominator, at
/// most `SHOR_MAX_MULTIPLE` times it and at most `n`, with `aʳ = 1 mod n`. `None` for `m = 0`,
/// which says nothing about `r`, or if no convergent leads to a period.
pub fn period_from_outcome(m: u64, t: usize, n: u64, a: u64) -> Option<((u64, u64), u64)> {
    if m == 0 || t >= u64::BITS as usize {
        return None;
    }
    for (s, d) in convergents(m, 1u64 << t) {
        if s == 0 || d < 2 {
            continue;
        }
        if d == 0 || d > n {
            continue;
        }
        for multiple in 1..=SHOR_MAX_MULTIPLE {
            let r = d * multiple;
            if r > n {
                break;
            }
            if mod_pow(a, r, n) == 1 {
                let r = smallest_exponent_dividing(r, n, a);
                return Some(((s, d), r));
            }
        }
    }
    None
}

/// The two factors that period `r` of `aˣ mod n` gives, smaller first, or `None` if it gives none
/// (odd `r`, or `a^(r/2) = −1 mod n`). See the module documentation.
pub fn factors_from_period(r: u64, n: u64, a: u64) -> Option<(u64, u64)> {
    if !r.is_multiple_of(2) {
        return None;
    }
    let half = mod_pow(a, r / 2, n);
    if half == n - 1 {
        return None;
    }
    let p = gcd(half + n - 1, n); // half − 1, kept non-negative
    let p = if p == 1 || p == n {
        gcd(half + 1, n)
    } else {
        p
    };
    (p != 1 && p != n).then(|| (p.min(n / p), p.max(n / p)))
}

/// The smallest `r` dividing `e` with `aʳ = 1 mod n`, given `aᵉ = 1 mod n`: `e` with each prime
/// factor divided out while the power stays 1. That is the period, since every exponent giving 1
/// is a multiple of it (see the module documentation).
pub fn smallest_exponent_dividing(mut e: u64, n: u64, a: u64) -> u64 {
    let mut p = 2;
    let mut rest = e;
    while p * p <= rest {
        if rest.is_multiple_of(p) {
            while rest.is_multiple_of(p) {
                rest /= p;
            }
            while e.is_multiple_of(p) && mod_pow(a, e / p, n) == 1 {
                e /= p;
            }
        }
        p += 1;
    }
    if rest > 1 && e.is_multiple_of(rest) && mod_pow(a, e / rest, n) == 1 {
        e /= rest;
    }
    e
}

/// What one outcome gives.
#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    /// The outcome, as an integer: classical bit `b` is worth `2ᵇ`.
    pub outcome: u64,
    /// Its probability.
    pub probability: f64,
    /// The convergent of `outcome / 2ᵗ` the period came from, and the period.
    pub period: Option<((u64, u64), u64)>,
    /// The factors the period gives.
    pub factors: Option<(u64, u64)>,
}

/// The answer a run gives: every distinct pair of factors any of its outcomes found, smaller pair
/// first. One pair when `N` is a product of two primes, as 15 is; an `N` with more prime factors
/// can be split in several ways (`105 = 3 × 35 = 5 × 21`). Empty if no outcome factored `N`.
pub fn factorisations(readings: &[Reading]) -> Vec<(u64, u64)> {
    let mut pairs: Vec<(u64, u64)> = readings.iter().filter_map(|r| r.factors).collect();
    pairs.sort_unstable();
    pairs.dedup();
    pairs
}

/// Every outcome of a run, read as Shor's algorithm's counting register (all its bits, bit `b`
/// worth `2ᵇ`), for `aˣ mod n`; most likely first.
pub fn readings(outcomes: &Outcomes, n: u64, a: u64) -> Vec<Reading> {
    let mut all: Vec<Reading> = outcomes
        .probabilities
        .iter()
        .filter(|&(_, &p)| p > 0.0)
        .map(|(&m, &probability)| {
            let period = period_from_outcome(m, outcomes.num_bits, n, a);
            Reading {
                outcome: m,
                probability,
                period,
                factors: period.and_then(|(_, r)| factors_from_period(r, n, a)),
            }
        })
        .collect();
    all.sort_by(|x, y| {
        y.probability
            .total_cmp(&x.probability)
            .then(x.outcome.cmp(&y.outcome))
    });
    all
}

/// The `x` with `a·x = 1 mod n`, or `None` if `a` and `n` share a factor, when there is none.
///
/// Euclid's algorithm divides repeatedly: `rₖ₊₁ = rₖ₋₁ − qₖ·rₖ`, starting from `r₀ = n`,
/// `r₁ = a`, and ends at `gcd(a, n)`. Track, next to each remainder, a number `sₖ` with
/// `rₖ = sₖ·a (mod n)`: `s₀ = 0` (since `n = 0` mod `n`), `s₁ = 1`, and the same recurrence
/// `sₖ₊₁ = sₖ₋₁ − qₖ·sₖ`, because both sides of `rₖ = sₖ·a` follow it. When the remainder
/// reaching 0 leaves `gcd = 1`, its `s` satisfies `1 = s·a (mod n)`: that `s`, taken mod `n`, is
/// the inverse. If the gcd is `g > 1`, `a·x` is a multiple of `g` for every `x`, never 1 mod `n`.
pub fn mod_inverse(a: u64, n: u64) -> Option<u64> {
    if n < 2 {
        return None;
    }
    let (mut r_prev, mut r) = (i128::from(n), i128::from(a % n));
    let (mut s_prev, mut s) = (0i128, 1i128);
    while r != 0 {
        let q = r_prev / r;
        (r_prev, r) = (r, r_prev - q * r);
        (s_prev, s) = (s, s_prev - q * s);
    }
    (r_prev == 1).then(|| s_prev.rem_euclid(i128::from(n)) as u64)
}

/// The number of bits `n` needs: the `k` with `2^(k−1) ≤ n < 2ᵏ`.
pub fn bits(n: u64) -> usize {
    (u64::BITS - n.leading_zeros()) as usize
}

/// The constant each round of [`program`] multiplies by: round `l` of `t` applies `U^(2^p)` with
/// `p = t − 1 − l` (highest power first), which multiplies by `a^(2^p) mod n`, found by squaring
/// `a` `p` times. Each entry is `(p, A, A⁻¹)`.
pub fn round_constants(n: u64, a: u64, t: usize) -> Vec<(usize, u64, u64)> {
    (0..t)
        .map(|l| {
            let p = t - 1 - l;
            let factor = (0..p).fold(a % n, |acc, _| mod_pow(acc, 2, n));
            let inverse = mod_inverse(factor, n).expect("a shares no factor with n");
            (p, factor, inverse)
        })
        .collect()
}

/// Shor's circuit for `aˣ mod n`, as a program: `c_mult_mod` from the library, then phase
/// estimation of multiplication by `a` mod `n` with `2·bits(n)` counting rounds on one counting
/// qubit, each round's constants written in (see the module documentation). `2^(2·bits(n))` is
/// more than `n²`, so the period is among the convergents of every outcome near a peak. A round
/// whose constant is 1 multiplies by 1 and is left out.
///
/// `Err` says why `n` and `a` cannot be used, or that `n` has more than
/// `SHOR_MAX_WORK_BITS` bits, beyond which the circuit is too large to write out.
pub fn program(n: u64, a: u64) -> Result<String, String> {
    check_inputs(n, a)?;
    let work = bits(n);
    if work > SHOR_MAX_WORK_BITS {
        return Err(format!(
            "N = {n} needs {work} bits; the lab writes Shor's circuit for N of at most \
             {SHOR_MAX_WORK_BITS} bits (N < {}), beyond which it is too large to write out.",
            1u64 << SHOR_MAX_WORK_BITS
        ));
    }
    let t = 2 * work;
    let qubits = 2 * work + 3;
    let mut text = format!(
        "## Shor's algorithm: factor N = {n} with a = {a}, on {qubits} qubits.\n\
         ## Outcomes cluster near multiples of 2^{t}/r; the Shor panel below turns them into \
         the factors of {n}.\n\
         #\n\
         # Written by the lab's Shor panel. Phase estimation of U|y> = |{a}y mod {n}> gives m,\n\
         # {t} bits, with m/2^{t} close to s/r, where r is the period of {a}^x mod {n}. The Shor\n\
         # panel then finds r by continued fractions and the factors by gcd.\n\
         #\n\
         # U is c_mult_mod from the library's arithmetic module (Library, in the toolbar, shows\n\
         # it with its derivation). Its registers:\n\
         # - x, {work} qubits: the work register, y, starting at 1;\n\
         # - b, {} qubits: an accumulator, 0 before and after;\n\
         # - anc: a helper qubit, 0 before and after.\n\
         #\n\
         # One counting qubit, c, reads every bit of m. Phase estimation's inverse Fourier\n\
         # transform measures each counting qubit right after the phases it controls, and a\n\
         # phase controlled by a qubit about to be measured is the same as measuring first and\n\
         # applying the phase if it read 1. So each round puts c into |+>, applies one power of\n\
         # U controlled by c, takes off the turns of the bits already read (the when lines),\n\
         # and reads the next bit, highest power first. Same answers, {} fewer qubits.\n\
         #\n\
         # Run it on the trajectory engine: every round measures c, and the exact engine would\n\
         # keep one density matrix of 4^{qubits} entries per history of measured bits.\n\n\
         use arithmetic.c_mult_mod\n\n\
         qubit c, x[{work}], b[{}], anc\n\
         bit m[{t}]\n\n\
         x[0].x                      # y = 1\n",
        work + 1,
        t - 1,
        work + 1
    );
    for (l, (p, factor, inverse)) in round_constants(n, a, t).into_iter().enumerate() {
        text +=
            &format!("\n# Bit {l} of m: U^(2^{p}) multiplies by {a}^(2^{p}) mod {n} = {factor}\n");
        let power = if factor == 1 {
            "                            # multiplying by 1: nothing to do".to_string()
        } else {
            format!("c.c_mult_mod(x, b, anc, {factor}, {inverse}, {n})   # {factor}·{inverse} = 1 mod {n}")
        };
        text += &counting_round(l, t, &power);
    }
    Ok(text)
}

/// Round `l` of `t` of phase estimation read with one counting qubit `c` into bits `m[…]`, as
/// derived in the module documentation: `c` into `|+⟩`, `power` (the line applying
/// `U^(2^(t−1−l))` controlled by `c`), the turns of the bits already read taken off, then `H` and
/// a measurement into `m[l]`, and a reset for the next round unless this is the last.
pub fn counting_round(l: usize, t: usize, power: &str) -> String {
    let mut text = format!("c.h\n{power}\n");
    if l > 0 {
        text += &format!("for i in 0..{l} {{ when m[i] {{ c.phase(-pi/2^({l} - i)) }} }}\n");
    }
    text += &format!("c.h => m[{l}]\n");
    if l + 1 < t {
        text += "c.reset\n";
    }
    text
}

#[cfg(test)]
#[path = "../tst/shor_tests.rs"]
mod tests;
