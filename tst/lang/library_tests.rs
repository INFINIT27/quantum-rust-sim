//! Tests for `library.rs` and its modules: every gate imports, `use` takes only what it names,
//! a library gate keeps its own helpers whatever the program defines, and each gate does what its
//! derivation says, on every input, on the exact engine (the trajectory engine where nine qubits
//! make that slow).

use super::*;
use crate::engine::{Engine, Exact, Trajectories};
use crate::error::Error;
use crate::lang::compile;
use crate::noise::Program as Ops;

/// The gates module `name` defines, read from its text.
fn gates_of(name: &str) -> Vec<String> {
    source(name)
        .unwrap()
        .lines()
        .filter_map(|line| line.strip_prefix("gate "))
        .map(|rest| rest.split('(').next().unwrap().to_string())
        .collect()
}

/// The error a program gives: line, column, message.
fn error(source: &str) -> (usize, usize, String) {
    match compile(source) {
        Err(Error::Program {
            line,
            column,
            message,
        }) => (line, column, message),
        other => panic!("expected a program error, got {other:?}"),
    }
}

/// Run `body` after the `use` lines `uses`, on qubits declared by `declare` and named `names`
/// (qubit 0 first), from the basis state `input`; every qubit is then measured. Returns the
/// outcome, checking that `engine` found it certain (on the trajectory engine: every shot agreed,
/// which a state spread over several outcomes would not).
fn maps(
    engine: &dyn Engine,
    uses: &str,
    declare: &str,
    names: &[&str],
    input: u64,
    body: &str,
) -> u64 {
    let n = names.len();
    let mut text = format!("{uses}\n{declare}\nbit out[{n}]\n");
    for (k, name) in names.iter().enumerate() {
        if (input >> k) & 1 == 1 {
            text += &format!("{name}.x\n");
        }
    }
    text += body;
    text += "\n";
    for (k, name) in names.iter().enumerate() {
        text += &format!("{name} => out[{k}]\n");
    }
    let compiled = compile(&text).unwrap();
    let o = engine.outcomes(&Ops::ideal(&compiled.circuit)).unwrap();
    let (&out, &p) = o
        .probabilities
        .iter()
        .max_by(|x, y| x.1.total_cmp(y.1))
        .unwrap();
    assert!(
        (p - 1.0).abs() < 1e-9,
        "input {input:b}: not one basis state"
    );
    out
}

#[test]
fn every_gate_of_every_module_can_be_imported_by_name() {
    for (module, _) in MODULES {
        let gates = gates_of(module);
        assert!(!gates.is_empty(), "{module} defines no gates");
        let list: Vec<String> = gates.iter().map(|g| format!("{module}.{g}")).collect();
        let program = format!("use {}\nqubit q", list.join(", "));
        assert!(compile(&program).is_ok(), "{program}");
    }
    assert_eq!(gates_of("fourier"), ["qft", "iqft"]);
}

#[test]
fn use_takes_only_the_gates_it_names() {
    // c_mult_mod calls qft, but importing it does not make qft callable.
    let (line, _, message) = error("use arithmetic.c_mult_mod\nqubit q[3]\nq.qft");
    assert_eq!(line, 3);
    assert!(message.contains("`qft` is not an operation or a gate defined above"));
    assert!(message.contains("c_mult_mod"), "{message}");
    // A module exports its own gates, not the ones it imports.
    let (_, _, message) = error("use arithmetic.qft");
    assert!(message.contains("`arithmetic` has no gate `qft`"));
    assert!(
        message.contains(
            "add, c_mult_mod, c_phi_add, cc_add_mod, cc_phi_add, maj, phi_add, ripple_add, \
             ripple_sub, set, sub, uma"
        ),
        "{message}"
    );
}

#[test]
fn a_library_gate_keeps_its_own_helpers_whatever_the_program_defines() {
    // Its scope is fixed where it was defined: a program's own `qft`, `cswap` and `toffoli`, which
    // do something else entirely, change nothing about c_mult_mod.
    let call = "qubit c, x[3], b[4], anc\nc.c_mult_mod(x, b, anc, 2, 4, 7)\n";
    let plain = compile(&format!("use arithmetic.c_mult_mod\n{call}")).unwrap();
    let shadowed = compile(&format!(
        "gate qft(r[]) {{ r.x }}\ngate toffoli(a, b, t) {{ a.z; b.z; t.z }}\n\
         gate cswap(c, a, b) {{ c.h; a.h; b.h }}\n\
         use arithmetic.c_mult_mod\n{call}"
    ))
    .unwrap();
    assert_eq!(shadowed.circuit, plain.circuit);
    assert!(plain.circuit.instructions().len() > 100);
}

