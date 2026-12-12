//! Tests for `condition.rs`.

use super::*;

#[test]
fn a_condition_holds_only_when_every_term_does() {
    let one = Condition::is_one(2);
    assert!(one.holds(0b100) && one.holds(0b111));
    assert!(!one.holds(0b011));
    let zero = Condition::is_zero(0);
    assert!(zero.holds(0b110) && !zero.holds(0b001));
    let both = one.and(&zero);
    assert_eq!(both.terms(), &[(2, true), (0, false)]);
    assert!(both.holds(0b100) && !both.holds(0b101) && !both.holds(0b000));
    assert_eq!(both.bits().collect::<Vec<_>>(), vec![2, 0]);
}

#[test]
fn a_contradiction_never_holds_and_an_empty_condition_always_does() {
    let never = Condition::new(&[(1, true), (1, false)]);
    assert!((0..4).all(|record| !never.holds(record)));
    let always = Condition::new(&[]);
    assert!((0..4).all(|record| always.holds(record)));
}

#[test]
fn a_bit_beyond_the_record_reads_zero() {
    assert!(Condition::is_zero(70).holds(u64::MAX));
    assert!(!Condition::is_one(70).holds(u64::MAX));
}

#[test]
fn exactly_one_case_of_the_negation_holds_whenever_the_condition_fails() {
    // Over every record of four bits, for conditions of zero to four terms, a contradiction and a
    // repeated bit among them: the cases of `otherwise` never overlap, and between them they hold
    // exactly when the condition does not.
    let conditions = [
        Condition::new(&[]),
        Condition::is_one(0),
        Condition::new(&[(2, true), (0, false)]),
        Condition::new(&[(1, true), (3, true), (0, false), (2, true)]),
        Condition::new(&[(1, true), (1, true)]),
        Condition::new(&[(1, true), (1, false)]),
    ];
    for c in &conditions {
        let cases = c.otherwise();
        assert!(cases.iter().all(Condition::can_hold));
        for record in 0..16u64 {
            let holding = cases.iter().filter(|n| n.holds(record)).count();
            assert_eq!(
                holding,
                usize::from(!c.holds(record)),
                "{c:?} on {record:04b}"
            );
        }
    }
    assert!(Condition::new(&[]).otherwise().is_empty());
    assert!(!Condition::new(&[(1, true), (1, false)]).can_hold());
}
