//! Tests for `run.rs`: what a run prints, exact and sampled, with and without a device file, and
//! every error at its file and place.

use super::*;
use crate::options::Options;
use quantum_sim::engine::Engine;
use std::path::PathBuf;

/// A Bell pair, measured.
const BELL: &str = "qubit a, b\nbit m[2]\na.h.cnot(b)\na => m[0]; b => m[1]\n";

/// A device whose only imperfection is readout: each bit misread one time in ten.
const MISREADS: &str = "qubit 0..2 { readout 10%, 10% }\ngate h, cnot {}\nlink 0, 1\n";

fn options(engine: EngineChoice, expect: &[&str]) -> Options {
    Options {
        program: PathBuf::from("bell.qsim"),
        device: None,
        transpile: false,
        chip: None,
        circuit: false,
        engine,
        shots: 4000,
        seed: 7,
        expect: expect.iter().map(|s| s.to_string()).collect(),
        top: 16,
    }
}

fn sources<'a>(program: &'a str, device: Option<&'a str>) -> Sources<'a> {
    Sources {
        program_name: "bell.qsim",
        program,
        device: device.map(|text| ("chip.qdev", text)),
    }
}

/// The printed outcome rows, as (bits as printed, probability, standard error).
fn rows(printed: &str) -> Vec<(String, f64, f64)> {
    printed
        .lines()
        .skip_while(|l| !l.starts_with("outcome"))
        .skip(1)
        .take_while(|l| !l.is_empty())
        .filter(|l| !l.starts_with('…'))
        .map(|l| {
            let (bits, numbers) = l.split_at(l.find("  ").expect("two spaces before the number"));
            let mut parts = numbers.split('±').map(|s| s.trim().parse::<f64>().unwrap());
            let p = parts.next().unwrap();
            (bits.trim().to_string(), p, parts.next().unwrap_or(0.0))
        })
        .collect()
}

#[test]
fn an_ideal_bell_pair_prints_its_outcomes_and_measuring_it_leaves_only_its_z_correlation() {
    // Expectations are taken in the final state, after the measurements. Measuring both qubits in
    // Z leaves |00⟩ or |11⟩, half the time each: Z⊗Z is still +1, but the X⊗X and Y⊗Y
    // correlations of the pair are gone with its superposition.
    let printed = run(
        sources(BELL, None),
        &options(
            EngineChoice::Exact,
            &["Z(a)", "Z(a)*Z(b)", "X(a)*X(b)", "Y(a)*Y(b)"],
        ),
    )
    .unwrap();
    assert_eq!(
        printed,
        "\
program  bell.qsim
device   ideal (no noise)
engine   exact
size     2 qubits, 2 bits, 4 instructions

outcome (m[0] m[1])  probability
0 0                  0.5000
1 1                  0.5000

expectation  value
Z(a)         +0.0000
Z(a)*Z(b)    +1.0000
X(a)*X(b)    +0.0000
Y(a)*Y(b)    +0.0000
"
    );
}

#[test]
fn a_device_file_of_misreads_moves_each_bit_one_time_in_ten() {
    // The pair is perfect; each bit is then misread with probability 0.1, independently. The two
    // bits disagree when exactly one is misread: 2·0.1·0.9 = 0.18, split between 01 and 10.
    let printed = run(
        sources(BELL, Some(MISREADS)),
        &options(EngineChoice::Exact, &[]),
    )
    .unwrap();
    assert!(printed.contains("device   chip.qdev\n"));
    let found = rows(&printed);
    let p = |bits: &str| found.iter().find(|r| r.0 == bits).unwrap().1;
    assert_eq!((p("0 0"), p("1 1")), (0.41, 0.41));
    assert_eq!((p("0 1"), p("1 0")), (0.09, 0.09));
}

