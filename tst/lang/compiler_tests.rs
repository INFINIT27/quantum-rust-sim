//! Tests for `compiler.rs`: programs compile to the circuits built by hand with the same meaning,
//! units and names are checked, and every error points at its place in the text.

use super::*;
use crate::engine::{Engine, Exact};
use crate::lang::compile;
use crate::noise::Program as Ops;

/// The teleportation program from the language's documentation.
const TELEPORT: &str = "\
# teleport.qsim: send the state of `a` to `c`.
qubit a, b, c
bit m0, m1, out

a.ry(2pi/3)            # the state to send
b.h.cnot(c)            # b and c share an entangled pair
a.cnot(b).h
a => m0
b => m1
when m1 { c.x }
when m0 { c.z }
c.wait(200ns) => out
";

fn on(gate: Gate, qubits: &[usize]) -> Instruction {
    Instruction::Gate {
        gate,
        qubits: qubits.to_vec(),
    }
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

#[test]
fn teleportation_compiles_to_the_circuit_built_by_hand() {
    let compiled = compile(TELEPORT).unwrap();
    let mut c = Circuit::new(3, 3);
    c.ry(2.0 * PI / 3.0, 0).unwrap();
    c.h(1).unwrap().cnot(1, 2).unwrap();
    c.cnot(0, 1).unwrap().h(0).unwrap();
    c.measure(0, 0).unwrap().measure(1, 1).unwrap();
    c.when(Condition::is_one(1), on(Gate::X, &[2])).unwrap();
    c.when(Condition::is_one(0), on(Gate::Z, &[2])).unwrap();
    c.wait(2, 200e-9).unwrap().measure(2, 2).unwrap();
    assert_eq!(compiled.circuit, c);
    assert_eq!(compiled.qubit_names, ["a", "b", "c"]);
    assert_eq!(compiled.bit_names, ["m0", "m1", "out"]);
    assert_eq!(compiled.lines, [5, 6, 6, 7, 7, 8, 9, 10, 11, 12, 12]);
    // And it teleports: `out` reads 1 with probability sin²(π/3) = 3/4.
    let o = Exact.outcomes(&Ops::ideal(&compiled.circuit)).unwrap();
    assert!((o.probability_bit_is_one(2) - 0.75).abs() < 1e-12);
}

#[test]
fn registers_spread_over_their_elements_and_sync_gathers_them() {
    let compiled =
        compile("qubit q[3], a\nbit m[3]\nq.h\nq.sync(a)\nq[0].cnot(q[2])\nq => m").unwrap();
    let mut c = Circuit::new(4, 3);
    c.h(0).unwrap().h(1).unwrap().h(2).unwrap();
    c.sync(&[0, 1, 2, 3]).unwrap();
    c.cnot(0, 2).unwrap();
    c.measure(0, 0)
        .unwrap()
        .measure(1, 1)
        .unwrap()
        .measure(2, 2)
        .unwrap();
    assert_eq!(compiled.circuit, c);
    assert_eq!(compiled.qubit_names, ["q[0]", "q[1]", "q[2]", "a"]);
}

#[test]
fn blocks_condition_everything_inside_and_nested_blocks_need_both_bits() {
    let compiled = compile(
        "qubit a\nbit m, n\na.h => m; a.h => n\nwhen m {\n  a.x\n  when !n { a.reset; a => n }\n}",
    )
    .unwrap();
    let both = Condition::is_one(0).and(&Condition::is_zero(1));
    let mut c = Circuit::new(1, 2);
    c.h(0)
        .unwrap()
        .measure(0, 0)
        .unwrap()
        .h(0)
        .unwrap()
        .measure(0, 1)
        .unwrap();
    c.when(Condition::is_one(0), on(Gate::X, &[0])).unwrap();
    c.when(both.clone(), Instruction::Reset { qubit: 0 })
        .unwrap();
    c.when(both, Instruction::Measure { qubit: 0, bit: 1 })
        .unwrap();
    assert_eq!(compiled.circuit, c);
}

#[test]
fn every_operation_compiles_to_its_gate() {
    let compiled = compile(
        "qubit a, b\n\
         a.idle.x.y.z.h.s.s_inverse.t.t_inverse\n\
         a.phase(0.1).rx(0.2).ry(0.3).rz(0.4).rotation(0, 0, 2, 0.5)\n\
         a.cnot(b).cz(b).swap(b).controlled_phase(b, 0.6).reset.wait(1s)",
    )
    .unwrap();
    let gates: Vec<Gate> = compiled
        .circuit
        .instructions()
        .iter()
        .filter_map(|i| match i {
            Instruction::Gate { gate, .. } => Some(gate.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(
        gates,
        vec![
            Gate::Idle,
            Gate::X,
            Gate::Y,
            Gate::Z,
            Gate::H,
            Gate::S,
            Gate::SInverse,
            Gate::T,
            Gate::TInverse,
            Gate::Phase(0.1),
            Gate::Rx(0.2),
            Gate::Ry(0.3),
            Gate::Rz(0.4),
            Gate::rotation([0.0, 0.0, 1.0], 0.5).unwrap(),
            Gate::Cnot,
            Gate::Cz,
            Gate::Swap,
            Gate::ControlledPhase(0.6),
        ]
    );
    let tail = &compiled.circuit.instructions()[18..];
    assert_eq!(
        tail,
        &[
            Instruction::Reset { qubit: 0 },
            Instruction::Wait {
                qubit: 0,
                seconds: 1.0
            }
        ]
    );
}

#[test]
fn units_and_arithmetic_give_the_values_they_mean() {
    let angle = |text: &str| -> f64 {
        let compiled = compile(&format!("qubit a\na.rx({text})")).unwrap();
        match &compiled.circuit.instructions()[0] {
            Instruction::Gate {
                gate: Gate::Rx(angle),
                ..
            } => *angle,
            other => panic!("expected an rx, got {other:?}"),
        }
    };
    let close = |a: f64, b: f64| (a - b).abs() < 1e-15 * b.abs().max(1.0);
    assert!(close(angle("90deg"), PI / 2.0));
    assert!(close(angle("2pi/3"), 2.0 * PI / 3.0));
    assert!(close(angle("pi"), PI));
    assert!(close(angle("1 + 2*3 - 8/2/2"), 5.0));
    assert!(close(angle("-(1 - 3) * 2"), 4.0));
    assert!(close(angle("100ns / 50ns"), 2.0));
    let wait = |text: &str| -> f64 {
        let compiled = compile(&format!("qubit a\na.wait({text})")).unwrap();
        match compiled.circuit.instructions()[0] {
            Instruction::Wait { seconds, .. } => seconds,
            ref other => panic!("expected a wait, got {other:?}"),
        }
    };
    assert!(close(wait("200ns"), 200e-9));
    assert!(close(wait("1.5us"), 1.5e-6));
    assert!(close(wait("1.5µs"), 1.5e-6));
    assert!(close(wait("1.5μs"), 1.5e-6));
    assert!(close(wait("2ms"), 2e-3));
    assert!(close(wait("1us + 500ns"), 1.5e-6));
    assert!(close(wait("3 * 100ns"), 300e-9));
    assert!(close(wait("1us / 4"), 250e-9));
}

#[test]
fn quantities_of_the_wrong_kind_are_rejected() {
    assert_eq!(error("qubit a\na.rx(200ns)").1, 6);
    assert!(error("qubit a\na.rx(200ns)").2.contains("this is a time"));
    assert!(error("qubit a\na.wait(5)").2.contains("needs a time"));
    assert!(error("qubit a\na.wait(-5ns)").2.contains("negative"));
    assert_eq!(error("qubit a\na.wait(1ns + 1)").1, 12);
    assert!(error("qubit a\na.wait(1ns * 1ns)")
        .2
        .contains("time times a time"));
    assert!(error("qubit a\na.rx(1 / 1ns)").2.contains("frequency"));
    assert!(error("qubit a\na.rx(1 / 0)").2.contains("finite"));
    assert!(error("qubit a\na.rx(2parsec)")
        .2
        .contains("`parsec` is not a unit"));
}

#[test]
fn names_are_checked_where_they_are_used() {
    assert_eq!(
        error("qubit a\nb.h"),
        (
            2,
            1,
            "`b` is not declared; declare it with `qubit b` first".to_string()
        )
    );
    assert_eq!(
        error("qubit a\nbit a"),
        (2, 5, "`a` is already declared, on line 1".to_string())
    );
    assert!(error("qubit when").2.contains("reserved"));
    assert!(error("qubit q[0]").2.contains("no elements"));
    assert_eq!(error("qubit a\nbit m\nm.h").2, "`m` is a bit, not a qubit");
    assert_eq!(
        error("qubit a\nbit m\na => a").2,
        "`a` is a qubit, not a bit"
    );
    assert_eq!(
        error("qubit a, b\na.rx(b)").2,
        "`b` is a qubit, not a number"
    );
    assert!(error("qubit a\na.rx(theta)")
        .2
        .contains("`theta` is not a known number"));
    assert!(error("qubit q[2]\nq[2].h").2.contains("does not exist"));
    assert!(error("qubit a\na[0].h").2.contains("not a register"));
    assert!(error("qubit a\nbit m[2]\nwhen m { a.x }")
        .2
        .contains("pick one element"));
    assert!(error("qubit a, q[2]\na.cnot(q)")
        .2
        .contains("pick one element"));
    assert!(error("qubit q[2]\nbit m[3]\nq => m")
        .2
        .contains("sizes must match"));
    assert!(error("qubit a\nbit m\nwhen m { qubit b }")
        .2
        .contains("outside `when`"));
    assert!(error("qubit a\na.cx(a)")
        .2
        .contains("`cx` is not an operation"));
    assert!(error("qubit a\na.h(1)")
        .2
        .contains("takes no arguments, not 1"));
    assert!(error("qubit a\na.cnot(1)").2.contains("expected a qubit"));
}

#[test]
fn what_the_circuit_rejects_is_reported_at_the_instruction() {
    assert_eq!(
        error("qubit a\n\n  a.h.cnot(a)"),
        (3, 7, "qubit 0 is given twice to one operation".to_string())
    );
    assert_eq!(
        error("qubit a\nbit m\nwhen m {\n  a.wait(10ns)\n}"),
        (
            4,
            5,
            "a `wait` cannot be conditioned on classical bits".to_string()
        )
    );
    assert!(error("qubit a\na.rotation(0, 0, 0, 1)").2.contains("axis"));
}

/// A Toffoli made of controlled phases: the phases add up to (π/2)(x + y − x⊕y) = π·x·y on
/// t = 1 after the first `H`, so the `H`s around them flip t exactly when x = y = 1.
const TOFFOLI: &str = "\
gate toffoli(x, y, t) {
  t.h
  y.controlled_phase(t, pi/2)
  x.cnot(y)
  y.controlled_phase(t, -pi/2)
  x.cnot(y)
  x.controlled_phase(t, pi/2)
  t.h
}
";

/// The Toffoli's seven gates on qubits `x`, `y`, `t`, added to `c` by hand.
fn toffoli_by_hand(c: &mut Circuit, x: usize, y: usize, t: usize) {
    c.h(t).unwrap();
    c.add(on(Gate::ControlledPhase(PI / 2.0), &[y, t])).unwrap();
    c.cnot(x, y).unwrap();
    c.add(on(Gate::ControlledPhase(-PI / 2.0), &[y, t]))
        .unwrap();
    c.cnot(x, y).unwrap();
    c.add(on(Gate::ControlledPhase(PI / 2.0), &[x, t])).unwrap();
    c.h(t).unwrap();
}

#[test]
fn a_custom_gate_is_its_body_written_out_with_the_qubits_it_is_given() {
    let compiled = compile(&format!("{TOFFOLI}qubit a, b, c\nc.toffoli(a, b)\nb.h")).unwrap();
    let mut c = Circuit::new(3, 0);
    toffoli_by_hand(&mut c, 2, 0, 1);
    c.h(1).unwrap();
    assert_eq!(compiled.circuit, c);
    // Every instruction of the call carries the call's line, 11, not the body's.
    assert_eq!(compiled.lines, [11, 11, 11, 11, 11, 11, 11, 12]);
    assert_eq!(
        compiled.gate_calls,
        [GateCall {
            name: "toffoli".to_string(),
            instructions: 0..7,
            qubits: vec![
                (2, "x".to_string()),
                (0, "y".to_string()),
                (1, "t".to_string())
            ],
        }]
    );
}

#[test]
fn the_toffoli_gate_flips_its_target_only_when_both_controls_are_one() {
    for input in 0..8u64 {
        let prepare: String = (0..3)
            .filter(|q| (input >> q) & 1 == 1)
            .map(|q| format!("q[{q}].x\n"))
            .collect();
        let source =
            format!("{TOFFOLI}qubit q[3]\nbit m[3]\n{prepare}q[0].toffoli(q[1], q[2])\nq => m");
        let compiled = compile(&source).unwrap();
        let o = Exact.outcomes(&Ops::ideal(&compiled.circuit)).unwrap();
        let expected = if input & 0b011 == 0b011 {
            input ^ 0b100
        } else {
            input
        };
        assert!(
            (o.probability(expected) - 1.0).abs() < 1e-12,
            "input {input:03b} should give {expected:03b}"
        );
    }
}

#[test]
fn angle_parameters_take_the_values_a_call_gives() {
    let compiled = compile(
        "gate turn(q, theta, phi) { q.rx(theta / 2).rz(phi - theta) }\nqubit a\na.turn(90deg, pi)",
    )
    .unwrap();
    let mut c = Circuit::new(1, 0);
    c.rx(PI / 4.0, 0).unwrap().rz(PI / 2.0, 0).unwrap();
    assert_eq!(compiled.circuit, c);
}

#[test]
fn gates_use_gates_defined_above_and_a_conditioned_call_conditions_every_piece() {
    let source = format!(
        "{TOFFOLI}\
gate cswap(c, a, b) {{
  b.cnot(a)
  c.toffoli(a, b)
  b.cnot(a)
}}
qubit q[3], s
bit m
s.h => m
when m {{ q[0].cswap(q[1], q[2]) }}
q.cswap(s, q[0])"
    );
    // The register spreads: one call on each of q[0], q[1], q[2], and q[0].cswap(s, q[0]) is
    // given q[0] twice.
    let (line, column, message) = error(&source);
    assert_eq!((line, column), (19, 12));
    assert_eq!(
        message,
        "`cswap` is given qubit `q[0]` twice; its qubits must be different"
    );

    let compiled = compile(source.trim_end_matches("q.cswap(s, q[0])")).unwrap();
    let mut by_hand = Circuit::new(4, 1);
    by_hand.cnot(2, 1).unwrap();
    toffoli_by_hand(&mut by_hand, 0, 1, 2);
    by_hand.cnot(2, 1).unwrap();
    let mut c = Circuit::new(4, 1);
    c.h(3).unwrap().measure(3, 0).unwrap();
    for instruction in by_hand.instructions() {
        c.when(Condition::is_one(0), instruction.clone()).unwrap();
    }
    assert_eq!(compiled.circuit, c);
    // One record for the outer call; the Toffoli inside it has none of its own.
    assert_eq!(compiled.gate_calls.len(), 1);
    assert_eq!(compiled.gate_calls[0].name, "cswap");
    assert_eq!(compiled.gate_calls[0].instructions, 2..11);
}

#[test]
fn a_definition_is_checked_where_it_is_written() {
    // A body may use only its parameters, each as one kind, and gates only.
    assert_eq!(
        error("qubit a\ngate g(x) { a.h }"),
        (
            2,
            13,
            "`a` is not a parameter of `g`; a gate's body can use only its parameters, its loop \
             variables and `pi`"
                .to_string()
        )
    );
    assert_eq!(
        error("gate g(x, y) {\n  x.cnot(y)\n  x.rx(y)\n}"),
        (
            3,
            8,
            "`y` is used as a qubit on line 2, so it cannot be used as a number here".to_string()
        )
    );
    assert!(error("gate g(x, y) { x.h }")
        .2
        .contains("`y` is never used"));
    assert!(error("gate g(x, theta) { x.rx(theta) }\nqubit a\na.g(1ns)")
        .2
        .contains("this is a time"));
    assert!(error("gate g(x) { x => m }").2.contains("cannot measure"));
    assert!(error("gate g(x) { x.reset }").2.contains("not a gate"));
    assert!(error("gate g(x) { x.wait(1ns) }").2.contains("not a gate"));
    assert!(error("bit m\ngate g(x) { when m { x.h } }")
        .2
        .contains("put the `when` around"));
    assert!(error("gate g(x) { qubit b }").2.contains("outside gate"));
    assert!(error("gate g(x) { gate f(y) { y.h } }")
        .2
        .contains("top level"));
    assert!(error("gate g(x) { x.g }").2.contains("cannot use itself"));
    assert!(error("gate g(x) { x.f }\ngate f(x) { x.h }")
        .2
        .contains("not one defined above"));
    assert!(error("gate g(x) { x[0].h }").2.contains("no `[ ]`"));
    // The first parameter is the subject, so it must be a qubit.
    assert!(error("gate g(theta, x) { x.rx(theta) }")
        .2
        .contains("first parameter is the qubit"));
    // Names.
    assert!(error("gate cnot(x) { x.h }").2.contains("already a word"));
    assert!(error("gate g(x) { x.h }\ngate g(y) { y.x }")
        .2
        .contains("already defined, on line 1"));
    assert!(error("gate g(x, x) { x.h }")
        .2
        .contains("already has a parameter"));
    assert!(error("gate g(pi) { pi.h }").2.contains("reserved"));
    assert!(error("qubit gate").2.contains("reserved"));
    assert!(error("bit m\nwhen m { gate g(x) { x.h } }")
        .2
        .contains("outside `when`"));
}

#[test]
fn a_call_is_checked_where_it_is_made() {
    let define = "gate g(x, y, theta) { x.cnot(y).rx(theta) }\nqubit a, b\n";
    assert_eq!(
        error(&format!("{define}a.g(b)")).2,
        "`g` takes 2 arguments, not 1"
    );
    assert!(error(&format!("{define}a.g(1, 2)"))
        .2
        .contains("expected a qubit"));
    assert!(error(&format!("{define}a.g(b, b)"))
        .2
        .contains("`b` is a qubit, not a number"));
    // A problem in the values is found at the call; the circuit's own errors point at it too.
    assert_eq!(error(&format!("{define}a.g(b, 1/0)")).0, 3);
    let unknown = error(&format!("{define}a.f"));
    assert!(unknown
        .2
        .contains("`f` is not an operation or a gate defined above"));
    assert!(unknown.2.ends_with("the gates defined so far: g"));
}

/// An inverse quantum Fourier transform on a register of any size, written with loops. Qubit
/// `q[j]` carries the phase of `2ʲ·y/2ⁿ` turns; `q[n−1]` holds only the lowest bit of `y`, so it
/// is decoded first, and each qubit after it has the phases of the bits already found removed.
/// The bits come out reversed: `q[n−1−k]` holds bit `k` of `y`.
const INVERSE_QFT: &str = "\
gate inverse_qft(q[]) {
  for i in 0..len(q) {
    for k in len(q) - i..len(q) {
      q[k].controlled_phase(q[len(q) - 1 - i], -pi/2^(k - len(q) + 1 + i))
    }
    q[len(q) - 1 - i].h
  }
}
";

