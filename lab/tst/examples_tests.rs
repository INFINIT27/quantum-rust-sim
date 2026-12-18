//! Tests for `examples.rs`: every example compiles, and does what its comments say it does in an
//! ideal run, on the exact engine.

use quantum_sim::lang::compile;
use quantum_sim::{Engine, Exact, Outcomes, Program, Trajectories};

use super::*;

fn ideal(example: Example) -> Outcomes {
    let compiled = compile(example.source()).unwrap();
    Exact.outcomes(&Program::ideal(&compiled.circuit)).unwrap()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-12
}

#[test]
fn every_example_compiles_and_is_named() {
    for example in Example::ALL {
        assert!(compile(example.source()).is_ok(), "{}", example.name());
        assert!(!example.name().is_empty());
    }
}

#[test]
fn every_example_gives_the_result_its_comments_promise() {
    let bell = ideal(Example::Bell);
    assert!(close(bell.probability(0b00), 0.5) && close(bell.probability(0b11), 0.5));
    // `out` is bit 2; it reads 1 with probability sin²(π/3) = 3/4.
    assert!(close(
        ideal(Example::Teleport).probability_bit_is_one(2),
        0.75
    ));
    // `check` is bit 1, and an ideal reset always leaves 0.
    assert!(close(
        ideal(Example::ActiveReset).probability_bit_is_one(1),
        0.0
    ));
    let ghz = ideal(Example::Ghz);
    assert!(close(ghz.probability(0), 0.5) && close(ghz.probability(0b11111), 0.5));
    assert!(close(ideal(Example::Ramsey).probability(0), 1.0));
    // m reads 1101, m[0] first: bits 0, 1 and 3 set.
    assert!(close(
        ideal(Example::BernsteinVazirani).probability(0b1011),
        1.0
    ));
}

/// Grover's angle for one marked item among `n`: `sin θ = 1/√n`, the amplitude of the marked
/// item in the even superposition (derived in `grover.qsim`).
fn grover_theta(n: f64) -> f64 {
    (1.0 / n.sqrt()).asin()
}

/// `grover.qsim` with its loop of three steps replaced by `steps` steps.
fn grover_with_steps(steps: usize) -> String {
    let source = Example::Grover.source();
    let three = "for k in 0..3 {";
    assert_eq!(source.matches(three).count(), 1, "grover.qsim loops once");
    source.replace(three, &format!("for k in 0..{steps} {{"))
}

#[test]
fn grover_finds_the_marked_item_with_probability_sin_squared_of_seven_theta() {
    // Three steps turn |s⟩ from angle θ to 7θ, so P(w = 11) = sin²(7θ) = 0.9613, and the other
    // fifteen outcomes share the rest equally: D and O never tell the unmarked states apart.
    let o = ideal(Example::Grover);
    let found = (7.0 * grover_theta(16.0)).sin().powi(2);
    assert!((found - 0.9613).abs() < 1e-4, "sin²(7θ) = {found}");
    assert!(close(o.probability(11), found), "{}", o.probability(11));
    for x in (0..16).filter(|&x| x != 11) {
        assert!(close(o.probability(x), (1.0 - found) / 15.0), "x = {x}");
    }
}

#[test]
fn each_grover_step_turns_the_state_by_twice_theta_and_too_many_turn_past_w() {
    // After k steps the state is at angle (2k + 1)θ from the unmarked states, so
    // P(w) = sin²((2k + 1)θ): it rises to its best at k = 3, then falls as the turn goes past w.
    let theta = grover_theta(16.0);
    let mut found = Vec::new();
    for steps in 0..=6 {
        let compiled = compile(&grover_with_steps(steps)).unwrap();
        let o = Exact.outcomes(&Program::ideal(&compiled.circuit)).unwrap();
        let expected = ((2 * steps + 1) as f64 * theta).sin().powi(2);
        assert!(
            (o.probability(11) - expected).abs() < 1e-12,
            "{steps} steps: {} against sin²({}θ) = {expected}",
            o.probability(11),
            2 * steps + 1
        );
        found.push(expected);
    }
    // No steps is a blind guess, 1/16; the best is three; the fourth already overshoots.
    assert!(close(found[0], 1.0 / 16.0));
    assert!(found[3] > found[2] && found[3] > found[4]);
}