#[test]
fn sampled_outcomes_lie_within_five_standard_errors_of_the_exact_ones() {
    let exact = rows(
        &run(
            sources(BELL, Some(MISREADS)),
            &options(EngineChoice::Exact, &[]),
        )
        .unwrap(),
    );
    let printed = run(
        sources(BELL, Some(MISREADS)),
        &options(EngineChoice::Trajectories, &["Z(a)*Z(b)"]),
    )
    .unwrap();
    assert!(printed.contains("engine   trajectories (4000 shots, seed 7)\n"));
    let sampled = rows(&printed);
    assert_eq!(sampled.len(), 4);
    for (bits, p, error) in &sampled {
        let truth = exact.iter().find(|r| &r.0 == bits).unwrap().1;
        // The printed error is √(p̂(1 − p̂)/N), rounded to four places.
        assert!((error - (p * (1.0 - p) / 4000.0).sqrt()).abs() < 1e-4);
        assert!(
            (p - truth).abs() <= 5.0 * error,
            "{bits}: {p} ± {error}, exact {truth}"
        );
    }
    // ⟨Z⊗Z⟩ of the state, before any misread: still exactly 1 in every shot, so no spread.
    assert!(
        printed.contains("Z(a)*Z(b)    +1.0000 ± 0.0000\n"),
        "{printed}"
    );
}

#[test]
fn only_the_likeliest_outcomes_are_printed_and_the_rest_are_summed() {
    let even = "qubit a, b, c\nbit m[3]\na.h; b.h; c.h\na => m[0]; b => m[1]; c => m[2]\n";
    let mut asked = options(EngineChoice::Exact, &[]);
    asked.top = 3;
    let printed = run(sources(even, None), &asked).unwrap();
    assert_eq!(rows(&printed).len(), 3);
    assert!(printed.contains("… 5 more outcomes, together 0.6250"));
}

#[test]
fn every_error_names_its_file_and_place() {
    let exact = options(EngineChoice::Exact, &[]);
    let error = |program, device| run(sources(program, device), &exact).unwrap_err();
    assert!(error("qubit a\na.hh\n", None).starts_with("bell.qsim:2:3: "));
    assert!(error(BELL, Some("qubit 0 { t1 5GHz }")).starts_with("chip.qdev:1:14: "));
    assert_eq!(
        error(BELL, Some("qubit 0..2 {}\ngate cnot {}\nlink 0, 1")),
        "chip.qdev: the device gives no duration for the `h` gate"
    );
    assert!(error(BELL, Some("qubit 0 {}\ngate h, cnot {}")).starts_with("chip.qdev: "));
    let wide = "qubit q[13]\nq.h\n";
    assert!(error(wide, None).contains("try `--engine trajectories`"));
    let ask = |expect: &str| {
        run(
            sources(BELL, None),
            &options(EngineChoice::Exact, &[expect]),
        )
        .unwrap_err()
    };
    assert!(ask("Z(c)").contains("the program has no qubit `c`"));
    assert!(ask("W(a)").contains("does not start with I, X, Y or Z"));
    assert!(ask("Z a").contains("needs its qubit in `( )`"));
    assert!(ask("Z(a)*X(a)").contains("given twice"));
}

#[test]
#[ignore = "needs a GPU; run with `cargo test --release -p quantum-run -- --ignored`"]
fn the_gpu_engine_prints_what_the_cpu_trajectory_engine_prints() {
    // Same seed, same draws (`quantum-gpu`'s own tests), so the same counts; the expectations
    // agree to the GPU's single precision.
    let cpu = run(
        sources(BELL, Some(MISREADS)),
        &options(EngineChoice::Trajectories, &[]),
    )
    .unwrap();
    let gpu = run(
        sources(BELL, Some(MISREADS)),
        &options(EngineChoice::Gpu, &[]),
    )
    .unwrap();
    assert_eq!(cpu.replace("trajectories", "gpu"), gpu);
}

/// The exact engine, through the library directly, agrees with what the runner printed.
#[test]
fn the_printed_numbers_are_the_engine_s_own() {
    let compiled = quantum_sim::lang::compile(BELL).unwrap();
    let device = quantum_sim::lang::read_device(MISREADS).unwrap();
    let program = NoiseModel::for_device(device)
        .unwrap()
        .compile(&compiled.circuit)
        .unwrap();
    let outcomes = Exact.outcomes(&program).unwrap();
    let printed = rows(
        &run(
            sources(BELL, Some(MISREADS)),
            &options(EngineChoice::Exact, &[]),
        )
        .unwrap(),
    );
    for (bits, p, _) in printed {
        let k = bits
            .split(' ')
            .enumerate()
            .map(|(b, d)| u64::from(d == "1") << b)
            .sum::<u64>();
        assert!((p - outcomes.probability(k)).abs() < 5e-5);
    }
}

