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

use quantum_sim::Outcomes;

use crate::constants::SHOR_MAX_MULTIPLE;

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

#[cfg(test)]
#[path = "../tst/shor_tests.rs"]
mod tests;