#[test]
fn a_loop_writes_its_body_once_for_each_value_from_its_start_up_to_its_end() {
    let compiled = compile("qubit q[4]\nfor i in 0..3 { q[i].cnot(q[i + 1]) }").unwrap();
    let mut c = Circuit::new(4, 0);
    c.cnot(0, 1)
        .unwrap()
        .cnot(1, 2)
        .unwrap()
        .cnot(2, 3)
        .unwrap();
    assert_eq!(compiled.circuit, c);
    assert_eq!(compiled.lines, [2, 2, 2]);
    // A range whose end is at or below its start runs no times.
    for empty in ["2..2", "3..1"] {
        let compiled = compile(&format!("qubit q[4]\nfor i in {empty} {{ q[i].h }}")).unwrap();
        assert!(compiled.circuit.instructions().is_empty(), "{empty}");
    }
    // Loops nest, go inside `when`, and their variables work in angles: k = 1, 2, 3.
    let compiled = compile(
        "qubit a, b\nbit m\na => m\nwhen m {\n  for k in 1..4 {\n    for j in 0..1 { b.rz(pi/2^k + j) }\n  }\n}",
    )
    .unwrap();
    let mut c = Circuit::new(2, 1);
    c.measure(0, 0).unwrap();
    for k in 1..4 {
        let rz = on(Gate::Rz(PI / 2f64.powi(k)), &[1]);
        c.when(Condition::is_one(0), rz).unwrap();
    }
    assert_eq!(compiled.circuit, c);
}