#[test]
fn on_the_chip_grover_finds_w_far_less_often_but_still_above_a_guess() {
    // Noise mixes the state towards the completely mixed one, where every outcome is 1/16. Three
    // steps hold 102 two-qubit gates at 1% error each (0.99¹⁰² ≈ 0.36 of runs see none) and take
    // about 30 µs against a T2 of 80 µs, so most of the turn is lost: w comes up about 15% of the
    // time. That is still above a blind guess, and far below sin²(7θ).
    let compiled = compile(Example::Grover.source()).unwrap();
    let model = crate::device::DevicePreset::Superconducting
        .noise_model(compiled.circuit.num_qubits())
        .unwrap();
    let o = Exact
        .outcomes(&model.compile(&compiled.circuit).unwrap())
        .unwrap();
    let ideal_found = (7.0 * grover_theta(16.0)).sin().powi(2);
    let found = o.probability(11);
    assert!(found < ideal_found / 2.0, "on the chip: {found}");
    assert!(found > 2.0 / 16.0, "on the chip: {found}");
    // Every other outcome is still equally likely: noise does not favour any unmarked state
    // enough to beat w.
    assert!((0..16)
        .filter(|&x| x != 11)
        .all(|x| o.probability(x) < found));
}

#[test]
fn shor_finds_the_period_of_7_mod_15_as_four_even_peaks() {
    // The period of 7^x mod 15 is 4, and 8 counting states hold exactly two periods, so the
    // inverse Fourier transform gives m = 8s/4 for s = 0..3 exactly: 0, 2, 4, 6, a quarter each.
    let o = ideal(Example::Shor15);
    for m in [0, 2, 4, 6] {
        assert!(
            close(o.probability(m), 0.25),
            "m = {m}: {}",
            o.probability(m)
        );
    }
    assert!(close(o.probabilities.values().sum::<f64>(), 1.0));
}

/// The gate definitions of `shor15.qsim`: everything before its first declaration. The tests
/// below run the example's own gates, not copies of them.
fn shor_gates() -> &'static str {
    let source = Example::Shor15.source();
    let program = source
        .find("\nqubit ")
        .expect("shor15.qsim declares its qubits after its gates");
    &source[..program + 1]
}

/// Run `body` on `qubits` qubits named `q[0]`… from the basis state `input`, with the gates of
/// `shor15.qsim` defined, and return the basis state it ends in, checking that it ends in exactly
/// one.
fn permutes(qubits: usize, input: u64, body: &str) -> u64 {
    let names: Vec<String> = (0..qubits).map(|k| format!("q[{k}]")).collect();
    permutes_on(&format!("qubit q[{qubits}]"), &names, input, body)
}

/// As [`permutes`], with the qubits declared by `declare` and named `names`, qubit 0 first.
fn permutes_on(declare: &str, names: &[String], input: u64, body: &str) -> u64 {
    let n = names.len();
    let mut source = format!("{}{declare}\nbit m[{n}]\n", shor_gates());
    for (k, name) in names.iter().enumerate() {
        if (input >> k) & 1 == 1 {
            source += &format!("{name}.x\n");
        }
    }
    source += body;
    source += "\n";
    for (k, name) in names.iter().enumerate() {
        source += &format!("{name} => m[{k}]\n");
    }
    let compiled = compile(&source).unwrap();
    let o = Exact.outcomes(&Program::ideal(&compiled.circuit)).unwrap();
    let (&out, &p) = o.probabilities.iter().next().unwrap();
    assert!(
        close(p, 1.0),
        "input {input:b} did not end in one basis state"
    );
    out
}

#[test]
fn the_toffoli_built_from_controlled_phases_flips_only_when_both_controls_are_one() {
    for input in 0..8u64 {
        let flipped = if input & 0b011 == 0b011 {
            input ^ 0b100
        } else {
            input
        };
        assert_eq!(permutes(3, input, "q[0].toffoli(q[1], q[2])"), flipped);
    }
}

#[test]
fn the_controlled_swap_swaps_only_when_its_control_is_one() {
    for input in 0..8u64 {
        let (a, b) = ((input >> 1) & 1, (input >> 2) & 1);
        let swapped = if input & 1 == 1 {
            (input & 1) | (b << 1) | (a << 2)
        } else {
            input
        };
        assert_eq!(permutes(3, input, "q[0].cswap(q[1], q[2])"), swapped);
    }
}