#[test]
fn imports_are_checked_where_they_are_written() {
    let (line, column, message) = error("qubit q\nuse fourier.qft, sorcery.qft");
    assert_eq!((line, column), (2, 18));
    assert!(message.contains("`sorcery` is not a library module"));
    assert!(message.contains("arithmetic, controlled, fourier"));
    assert!(error("use fourier.qtf")
        .2
        .contains("its gates are: iqft, qft"));
    assert!(error("use fourier")
        .2
        .contains("`.` and a gate of `fourier`"));
    let (line, _, message) = error("use fourier.qft\nuse fourier.qft");
    assert_eq!(line, 2);
    assert!(message.contains("already imported, on line 1"));
    let (line, _, message) = error("use fourier.qft\ngate qft(q[]) { q.h }");
    assert_eq!(line, 2);
    assert!(message.contains("already imported, on line 1"));
    let (_, _, message) = error("gate qft(q[]) { q.h }\nuse fourier.qft");
    assert!(message.contains("already defined, on line 1"));
    assert!(error("bit m\nwhen m { use fourier.qft }")
        .2
        .contains("outside `when` blocks"));
    assert!(error("for i in 0..2 { use fourier.qft }")
        .2
        .contains("outside `for` loops"));
    assert!(error("gate g(q) { use fourier.qft; q.h }")
        .2
        .contains("not inside a gate"));
    assert!(error("qubit use").2.contains("reserved"));
}

#[test]
fn the_toffoli_and_the_controlled_swap_act_only_when_their_controls_are_one() {
    let uses = "use controlled.toffoli, controlled.cswap";
    let names = ["q[0]", "q[1]", "q[2]"];
    for input in 0..8u64 {
        let flipped = if input & 0b011 == 0b011 {
            input ^ 0b100
        } else {
            input
        };
        let body = "q[0].toffoli(q[1], q[2])";
        assert_eq!(
            maps(&Exact, uses, "qubit q[3]", &names, input, body),
            flipped
        );
        let (a, b) = ((input >> 1) & 1, (input >> 2) & 1);
        let swapped = if input & 1 == 1 {
            1 | (b << 1) | (a << 2)
        } else {
            input
        };
        let body = "q[0].cswap(q[1], q[2])";
        assert_eq!(
            maps(&Exact, uses, "qubit q[3]", &names, input, body),
            swapped
        );
    }
}

#[test]
fn the_triply_controlled_phase_turns_only_the_all_ones_state() {
    // Phase kickback: the target in |+⟩, cccphase(θ), H again. A phase θ on its |1⟩ leaves
    // P(1) = sin²(θ/2), no phase leaves 0, so the target reads which control states got the
    // phase: θ = π (read as 1 for sure) and θ = π/2 (half the time).
    for (theta, kicked) in [("pi", 1.0), ("pi/2", 0.5)] {
        for controls in 0..8u64 {
            let flips: String = (0..3)
                .filter(|k| (controls >> k) & 1 == 1)
                .map(|k| format!("q[{k}].x\n"))
                .collect();
            let program = format!(
                "use controlled.cccphase\nqubit q[4]\nbit out\n{flips}q[3].h\n\
                 q[0].cccphase(q[1], q[2], q[3], {theta})\nq[3].h => out\n"
            );
            let compiled = compile(&program).unwrap();
            let o = Exact.outcomes(&Ops::ideal(&compiled.circuit)).unwrap();
            let expected = if controls == 0b111 { kicked } else { 0.0 };
            assert!(
                (o.probability_bit_is_one(0) - expected).abs() < 1e-12,
                "controls {controls:03b}, θ = {theta}"
            );
        }
    }
}