#[test]
fn the_inverse_fourier_transform_on_any_size_turns_each_phase_ramp_into_its_number() {
    // Prepare the phase ramp of y on n qubits (qubit j turned by 2π·2ʲ·y/2ⁿ), and the inverse
    // transform must give y exactly, read with the bits reversed.
    for n in 1..=4u32 {
        let size = 1u64 << n;
        for y in 0..size {
            let ramp: String = (0..n)
                .map(|j| format!("c[{j}].phase(2pi * {} / {size})\n", (1u64 << j) * y))
                .collect();
            let read: String = (0..n)
                .map(|k| format!("c[{}] => m[{k}]\n", n - 1 - k))
                .collect();
            let source =
                format!("{INVERSE_QFT}qubit c[{n}]\nbit m[{n}]\nc.h\n{ramp}c.inverse_qft\n{read}");
            let compiled = compile(&source).unwrap();
            let o = Exact.outcomes(&Ops::ideal(&compiled.circuit)).unwrap();
            assert!(
                (o.probability(y) - 1.0).abs() < 1e-12,
                "n = {n}, y = {y}: {:?}",
                o.probabilities
            );
            // A register as the first parameter takes the subject whole: one call, not n.
            assert_eq!(compiled.gate_calls.len(), 1);
            let n = n as usize;
            assert_eq!(compiled.gate_calls[0].qubits.len(), n);
            assert_eq!(
                compiled.gate_calls[0].qubits[n - 1].1,
                format!("q[{}]", n - 1)
            );
        }
    }
}

