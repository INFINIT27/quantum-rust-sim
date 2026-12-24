//! Tests for `diagram.rs`: the column layout's two promises (glyphs never overlap, and each wire
//! keeps the circuit's order), and the labels.

use quantum_sim::lang::compile;

use super::*;

fn diagram(source: &str) -> Diagram {
    let c = compile(source).unwrap();
    Diagram::of(&c)
}

#[test]
fn gates_on_separate_wires_share_a_column_and_a_shared_wire_moves_right() {
    let d = diagram("qubit a, b, c\na.h; c.x\na.cnot(b)\nc.z");
    let columns: Vec<usize> = d.items.iter().map(|i| i.column).collect();
    // h(a) and x(c) together; the CNOT after h(a); z(c) after x(c), beside the CNOT.
    assert_eq!(columns, vec![0, 0, 1, 1]);
    assert_eq!(d.columns, 2);
    assert_eq!(d.wires, ["a", "b", "c"]);
}

#[test]
fn a_vertical_line_blocks_every_wire_it_crosses() {
    // The CNOT from a to c crosses b, so b's gate cannot share its column.
    let d = diagram("qubit a, b, c\na.cnot(c)\nb.h");
    assert_eq!(d.items[1].column, 1);
    // A measurement's line runs down to its bit, crossing every qubit below.
    let d = diagram("qubit a, b\nbit m\na => m\nb.h");
    assert_eq!(d.items[0].span(), (0, 2));
    assert_eq!(d.items[1].column, 1);
}

#[test]
fn no_two_glyphs_overlap_and_each_wire_keeps_its_order() {
    let d = diagram(include_str!("../src/examples/teleport.qsim"));
    for (i, a) in d.items.iter().enumerate() {
        for b in &d.items[i + 1..] {
            let ((a_low, a_high), (b_low, b_high)) = (a.span(), b.span());
            if a_low <= b_high && b_low <= a_high {
                assert!(a.column < b.column, "{a:?} and {b:?} share wires");
            }
        }
    }
}

#[test]
fn a_conditioned_gate_reaches_down_to_its_bits() {
    let d = diagram("qubit a, b\nbit m, n\na => m\nwhen m { when !n { b.x } }");
    let x = &d.items[1];
    assert_eq!(x.condition, vec![(2, true), (3, false)]);
    assert_eq!(x.span(), (1, 3));
    assert_eq!(
        x.glyph,
        Glyph::Box {
            wire: 1,
            label: "X".to_string()
        }
    );
    assert_eq!(x.column, 1, "after the measurement that writes m");
}

#[test]
fn each_instruction_gets_its_glyph() {
    let d = diagram(
        "qubit a, b\nbit m\na.cz(b).swap(b).controlled_phase(b, pi/4)\na.reset.wait(1.5us)\n\
         a.sync(b)\nb => m",
    );
    let glyphs: Vec<Glyph> = d.items.iter().map(|i| i.glyph.clone()).collect();
    assert_eq!(
        glyphs,
        vec![
            Glyph::Pair {
                first: (0, Mark::Dot),
                second: (1, Mark::Dot)
            },
            Glyph::Pair {
                first: (0, Mark::Cross),
                second: (1, Mark::Cross)
            },
            Glyph::Pair {
                first: (0, Mark::Dot),
                second: (1, Mark::Labelled("P(π/4)".to_string()))
            },
            Glyph::Box {
                wire: 0,
                label: "|0⟩".to_string()
            },
            Glyph::Box {
                wire: 0,
                label: "wait 1.5 µs".to_string()
            },
            Glyph::Barrier { wires: vec![0, 1] },
            Glyph::Measure { qubit: 1, bit: 2 },
        ]
    );
}

#[test]
fn angles_read_as_fractions_of_pi_when_they_are_one() {
    assert_eq!(angle_label(0.0), "0");
    assert_eq!(angle_label(PI), "π");
    assert_eq!(angle_label(-PI), "-π");
    assert_eq!(angle_label(PI / 2.0), "π/2");
    assert_eq!(angle_label(2.0 * PI / 3.0), "2π/3");
    assert_eq!(angle_label(-3.0 * PI / 4.0), "-3π/4");
    assert_eq!(angle_label(4.0 * PI), "4π");
    assert_eq!(angle_label(0.7), "0.700");
    assert_eq!(
        angle_label(PI / 9.0),
        "0.349",
        "9 is past the largest denominator"
    );
    assert_eq!(gate_label(&Gate::Ry(PI / 2.0)), "Ry(π/2)");
    assert_eq!(gate_label(&Gate::TInverse), "T†");
}

#[test]
fn durations_take_the_unit_that_keeps_them_readable() {
    assert_eq!(seconds_label(200e-9), "200 ns");
    assert_eq!(seconds_label(1.5e-6), "1.5 µs");
    assert_eq!(seconds_label(80e-6), "80 µs");
    assert_eq!(seconds_label(2e-3), "2 ms");
    assert_eq!(seconds_label(3.0), "3 s");
    assert_eq!(seconds_label(0.0), "0 s");
}

/// A two-gate custom gate, so its box is easy to check.
const FLIP_BOTH: &str = "gate flip_both(a, b) { a.x; b.x }\n";

#[test]
fn a_custom_gate_is_one_box_across_its_qubits_standing_for_all_its_instructions() {
    let d = diagram(&format!(
        "{FLIP_BOTH}qubit p, q, r\nbit m\np.h\nr.flip_both(p)\nq.h\np => m\nwhen m {{ q.flip_both(r) }}"
    ));
    assert_eq!(d.items.len(), 5);
    let call = &d.items[1];
    assert_eq!(
        call.glyph,
        Glyph::Custom {
            label: "flip_both".to_string(),
            wires: vec![(2, "a".to_string()), (0, "b".to_string())],
        }
    );
    assert_eq!(call.instructions, 1..3);
    // Its box spans p to r, so q's H cannot share its column although q is not one of its qubits.
    assert_eq!(call.span(), (0, 2));
    assert_eq!(
        (d.items[0].column, call.column, d.items[2].column),
        (0, 1, 2)
    );
    // A conditioned call is one box reaching down to its bit.
    let conditioned = &d.items[4];
    assert_eq!(conditioned.condition, vec![(3, true)]);
    assert_eq!(conditioned.instructions, 5..7);
    assert_eq!(conditioned.span(), (1, 3));
    // Every instruction is in exactly one item, in circuit order.
    let covered: Vec<usize> = d
        .items
        .iter()
        .flat_map(|i| i.instructions.clone())
        .collect();
    assert_eq!(covered, (0..7).collect::<Vec<_>>());
}

#[test]
fn the_shor_example_lays_out_without_overlaps() {
    let d = diagram(include_str!("../src/examples/shor15.qsim"));
    for (i, a) in d.items.iter().enumerate() {
        for b in &d.items[i + 1..] {
            let ((a_low, a_high), (b_low, b_high)) = (a.span(), b.span());
            if a_low <= b_high && b_low <= a_high {
                assert!(a.column < b.column, "{a:?} and {b:?} share wires");
            }
        }
    }
    let custom = d
        .items
        .iter()
        .filter(|i| matches!(i.glyph, Glyph::Custom { .. }))
        .count();
    assert_eq!(custom, 4); // set, ×7, ×4 and iqft
}