#[test]
fn an_unmeasured_bell_pair_keeps_all_three_correlations() {
    // (|00⟩ + |11⟩)/√2: X⊗X swaps |00⟩ and |11⟩ and leaves it alone (+1); Y⊗Y = −(X⊗X)(Z⊗Z)
    // on it, so −1; Z⊗Z is +1; and each qubit alone is completely mixed, so ⟨Z(a)⟩ = 0.
    let pair = "qubit a, b\na.h.cnot(b)\n";
    let printed = run(
        sources(pair, None),
        &options(
            EngineChoice::Exact,
            &["Z(a)", "Z(a)*Z(b)", "X(a)*X(b)", "Y(a)*Y(b)"],
        ),
    )
    .unwrap();
    assert!(printed.contains("\nno bits are measured\n"));
    assert!(printed.ends_with(
        "\
expectation  value
Z(a)         +0.0000
Z(a)*Z(b)    +1.0000
X(a)*X(b)    +1.0000
Y(a)*Y(b)    -1.0000
"
    ));
}

#[test]
fn bits_are_printed_in_the_order_they_were_declared() {
    // Only the first declared bit reads 1, so the outcome prints as `1 0 0`, under `m[0] m[1] n`.
    let program = "qubit a, b, c\nbit m[2], n\na.x\na => m[0]; b => m[1]; c => n\n";
    let printed = run(sources(program, None), &options(EngineChoice::Exact, &[])).unwrap();
    assert!(
        printed.contains("outcome (m[0] m[1] n)  probability\n1 0 0                  1.0000\n"),
        "{printed}"
    );
}

#[test]
fn a_program_fitted_to_a_line_prints_what_it_cost_and_computes_the_same() {
    // Three qubits that all talk to each other, on a line of three that runs only turns about Z
    // and X and CZ: no placement puts every pair side by side, so routing must add a swap, and
    // one is enough.
    let triangle = "qubit a, b, c\nbit m[2]\na.ry(0.9).cnot(b)\nb.cnot(c).ry(0.4)\nc.cnot(a)\n\
                    a => m[0]; b => m[1]\n";
    let line = "qubit 0..3 {}\ngate rz, rx, cz {}\nlink 0, 1\nlink 1, 2\n";
    let expect = ["Z(a)*Z(c)", "Z(b)", "X(c)"];
    let mut fit = options(EngineChoice::Exact, &expect);
    fit.transpile = true;
    let fitted = run(sources(triangle, Some(line)), &fit).unwrap();
    let ideal = run(
        sources(triangle, None),
        &options(EngineChoice::Exact, &expect),
    )
    .unwrap();
    assert!(fitted.contains("placed   a→"));
    assert!(fitted.contains("1 swaps; two-qubit gates 3 → "), "{fitted}");
    // The same outcomes, and the same expectations though the qubits moved.
    assert_eq!(rows(&fitted), rows(&ideal));
    let values = |s: &str| -> Vec<f64> {
        s.lines()
            .skip_while(|l| !l.starts_with("expectation"))
            .skip(1)
            .map(|l| l.split_whitespace().last().unwrap().parse().unwrap())
            .collect()
    };
    let (a, b) = (values(&fitted), values(&ideal));
    assert_eq!(a.len(), 3);
    assert!(a.iter().any(|v| v.abs() > 0.1), "{a:?}");
    for (x, y) in a.iter().zip(&b) {
        assert!((x - y).abs() < 1e-4, "{a:?} {b:?}");
    }
    // Without fitting, the device refuses the program's gates.
    let refused = run(
        sources(triangle, Some(line)),
        &options(EngineChoice::Exact, &expect),
    );
    assert!(refused.unwrap_err().contains("chip.qdev"));
}

/// The printed line that starts with `label`, without the label.
fn printed<'a>(text: &'a str, label: &str) -> &'a str {
    text.lines()
        .find_map(|l| l.strip_prefix(label))
        .unwrap_or_else(|| panic!("no `{label}` line in\n{text}"))
}