#[test]
fn register_parameters_take_any_register_or_one_qubit() {
    let source = "\
gate fan(c, t[]) {
  for i in 0..len(t) { c.cnot(t[i]) }
}
qubit a, r[3], s
a.fan(r)
a.fan(s)
r[0].fan(r)";
    let (line, column, message) = error(source);
    assert_eq!((line, column), (7, 10));
    assert!(message.contains("given qubit `r[0]` twice"));
    let compiled = compile(source.trim_end_matches("\nr[0].fan(r)")).unwrap();
    let mut c = Circuit::new(5, 0);
    c.cnot(0, 1)
        .unwrap()
        .cnot(0, 2)
        .unwrap()
        .cnot(0, 3)
        .unwrap();
    c.cnot(0, 4).unwrap();
    assert_eq!(compiled.circuit, c);
    // An index past the register a call gives is found at the call.
    let (line, _, message) = error("gate g(q[]) { q[2].h }\nqubit r[2]\nr.g");
    assert_eq!(line, 3);
    assert!(message.contains("`q` has 2 elements, so `q[2]` does not exist"));
}

#[test]
fn powers_take_plain_numbers() {
    let angle = |text: &str| -> f64 {
        let compiled = compile(&format!("qubit a, q\na.rx({text})")).unwrap();
        match &compiled.circuit.instructions()[0] {
            Instruction::Gate {
                gate: Gate::Rx(angle),
                ..
            } => *angle,
            other => panic!("expected an rx, got {other:?}"),
        }
    };
    assert_eq!(angle("2^3^2"), 512.0);
    assert_eq!(angle("-2^2"), -4.0);
    assert_eq!(angle("2^-1"), 0.5);
    assert_eq!(angle("len(q)"), 1.0, "a single qubit is a register of one");
    assert!(error("qubit a\na.rx(2ns^2)").2.contains("plain numbers"));
    assert!(error("qubit a\na.rx(0^-1)").2.contains("finite"));
}