#[test]
fn qft_holds_a_number_as_turns_of_pi_b_over_2_to_the_j_and_iqft_undoes_it() {
    // After qft, qubit j must be (|0⟩ + e^(iπb/2^j)|1⟩)/√2. Turning it back by −πb/2^j and
    // applying H gives |0⟩ exactly when that is so: every qubit then reads 0. And iqft after qft
    // must give b back. Every b on 1 to 4 qubits.
    for m in 1..=4usize {
        let names: Vec<String> = (0..m).map(|j| format!("b[{j}]")).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let declare = format!("qubit b[{m}]");
        let uses = "use fourier.qft, fourier.iqft";
        for b in 0..1u64 << m {
            let undo: String = (0..m)
                .map(|j| format!("b[{j}].phase(-pi * {b} / 2^{j})\nb[{j}].h\n"))
                .collect();
            let body = format!("b.qft\n{undo}");
            assert_eq!(
                maps(&Exact, uses, &declare, &names, b, &body),
                0,
                "m = {m}, b = {b}"
            );
            assert_eq!(maps(&Exact, uses, &declare, &names, b, "b.qft\nb.iqft"), b);
        }
    }
}

#[test]
fn adding_a_constant_held_as_phases_wraps_around_the_register() {
    // qft, phi_add(A), iqft adds A mod 2^m without a single carry gate. m = 4: every b.
    let names = ["b[0]", "b[1]", "b[2]", "b[3]"];
    let uses = "use fourier.qft, fourier.iqft, arithmetic.phi_add";
    for b in 0..16u64 {
        for a in [0i64, 1, 5, 15, -1, -6] {
            let body = format!("b.qft\nb.phi_add({a})\nb.iqft");
            let expected = (b as i64 + a).rem_euclid(16) as u64;
            let out = maps(&Exact, uses, "qubit b[4]", &names, b, &body);
            assert_eq!(out, expected, "{b} + {a}");
        }
    }
}

#[test]
fn the_modular_adder_adds_mod_n_only_when_both_controls_are_one_and_clears_its_helper() {
    // N = 7, three bits, so b has four qubits. Qubits: c1, c2, b[0..4], anc. For every b < N, every
    // A < N and every pair of controls, the result must be (b + A) mod N with both controls at 1,
    // b unchanged otherwise, and anc back at 0 either way.
    let names = ["c1", "c2", "b[0]", "b[1]", "b[2]", "b[3]", "anc"];
    let uses = "use fourier.qft, fourier.iqft, arithmetic.cc_add_mod";
    for b in 0..7u64 {
        for a in 0..7u64 {
            for controls in 0..4u64 {
                let body = format!("b.qft\nc1.cc_add_mod(c2, b, anc, {a}, 7)\nb.iqft");
                let input = controls | (b << 2);
                let out = maps(
                    &Exact,
                    uses,
                    "qubit c1, c2, b[4], anc",
                    &names,
                    input,
                    &body,
                );
                let sum = if controls == 0b11 { (b + a) % 7 } else { b };
                assert_eq!(
                    out,
                    controls | (sum << 2),
                    "{b} + {a}, controls {controls:02b}"
                );
            }
        }
    }
}

#[test]
fn the_modular_multiplier_maps_y_to_a_y_mod_n_and_leaves_its_helpers_at_zero() {
    // N = 7: qubits c, x[0..3], b[0..4], anc. It must take x = y to A·y mod 7 when c = 1, leave it
    // when c = 0, and end with b and anc at 0, which is what makes it a gate on x alone. Nine
    // qubits make the exact engine slow, and each case is one basis state to another, so the
    // trajectory engine checks it: four shots that must all agree. The adder it is built from is
    // checked exactly above. A_inverse by hand: 2·4 = 3·5 = 6·6 = 1 (mod 7).
    let engine = Trajectories { shots: 4, seed: 7 };
    let names = [
        "c", "x[0]", "x[1]", "x[2]", "b[0]", "b[1]", "b[2]", "b[3]", "anc",
    ];
    let declare = "qubit c, x[3], b[4], anc";
    for (a, inverse) in [(2u64, 4u64), (3, 5), (6, 6)] {
        for y in 1..7u64 {
            for c in 0..2u64 {
                let body = format!("c.c_mult_mod(x, b, anc, {a}, {inverse}, 7)");
                let uses = "use arithmetic.c_mult_mod";
                let out = maps(&engine, uses, declare, &names, c | (y << 1), &body);
                let product = if c == 1 { a * y % 7 } else { y };
                assert_eq!(out, c | (product << 1), "{a}·{y} mod 7, control {c}");
            }
        }
    }
}

/// The names `b[0]`, … of a register `b` of `size` qubits.
fn register(name: &str, size: usize) -> Vec<String> {
    (0..size).map(|k| format!("{name}[{k}]")).collect()
}