#[test]
fn the_controlled_multiplications_multiply_mod_15_when_their_control_is_one() {
    // The control `c` is qubit 0; the work register `w`, passed whole, holds y, low bit first.
    let names: Vec<String> = ["c", "w[0]", "w[1]", "w[2]", "w[3]"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    for (gate, factor) in [("times7_mod15", 7), ("times4_mod15", 4)] {
        let body = format!("c.{gate}(w)");
        for y in 1..15u64 {
            for control in [0, 1] {
                let out = permutes_on("qubit c, w[4]", &names, (y << 1) | control, &body);
                let expected = if control == 1 { y * factor % 15 } else { y };
                assert_eq!(
                    out,
                    (expected << 1) | control,
                    "{factor}·{y} mod 15, control {control}"
                );
            }
        }
    }
}

#[test]
fn shor_is_drawn_as_its_gates_one_box_per_call() {
    let compiled = compile(Example::Shor15.source()).unwrap();
    let names: Vec<&str> = compiled
        .gate_calls
        .iter()
        .map(|call| call.name.as_str())
        .collect();
    assert_eq!(names, ["times7_mod15", "times4_mod15", "inverse_qft"]);
    // ×7 is three controlled swaps of 9 gates each and four CNOTs; ×4 is two swaps; the inverse
    // Fourier transform is three H and three controlled phases.
    let sizes: Vec<usize> = compiled
        .gate_calls
        .iter()
        .map(|call| call.instructions.len())
        .collect();
    assert_eq!(sizes, [31, 18, 6]);
}

#[test]
fn the_examples_inverse_fourier_transform_decodes_every_phase_ramp_of_every_size() {
    // `inverse_qft` of `shor15.qsim` takes a register of any size. On n qubits, prepare the
    // phase ramp of y (qubit j turned by 2π·2ʲ·y/2ⁿ, which is what phase estimation leaves when
    // the phase is exactly y/2ⁿ) and it must give y, read with the bits reversed.
    for n in 1..=4u32 {
        let size = 1u64 << n;
        for y in 0..size {
            let ramp: String = (0..n)
                .map(|j| format!("c[{j}].phase(2pi * {} / {size})\n", (1u64 << j) * y))
                .collect();
            let source = format!(
                "{}qubit c[{n}]\nbit m[{n}]\nc.h\n{ramp}c.inverse_qft\n\
                 for k in 0..{n} {{ c[{n} - 1 - k] => m[k] }}\n",
                shor_gates()
            );
            let compiled = compile(&source).unwrap();
            let o = Exact.outcomes(&Program::ideal(&compiled.circuit)).unwrap();
            assert!(close(o.probability(y), 1.0), "n = {n}, y = {y}");
        }
    }
}

/// The ideal outcomes of both adder examples: `sum` in bits 0–2, `a` in bits 3–5 (and the
/// carry adder's helper in bit 6, which must read 0).
const ADDER_OUTCOMES: [u64; 2] = [7 | (4 << 3), 5 << 3];

#[test]
fn both_adders_add_3_to_a_superposition_of_4_and_5_giving_7_or_0() {
    // 4 + 3 = 7 with a = 4; 5 + 3 = 8, which wraps to 0, with a = 5. Each half the time, and no
    // other outcome: the sum always goes with its own a.
    for example in [Example::AdderCarries, Example::AdderPhases] {
        let o = ideal(example);
        for outcome in ADDER_OUTCOMES {
            assert!(
                close(o.probability(outcome), 0.5),
                "{}: {outcome:07b}",
                example.name()
            );
        }
    }
}

#[test]
fn the_carry_adder_is_drawn_as_three_steps_up_and_three_down() {
    // Each step is one box on three neighbouring wires (the qubits are declared column by
    // column), stepping up the columns with maj and back down with uma.
    let compiled = compile(Example::AdderCarries.source()).unwrap();
    let steps: Vec<(&str, Vec<usize>)> = compiled
        .gate_calls
        .iter()
        .map(|call| {
            let wires = call.qubits.iter().map(|(q, _)| *q).collect();
            (call.name.as_str(), wires)
        })
        .collect();
    assert_eq!(
        steps,
        [
            ("maj", vec![0, 1, 2]),
            ("maj", vec![2, 3, 4]),
            ("maj", vec![4, 5, 6]),
            ("uma", vec![4, 5, 6]),
            ("uma", vec![2, 3, 4]),
            ("uma", vec![0, 1, 2]),
        ]
    );
    // The phase adder: its inputs written by two set boxes, then a qft box, six controlled
    // phases (drawn one by one), an iqft box.
    let compiled = compile(Example::AdderPhases.source()).unwrap();
    let names: Vec<&str> = compiled
        .gate_calls
        .iter()
        .map(|call| call.name.as_str())
        .collect();
    assert_eq!(names, ["set", "set", "qft", "iqft"]);
}

#[test]
fn on_the_chip_the_phase_adder_finds_the_sum_more_often_than_the_carry_adder() {
    // Gate errors alone let the right pair through with at most 0.99 per two-qubit gate: 42
    // gates for the carry adder (0.99⁴² = 0.66), 12 for the phase adder (0.99¹² = 0.89).
    // Relaxation, crosstalk and readout take more (0.35 and 0.68 measured on 2026-12-13). Every
    // pair is linked on this chip, so the phase adder's long turns need no swaps, and fewer
    // gates win.
    let right = |example: Example| {
        let compiled = compile(example.source()).unwrap();
        let model = crate::device::DevicePreset::Superconducting
            .noise_model(compiled.circuit.num_qubits())
            .unwrap();
        let o = Exact
            .outcomes(&model.compile(&compiled.circuit).unwrap())
            .unwrap();
        ADDER_OUTCOMES
            .iter()
            .map(|&x| o.probability(x))
            .sum::<f64>()
    };
    let carries = right(Example::AdderCarries);
    let phases = right(Example::AdderPhases);
    assert!(carries < 0.99f64.powi(42), "carries: {carries}");
    assert!(phases < 0.99f64.powi(12), "phases: {phases}");
    assert!(
        phases > carries,
        "phases {phases} against carries {carries}"
    );
}

#[test]
fn subtracting_3_minus_4_or_5_gives_7_or_6_which_are_minus_1_and_minus_2_mod_8() {
    // diff in bits 0–2, a in bits 3–5, the helper in bit 6. 3 − 4 = −1 is held as 7, and
    // 3 − 5 = −2 as 6: each half the time, each with its own a, and the helper back at 0.
    let o = ideal(Example::Subtract);
    for (diff, a) in [(7u64, 4u64), (6, 5)] {
        assert!(
            close(o.probability(diff | (a << 3)), 0.5),
            "{diff} with a = {a}"
        );
        assert_eq!((diff + a) % 8, 3, "{diff} + {a} gives b = 3 back, mod 8");
    }
    // Drawn as its inputs, the flips of b, one adder box and the flips again.
    let compiled = compile(Example::Subtract.source()).unwrap();
    let names: Vec<&str> = compiled
        .gate_calls
        .iter()
        .map(|call| call.name.as_str())
        .collect();
    assert_eq!(names, ["set", "set", "ripple_add"]);
}

/// The probability of `example`'s right outcomes on the lab's chip.
fn on_the_chip(example: Example, right: &[u64]) -> f64 {
    let compiled = compile(example.source()).unwrap();
    let model = crate::device::DevicePreset::Superconducting
        .noise_model(compiled.circuit.num_qubits())
        .unwrap();
    let o = Exact
        .outcomes(&model.compile(&compiled.circuit).unwrap())
        .unwrap();
    right.iter().map(|&x| o.probability(x)).sum()
}

/// Statistical comparisons allow five standard errors, so a seeded test always passes or always
/// fails (`CONTRIBUTING.md`, section 2).
const SIGMAS: f64 = 5.0;

/// The fraction of `shots` trajectories of `example` on the lab's chip that read a right outcome.
fn sampled_on_the_chip(example: Example, right: &[u64], shots: usize) -> f64 {
    let compiled = compile(example.source()).unwrap();
    let model = crate::device::DevicePreset::Superconducting
        .noise_model(compiled.circuit.num_qubits())
        .unwrap();
    let o = Trajectories { shots, seed: 14 }
        .outcomes(&model.compile(&compiled.circuit).unwrap())
        .unwrap();
    right.iter().map(|&x| o.probability(x)).sum()
}

/// The names of the boxes `example` is drawn with.
fn calls(example: Example) -> Vec<String> {
    let compiled = compile(example.source()).unwrap();
    compiled
        .gate_calls
        .iter()
        .map(|call| call.name.clone())
        .collect()
}

// Bits in declared order, the first lowest: in_a, in_b, and_ab, or_ab, xor_ab.
const TRUTH_TABLE: [u64; 4] = [
    0,
    1 | (1 << 3) | (1 << 4),
    (1 << 1) | (1 << 3) | (1 << 4),
    1 | (1 << 1) | (1 << 2) | (1 << 3),
];

#[test]
fn the_logic_gates_read_every_row_of_the_truth_table_a_quarter_of_the_time() {
    // a, b; then a AND b, a OR b, a XOR b. Each row 1/4, so nothing else ever comes up.
    let o = ideal(Example::LogicGates);
    for row in TRUTH_TABLE {
        assert!(close(o.probability(row), 0.25), "row {row:05b}");
    }
    assert_eq!(calls(Example::LogicGates), ["and", "or", "xor"]);
    let chip = on_the_chip(Example::LogicGates, &TRUTH_TABLE);
    assert!(chip < 0.99f64.powi(12), "on the chip: {chip}");
}

// seen[0], seen[1], less_than, equal_to, helper: a = 0 and 1 are below b = 2, a = 2 equals it.
const COMPARISONS: [u64; 4] = [1 << 2, 1 | (1 << 2), 2 | (1 << 3), 3];

#[test]
fn comparing_every_two_bit_a_with_2_gives_each_its_own_answers() {
    let o = ideal(Example::Compare);
    for outcome in COMPARISONS {
        assert!(close(o.probability(outcome), 0.25), "{outcome:05b}");
    }
    assert_eq!(calls(Example::Compare), ["set", "less", "equal"]);
    let chip = on_the_chip(Example::Compare, &COMPARISONS);
    assert!(chip < 0.99f64.powi(29 + 58), "on the chip: {chip}");
}

// product in bits 0–3, a in 4–5, b in 6–7: 3·2 = 6 and 3·3 = 9.
const PRODUCTS: [u64; 2] = [6 | (3 << 4) | (2 << 6), 9 | (3 << 4) | (3 << 6)];
// remainder in bits 0–3, quotient in 4–5, d in 6–7: 6 = 2·3 + 0 and 7 = 2·3 + 1.
const QUOTIENTS: [u64; 2] = [(2 << 4) | (3 << 6), 1 | (2 << 4) | (3 << 6)];

#[test]
fn multiplying_3_by_2_or_3_gives_6_or_9_and_dividing_6_or_7_by_3_gives_2_with_remainder_0_or_1() {
    let o = ideal(Example::Multiply);
    for outcome in PRODUCTS {
        assert!(close(o.probability(outcome), 0.5), "{outcome:08b}");
    }
    let o = ideal(Example::Divide);
    for outcome in QUOTIENTS {
        assert!(close(o.probability(outcome), 0.5), "{outcome:08b}");
    }
    assert_eq!(calls(Example::Multiply), ["set", "set", "mul"]);
    assert_eq!(calls(Example::Divide), ["set", "set", "divide"]);
}

#[test]
fn on_the_chip_numbers_held_in_phases_lose_more_than_their_gate_count_says() {
    // Gate errors alone would leave 0.99⁵⁶ = 0.57 for the multiplier, against 0.99⁴² = 0.66 for
    // the carry adder. But phase noise (dephasing and ZZ coupling) turns the phases the
    // multiplier holds its number in, so it comes up at less than half the carry adder's rate
    // (0.15 against 0.35, measured on 2026-12-14).
    //
    // Sampled on the trajectory engine, as the exact engine on this circuit takes minutes in a
    // debug build. 1000 shots give a standard error of at most √(0.25/1000) = 0.016 on each, and
    // the margins are five of them, so the seeded test always passes or always fails.
    let shots = 1000;
    let error = (0.25f64 / shots as f64).sqrt();
    let multiply = sampled_on_the_chip(Example::Multiply, &PRODUCTS, shots);
    let carries = sampled_on_the_chip(Example::AdderCarries, &ADDER_OUTCOMES, shots);
    assert!(
        multiply + SIGMAS * error < 0.99f64.powi(56) / 2.0,
        "multiply: {multiply}"
    );
    assert!(
        multiply + SIGMAS * error < carries - SIGMAS * error,
        "multiply {multiply} against carries {carries}"
    );
}

#[test]
#[ignore = "a long measurement: five minutes in a debug build"]
fn on_the_chip_division_comes_up_less_often_than_multiplication() {
    // Division is the deeper of the two (94 two-qubit gates against 56), and holds its number in
    // phases just as long: 0.10 against 0.15 (2026-12-14).
    let multiply = on_the_chip(Example::Multiply, &PRODUCTS);
    let divide = on_the_chip(Example::Divide, &QUOTIENTS);
    assert!(
        divide < multiply,
        "divide {divide} against multiply {multiply}"
    );
}