#[test]
fn a_designed_chip_prints_a_plan_whose_coupling_follows_from_its_frequencies() {
    // GHZ on four qubits, on a 2 × 2 grid designed for it. The printed frequencies alone give
    // each coupler's ZZ again by the physics layer's formula, with the typical chip's coupling
    // and anharmonicity: the plan printed is the plan the device was built from. On this grid the
    // couplers' ZZ differ (one pair is detuned past the others, and its ZZ changes sign), so
    // each must be printed beside its own pair.
    let ghz = "qubit q[4]\nbit m[4]\nq[0].h\nfor i in 1..4 { q[0].cnot(q[i]) }\nq => m\n";
    let mut chip = options(EngineChoice::Exact, &[]);
    chip.chip = Some(quantum_sim::chip::Shape::Grid);
    chip.transpile = true;
    let text = run(sources(ghz, None), &chip).unwrap();
    assert!(text.contains("device   a grid chip of 4 qubits"), "{text}");
    let freq: Vec<f64> = printed(&text, "freq GHz")
        .split("  ")
        .map(|q| q.split_whitespace().last().unwrap().parse::<f64>().unwrap() * 1e9)
        .collect();
    let spec = quantum_sim::chip::typical_transmon().unwrap();
    let zz_line = printed(&text, "ZZ kHz");
    let mut couplers = 0;
    for coupler in zz_line.split("  ").map(str::trim).filter(|s| !s.is_empty()) {
        let (pair, khz) = coupler.split_once(' ').unwrap();
        let (a, b) = pair.split_once('-').unwrap();
        let (a, b): (usize, usize) = (a.parse().unwrap(), b.parse().unwrap());
        let zz = quantum_sim::physics::zz_shift_hz(
            spec.exchange_hz,
            freq[a],
            freq[b],
            spec.anharmonicity_hz,
            spec.anharmonicity_hz,
        )
        .unwrap();
        // Printed to 1 MHz in frequency and 1 kHz in ZZ: ZZ moves about 0.3 kHz per MHz here.
        assert!(
            (zz / 1e3 - khz.parse::<f64>().unwrap()).abs() < 2.0,
            "{coupler}"
        );
        couplers += 1;
    }
    assert_eq!(couplers, 4, "{zz_line}");
    // The GHZ state survives the chip: 0000 and 1111 are still the likeliest two outcomes.
    let top: Vec<String> = rows(&text).into_iter().take(2).map(|r| r.0).collect();
    assert!(top.contains(&"0 0 0 0".to_string()) && top.contains(&"1 1 1 1".to_string()));
}

#[test]
fn the_printed_circuit_is_the_fitted_one_in_native_gates_between_coupled_qubits() {
    // Teleportation on a line of three that runs only rz, rx and cz: every printed gate is one of
    // those, each cz joins neighbours, and the corrections are printed with their conditions.
    let teleport = "qubit a, b, c\nbit m[2]\na.ry(0.7)\nb.h.cnot(c)\na.cnot(b).h\n\
                    a => m[0]; b => m[1]\nwhen m[1] { c.x }\nwhen m[0] { c.z }\n";
    let line = "qubit 0..3 {}\ngate rz, rx, cz {}\nlink 0, 1\nlink 1, 2\n";
    let mut fit = options(EngineChoice::Exact, &[]);
    fit.transpile = true;
    fit.circuit = true;
    let text = run(sources(teleport, Some(line)), &fit).unwrap();
    let count: usize = printed(&text, "circuit (")
        .split_whitespace()
        .next()
        .unwrap()
        .parse()
        .unwrap();
    let listed: Vec<&str> = text
        .lines()
        .skip_while(|l| !l.starts_with("circuit ("))
        .skip(1)
        .take_while(|l| !l.is_empty())
        .map(|l| l.split_once("  ").unwrap().1)
        .collect();
    assert_eq!(listed.len(), count);
    for entry in &listed {
        let gate = entry.rsplit(": ").next().unwrap();
        let name = gate.split(['(', ' ']).next().unwrap();
        assert!(
            ["rz", "rx", "cz", "measure", "sync", "wait", "idle"].contains(&name),
            "{entry}"
        );
        if name == "cz" {
            let on = gate.strip_prefix("cz ").unwrap();
            assert!(
                ["Q0, Q1", "Q1, Q0", "Q1, Q2", "Q2, Q1"].contains(&on),
                "{entry}"
            );
        }
    }
    assert!(
        listed.iter().any(|l| l.starts_with("when m[1] = 1: ")),
        "{listed:?}"
    );
    assert!(listed
        .iter()
        .any(|l| l.starts_with("measure ") && l.ends_with("=> m[0]")));
    // Without fitting, the program's own names.
    let mut plain = options(EngineChoice::Exact, &[]);
    plain.circuit = true;
    let text = run(sources(teleport, None), &plain).unwrap();
    assert!(text.contains("ry(0.7000) a"), "{text}");
}