#[test]
fn maj_leaves_the_majority_in_a_and_uma_writes_the_sum_bit() {
    // One column of the school method, on every one of its eight inputs. maj takes c, b, a to
    // c ⊕ a, b ⊕ a, majority(a, b, c); uma after it gives c, a ⊕ b ⊕ c, a.
    let names = ["c", "b", "a"];
    let uses = "use arithmetic.maj, arithmetic.uma";
    for input in 0..8u64 {
        let (c, b, a) = (input & 1, (input >> 1) & 1, (input >> 2) & 1);
        let majority = u64::from(a + b + c >= 2);
        let after_maj = (c ^ a) | ((b ^ a) << 1) | (majority << 2);
        let out = maps(&Exact, uses, "qubit c, b, a", &names, input, "c.maj(b, a)");
        assert_eq!(out, after_maj, "maj on c = {c}, b = {b}, a = {a}");
        let body = "c.maj(b, a)\nc.uma(b, a)";
        let after_uma = c | ((a ^ b ^ c) << 1) | (a << 2);
        let out = maps(&Exact, uses, "qubit c, b, a", &names, input, body);
        assert_eq!(out, after_uma, "uma after maj on c = {c}, b = {b}, a = {a}");
    }
}

#[test]
fn both_adders_add_and_subtract_every_pair_of_three_bit_numbers_and_leave_a_as_it_was() {
    // Qubits a[0..3], b[0..3] and, for the ripple adder, the helper c last. For every a and b:
    // b becomes a + b (or b − a) mod 8, a stays, and c is 0 again.
    let a_names = register("a", 3);
    let b_names = register("b", 3);
    let mut names: Vec<&str> = a_names.iter().chain(&b_names).map(String::as_str).collect();
    names.push("c");
    let uses = "use arithmetic.add, arithmetic.sub, arithmetic.ripple_add, arithmetic.ripple_sub";
    let declare = "qubit a[3], b[3], c";
    for a in 0..8u64 {
        for b in 0..8u64 {
            let input = a | (b << 3);
            for (body, result) in [
                ("a.add(b)", (b + a) % 8),
                ("a.sub(b)", (b + 8 - a) % 8),
                ("a.ripple_add(b, c)", (b + a) % 8),
                ("a.ripple_sub(b, c)", (b + 8 - a) % 8),
            ] {
                let out = maps(&Exact, uses, declare, &names, input, body);
                assert_eq!(out, a | (result << 3), "{body} with a = {a}, b = {b}");
            }
        }
    }
}

#[test]
fn the_fourier_adder_takes_a_shorter_number_and_keeps_the_carry_in_a_longer_register() {
    // a of 2 qubits into b of 3: b + a mod 8. With b's top qubit at 0, nothing wraps, so b holds
    // the whole sum, carry included: 3 + 3 = 6.
    let a_names = register("a", 2);
    let b_names = register("b", 3);
    let names: Vec<&str> = a_names.iter().chain(&b_names).map(String::as_str).collect();
    let uses = "use arithmetic.add";
    for a in 0..4u64 {
        for b in 0..8u64 {
            let out = maps(
                &Exact,
                uses,
                "qubit a[2], b[3]",
                &names,
                a | (b << 2),
                "a.add(b)",
            );
            assert_eq!(out, a | (((a + b) % 8) << 2), "{a} + {b}");
        }
    }
}

