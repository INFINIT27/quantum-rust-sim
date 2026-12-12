//! A condition on classical bits: what a conditioned instruction waits to read.
//!
//! # Classical feedback
//!
//! On hardware, a measurement's result goes to a classical controller, which can decide what the
//! next pulses are. "If the bit read 1, apply `X`" is the simplest case: the quantum program
//! branches on what it has seen. Teleportation needs it (the receiver's correction depends on two
//! measured bits), and so do active reset and error correction.
//!
//! A condition here is a list of terms `bit = value`, all of which must hold. One term is the
//! common case; several come from nesting (`when a { when b { … } }` holds when both bits are 1).
//! A list with a bit asked to be both 0 and 1 never holds, which is the honest answer, so it is
//! not rejected.
//!
//! The condition reads the **recorded** bit, the value the controller actually received, readout
//! error included. A controller has no other value to act on.

/// All of `bit = value` must hold. See the module documentation.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Condition {
    terms: Vec<(usize, bool)>,
}

impl Condition {
    /// Holds when every listed classical bit has its listed value.
    pub fn new(terms: &[(usize, bool)]) -> Condition {
        Condition {
            terms: terms.to_vec(),
        }
    }

    /// Holds when classical bit `bit` reads 1.
    pub fn is_one(bit: usize) -> Condition {
        Condition::new(&[(bit, true)])
    }

    /// Holds when classical bit `bit` reads 0.
    pub fn is_zero(bit: usize) -> Condition {
        Condition::new(&[(bit, false)])
    }

    /// Holds when both `self` and `other` hold.
    pub fn and(&self, other: &Condition) -> Condition {
        let mut terms = self.terms.clone();
        terms.extend_from_slice(&other.terms);
        Condition { terms }
    }

    /// The terms, in the order given.
    pub fn terms(&self) -> &[(usize, bool)] {
        &self.terms
    }

    /// The classical bits the condition reads.
    pub fn bits(&self) -> impl Iterator<Item = usize> + '_ {
        self.terms.iter().map(|&(bit, _)| bit)
    }

    /// Conditions of which exactly one holds when `self` does not, and none when it does: its
    /// negation, written as conditions of the same kind, so an op meant to run "unless `self`"
    /// can be compiled into ordinary conditioned ops.
    ///
    /// `self` is `t₁ ∧ t₂ ∧ … ∧ tₘ`, so its negation is `¬t₁ ∨ ¬t₂ ∨ … ∨ ¬tₘ`: a disjunction, which
    /// a list of terms cannot say. But a record that fails `self` has a *first* term it fails, and
    /// sorting the records by which term that is splits the negation into cases that cannot
    /// overlap:
    ///
    /// ```text
    /// ¬(t₁ ∧ … ∧ tₘ) = ¬t₁  ∨  (t₁ ∧ ¬t₂)  ∨  (t₁ ∧ t₂ ∧ ¬t₃)  ∨ …  ∨  (t₁ ∧ … ∧ tₘ₋₁ ∧ ¬tₘ)
    /// ```
    ///
    /// Each case is a list of terms again, and two cases differ on the term where the earlier one
    /// fails and the later one holds, so at most one holds: an op placed under each of them runs
    /// once when `self` fails, and never when it holds. With no terms, `self` always holds and
    /// the list is empty. Cases that cannot hold (a bit asked to be both values) are left out.
    pub fn otherwise(&self) -> Vec<Condition> {
        (0..self.terms.len())
            .map(|i| {
                let mut terms = self.terms[..i].to_vec();
                let (bit, value) = self.terms[i];
                terms.push((bit, !value));
                Condition { terms }
            })
            .filter(Condition::can_hold)
            .collect()
    }

    /// Whether some record satisfies the condition: false exactly when a bit is asked to be both
    /// 0 and 1.
    pub fn can_hold(&self) -> bool {
        self.terms.iter().all(|&(bit, value)| {
            !self
                .terms
                .iter()
                .any(|&(other, v)| other == bit && v != value)
        })
    }

    /// Whether the condition holds for a record of classical bits, bit `b` of `record` being
    /// classical bit `b`. A bit at or above 64 is not in a `u64` record and reads 0.
    pub fn holds(&self, record: u64) -> bool {
        self.terms.iter().all(|&(bit, value)| {
            let set = bit < u64::BITS as usize && (record >> bit) & 1 == 1;
            set == value
        })
    }
}

#[cfg(test)]
#[path = "../../tst/circuit/condition_tests.rs"]
mod tests;