#[test]
fn a_remainder_is_what_is_left_after_whole_division_and_never_negative() {
    let angle = |text: &str| -> f64 {
        let compiled = compile(&format!("qubit a\na.rx({text})")).unwrap();
        match &compiled.circuit.instructions()[0] {
            Instruction::Gate {
                gate: Gate::Rx(angle),
                ..
            } => *angle,
            other => panic!("expected an rx, got {other:?}"),
        }
    };
    // a = ⌊a/b⌋·b + ρ with 0 ≤ ρ < b, checked against that definition over a range of each.
    for a in -30..=30 {
        for b in 1..=7 {
            let rho = angle(&format!("({a}) % {b}"));
            let q = (f64::from(a) / f64::from(b)).floor();
            assert_eq!(q * f64::from(b) + rho, f64::from(a), "{a} % {b}");
            assert!((0.0..f64::from(b)).contains(&rho), "{a} % {b} = {rho}");
        }
    }
    // The constant a modular multiplier adds: 16·2⁴ mod 21 = 256 mod 21 = 4.
    assert_eq!(angle("(16 * 2^4) % 21"), 4.0);
    // Exact up to 2⁵³: (2⁵³ − 1) mod 10 = 9007199254740991 mod 10 = 1.
    assert_eq!(angle("(2^53 - 1) % 10"), 1.0);
    assert!(error("qubit a\na.rx(5 % 0)").2.contains("at least 1"));
    assert!(error("qubit a\na.rx(5 % -2)").2.contains("at least 1"));
    assert!(error("qubit a\na.rx(5.5 % 2)").2.contains("whole numbers"));
    assert!(error("qubit a\na.rx(pi % 2)").2.contains("whole numbers"));
    let (line, column, message) = error("qubit a\na.wait(5ns % 2)");
    assert_eq!((line, column), (2, 12));
    assert!(message.contains("without units"));
}