#[test]
fn an_adder_adds_every_number_of_a_superposition_at_once_and_leaves_no_trace() {
    // a in the even superposition of 0..8 (H on each qubit), b = 5. One run of the adder must
    // give each pair (a, a + 5 mod 8) with probability 1/8, and nothing else: the helper at 0.
    //
    // That alone would also hold if the adder left a record of a somewhere, which would turn the
    // superposition into a mixture. So a second run subtracts again and applies H to a: H on
    // each qubit takes the even superposition, and only it, back to |000⟩. That a reads 0 for
    // certain shows the superposition came through whole.
    let a_names = register("a", 3);
    let b_names = register("b", 3);
    for (adder, undo) in [
        ("a.add(b)", "a.sub(b)"),
        ("a.ripple_add(b, c)", "a.ripple_sub(b, c)"),
    ] {
        let start = "a[0].h\na[1].h\na[2].h\nb[0].x\nb[2].x\n";
        let measure: String = a_names
            .iter()
            .chain(&b_names)
            .chain(std::iter::once(&"c".to_string()))
            .enumerate()
            .map(|(k, name)| format!("{name} => out[{k}]\n"))
            .collect();
        let uses =
            "use arithmetic.add, arithmetic.sub, arithmetic.ripple_add, arithmetic.ripple_sub";
        let program = format!("{uses}\nqubit a[3], b[3], c\nbit out[7]\n{start}{adder}\n{measure}");
        let o = Exact
            .outcomes(&Ops::ideal(&compile(&program).unwrap().circuit))
            .unwrap();
        for a in 0..8u64 {
            let p = o.probabilities.get(&(a | (((a + 5) % 8) << 3))).copied();
            assert!((p.unwrap_or(0.0) - 0.125).abs() < 1e-12, "{adder}: a = {a}");
        }
        assert_eq!(o.probabilities.values().filter(|&&p| p > 1e-12).count(), 8);

        let back = "a[0].h\na[1].h\na[2].h\n";
        let program = format!(
            "{uses}\nqubit a[3], b[3], c\nbit out[7]\n{start}{adder}\n{undo}\n{back}{measure}"
        );
        let o = Exact
            .outcomes(&Ops::ideal(&compile(&program).unwrap().circuit))
            .unwrap();
        let p = o.probabilities.get(&(0b101 << 3)).copied().unwrap_or(0.0);
        assert!(
            (p - 1.0).abs() < 1e-12,
            "{adder}, {undo}, H: a = 0 with p = {p}"
        );
    }
}

#[test]
fn the_fourier_adder_is_the_smaller_up_to_nine_bits_and_the_ripple_adder_beyond() {
    // Two-qubit gates, counted in the compiled circuits for n-bit numbers, against the counts the
    // derivations give: n(n − 1) for the two transforms and n(n + 1)/2 for the turns, so
    // (3n² − n)/2; and 14 for each column (maj and uma, each 2 CNOTs and a Toffoli of 5).
    let two_qubit = |program: &str| {
        let compiled = compile(program).unwrap();
        compiled
            .circuit
            .instructions()
            .iter()
            .filter(|i| matches!(i, crate::circuit::Instruction::Gate { qubits, .. } if qubits.len() == 2))
            .count()
    };
    for n in 1..=12usize {
        let fourier = two_qubit(&format!(
            "use arithmetic.add\nqubit a[{n}], b[{n}]\na.add(b)"
        ));
        let ripple = two_qubit(&format!(
            "use arithmetic.ripple_add\nqubit a[{n}], b[{n}], c\na.ripple_add(b, c)"
        ));
        assert_eq!(fourier, (3 * n * n - n) / 2, "Fourier adder, n = {n}");
        assert_eq!(ripple, 14 * n, "ripple adder, n = {n}");
        assert_eq!(
            fourier < ripple,
            n <= 9,
            "n = {n}: {fourier} against {ripple}"
        );
    }
}

#[test]
fn set_writes_a_number_mod_2_to_the_m_with_one_x_per_bit_that_is_one() {
    // Every n from −20 to 40 into 4 qubits at 0: the register must read n mod 16 (a negative n as
    // its two's complement, 16 + n), and the circuit must hold exactly one X per 1 in that
    // number and no other gate, so a qubit that stays at 0 costs nothing on a device.
    let names = register("q", 4);
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    for n in -20i64..=40 {
        let expected = n.rem_euclid(16) as u64;
        let body = format!("q.set({n})");
        let out = maps(&Exact, "use arithmetic.set", "qubit q[4]", &names, 0, &body);
        assert_eq!(out, expected, "set({n})");
        let compiled = compile(&format!("use arithmetic.set\nqubit q[4]\nq.set({n})")).unwrap();
        assert_eq!(
            compiled.circuit.instructions().len(),
            expected.count_ones() as usize,
            "set({n}): one X per bit that is 1"
        );
    }
    // On a register holding a number, it XORs n in, so twice undoes it.
    let body = "q.set(6)\nq.set(6)";
    assert_eq!(
        maps(
            &Exact,
            "use arithmetic.set",
            "qubit q[4]",
            &names,
            0b1010,
            body
        ),
        0b1010
    );
    let body = "q.set(6)";
    assert_eq!(
        maps(
            &Exact,
            "use arithmetic.set",
            "qubit q[4]",
            &names,
            0b1010,
            body
        ),
        0b1100
    );
}