#[test]
fn loops_are_checked_where_they_are_written() {
    assert!(error("qubit q[2]\nfor i in 0..1.5 { q[i].h }")
        .2
        .contains("a loop's end must be a whole number, but this comes to 1.5"));
    assert!(error("qubit q[2]\nfor i in 0..2ns { q[0].h }")
        .2
        .contains("not a time"));
    assert!(error("qubit q[2]\nfor i in 0..2 { q[i - 1].h }")
        .2
        .contains("cannot be negative"));
    assert!(error("qubit q[2]\nfor i in 0..2 { q[i / 2].h }")
        .2
        .contains("an index must be a whole number"));
    assert!(error("qubit q[2]\nfor i in 0..3 { q[i].h }")
        .2
        .contains("`q[2]` does not exist"));
    assert!(error("qubit q[2]\nfor q in 0..2 { }")
        .2
        .contains("already declared"));
    assert!(error("for i in 0..2 { for i in 0..2 { } }")
        .2
        .contains("already used"));
    assert!(error("for pi in 0..2 { }").2.contains("reserved"));
    assert!(error("for i in 0..2 { qubit a }")
        .2
        .contains("outside `for` loops"));
    assert!(error("for i in 0..2 { gate g(a) { a.h } }")
        .2
        .contains("outside `for` loops"));
    assert!(error("qubit a\nfor i in 0..2 { a.h }\na.rx(i)")
        .2
        .contains("`i` is not a known number"));
    assert!(error("qubit a\nfor i in 0..2 { i.h }")
        .2
        .contains("`i` is a number, not a qubit"));
    // A loop too long to write out stops with an error at once, even with an empty body.
    let (line, _, message) = error("for i in 0..1000000000 { }");
    assert_eq!(line, 1);
    assert!(message.contains("more than 100000"));
}

#[test]
fn register_parameters_and_loop_variables_are_checked_at_the_definition() {
    assert!(error("gate g(q[]) { q.cnot(q) }")
        .2
        .contains("pick one element"));
    assert!(error("gate g(q[], x) { x.rx(q) }")
        .2
        .contains("`q` is a register, not a number"));
    assert!(error("gate g(x) { x[0].h }").2.contains("written `x[]`"));
    assert!(error("gate g(x) { for i in 0..len(x) { x.h } }")
        .2
        .contains("`len` takes a register parameter"));
    assert!(error("gate g(x) { for i in 0..2 { i.h } }")
        .2
        .contains("loop variable"));
    assert!(error("gate g(x) { for x in 0..2 { } }")
        .2
        .contains("already used in `g`"));
    // A number parameter can be a loop's bound.
    let compiled =
        compile("gate times(x, n) { for i in 0..n { x.x } }\nqubit a\na.times(3)").unwrap();
    assert_eq!(compiled.circuit.instructions().len(), 3);
    // Gates each calling the one before twice write the first out 2ᵏ times: 2¹⁷ = 131 072 is past
    // the limit, and the error says so at the call.
    let mut doubling = "gate g0(a) { a.x }\n".to_string();
    for k in 1..18 {
        doubling += &format!("gate g{k}(a) {{ a.g{}; a.g{} }}\n", k - 1, k - 1);
    }
    let (line, column, message) = error(&format!("{doubling}qubit q\nq.g17"));
    assert_eq!((line, column), (20, 3));
    assert!(message.contains("more than 100000"));
}
