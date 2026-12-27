//! Tests for `lab.rs`: the report's rows, compiling as the text changes, and a run on its thread.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use super::*;

fn names(n: usize) -> Vec<String> {
    (0..n).map(|b| format!("m{b}")).collect()
}

/// Wait for the lab's run to finish, polling as the app does every frame.
fn finish(lab: &mut Lab) {
    let started = Instant::now();
    while lab.running() {
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "the run never finished"
        );
        lab.poll();
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn rows_write_the_first_declared_bit_first_and_keep_the_most_likely() {
    let outcomes = Outcomes {
        num_bits: 3,
        probabilities: BTreeMap::from([(0b001, 0.5), (0b110, 0.3), (0b100, 0.15), (0b111, 0.05)]),
        shots: None,
    };
    let (rows, hidden) = report(&outcomes, &names(3), 3);
    let bits: Vec<&str> = rows.iter().map(|r| r.bits.as_str()).collect();
    // The three most likely, in outcome order: 0b001 is "100", 0b100 is "001", 0b110 is "011".
    assert_eq!(bits, ["100", "001", "011"]);
    assert_eq!(hidden, 1);
    assert_eq!(rows[0].probability, 0.5);
    assert_eq!(rows[0].standard_error, 0.0);
}

#[test]
fn sampled_rows_carry_their_standard_error() {
    let outcomes = Outcomes {
        num_bits: 1,
        probabilities: BTreeMap::from([(0, 0.25), (1, 0.75)]),
        shots: Some(100),
    };
    let (rows, _) = report(&outcomes, &names(1), 16);
    assert!((rows[0].standard_error - (0.25f64 * 0.75 / 100.0).sqrt()).abs() < 1e-15);
}

#[test]
fn the_lab_compiles_as_the_text_changes_and_keeps_the_last_good_diagram() {
    let mut lab = Lab::new();
    assert_eq!(lab.source(), Example::ALL[0].source());
    assert!(lab.error().is_none() && lab.diagram().is_some());
    let good = lab.diagram().cloned();
    lab.set_source("qubit a\na.cx(a)".to_string());
    assert!(matches!(lab.error(), Some(Error::Program { line: 2, .. })));
    assert_eq!(lab.diagram().cloned(), good, "the last good diagram stays");
    assert!(!lab.can_run());
    lab.set_source("qubit a\nbit m\na.x => m".to_string());
    assert!(lab.error().is_none() && lab.can_run());
    assert_eq!(lab.diagram().unwrap().items.len(), 2);
}

#[test]
fn settings_are_kept_and_shots_stay_in_range() {
    let mut lab = Lab::new();
    lab.set_device(DevicePreset::Superconducting);
    lab.set_engine(EngineChoice::Trajectories);
    assert_eq!(lab.device(), DevicePreset::Superconducting);
    assert_eq!(lab.engine(), EngineChoice::Trajectories);
    lab.set_shots(0);
    assert_eq!(lab.shots(), 1);
    lab.set_shots(usize::MAX);
    assert_eq!(lab.shots(), MAX_SHOTS);
}

#[test]
fn a_run_on_its_thread_reports_the_outcomes() {
    let mut lab = Lab::new();
    lab.set_source("qubit a, b\nbit m[2]\na.h.cnot(b)\na => m[0]; b => m[1]".to_string());
    lab.run();
    assert!(lab.running() && !lab.can_run());
    finish(&mut lab);
    let report = lab.result().unwrap().as_ref().unwrap();
    let bits: Vec<&str> = report.rows.iter().map(|r| r.bits.as_str()).collect();
    assert_eq!(bits, ["00", "11"]);
    assert!(report
        .rows
        .iter()
        .all(|r| (r.probability - 0.5).abs() < 1e-12));
    assert_eq!(report.bit_names, ["m[0]", "m[1]"]);
}

#[test]
fn a_noisy_sampled_run_spreads_the_outcomes_and_reports_its_errors() {
    let compiled = quantum_sim::lang::compile(Example::Bell.source()).unwrap();
    let report = run_program(
        &compiled,
        DevicePreset::Superconducting,
        EngineChoice::Trajectories,
        4_000,
    )
    .unwrap();
    // Noise makes 01 and 10 occur; sampling gives each row a standard error.
    assert_eq!(report.rows.len(), 4);
    assert!(report.rows.iter().all(|r| r.standard_error > 0.0));
    assert!(report.summary.contains("on the device"));
}

#[test]
fn the_gpu_engine_without_a_gpu_says_so() {
    let compiled = quantum_sim::lang::compile(Example::Bell.source()).unwrap();
    let refused = run_program(&compiled, DevicePreset::Ideal, EngineChoice::Gpu, 10);
    assert!(refused.unwrap_err().contains("no GPU"));
}

#[test]
#[ignore = "needs a GPU: cargo test -p quantum-lab -- --ignored"]
fn the_gpu_engine_makes_the_trajectory_engines_draws() {
    // The same seed gives the same draws on the CPU and on the GPU, so teleportation on the noisy
    // chip gives the same counts, row for row, from either engine.
    let compiled = quantum_sim::lang::compile(Example::Teleport.source()).unwrap();
    let device = DevicePreset::Superconducting;
    let mut gpu = quantum_gpu::GpuTrajectories::new(1, 0).expect("this test needs a GPU");
    let on_gpu = run_program_on(&compiled, device, EngineChoice::Gpu, 500, Some(&mut gpu));
    let on_cpu = run_program(&compiled, device, EngineChoice::Trajectories, 500);
    let (on_gpu, on_cpu) = (on_gpu.unwrap(), on_cpu.unwrap());
    assert_eq!(on_gpu.outcomes, on_cpu.outcomes);
    assert!(on_gpu.title.contains("GPU") && on_gpu.title.contains("500 shots"));
}

#[test]
#[ignore = "needs a GPU: cargo test -p quantum-lab -- --ignored"]
fn the_lab_finds_the_gpu_and_runs_on_it() {
    // Until the GPU is found, the lab does not name it; once found, a run on it reports.
    let mut lab = Lab::new();
    assert_eq!(lab.gpu_name(), None);
    lab.find_gpu();
    let started = Instant::now();
    while lab.gpu_name().is_none() {
        assert!(started.elapsed() < Duration::from_secs(60), "no GPU found");
        lab.poll();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(!lab.busy());
    lab.set_source(Example::Bell.source().to_string());
    lab.set_engine(EngineChoice::Gpu);
    lab.set_shots(200);
    lab.run();
    finish(&mut lab);
    let report = lab.result().unwrap().as_ref().unwrap();
    // The ideal Bell pair reads only 00 and 11.
    assert_eq!(report.rows.len(), 2);
    assert_eq!(
        report.outcomes.probability(0b01) + report.outcomes.probability(0b10),
        0.0
    );
}

#[test]
fn what_the_engine_refuses_comes_back_as_a_message() {
    // Eleven qubits, all measured: more measurement histories than the exact engine allows.
    let source = "qubit q[11]\nbit m[11]\nq.h\nq => m";
    let compiled = quantum_sim::lang::compile(source).unwrap();
    let refused = run_program(&compiled, DevicePreset::Ideal, EngineChoice::Exact, 1);
    assert!(refused.unwrap_err().contains("histories"));
}

/// Wait for the snapshots to be worked out, polling as the app does every frame.
fn finish_steps(lab: &mut Lab) {
    let started = Instant::now();
    while lab.working_out_steps() {
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "the steps never finished"
        );
        lab.poll();
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn the_snapshots_follow_the_program_and_the_selection_stays_on_the_diagram() {
    let mut lab = Lab::new();
    lab.set_source("qubit a, b\na.h\na.cnot(b)\nb.x".to_string());
    finish_steps(&mut lab);
    let columns = lab.diagram().unwrap().columns;
    assert_eq!(lab.steps().unwrap().as_ref().unwrap().len(), columns + 1);
    lab.select_step(Some(10));
    assert_eq!(
        lab.selected_step(),
        Some(columns - 1),
        "clamped to the last column"
    );
    lab.set_source("qubit a\na.h".to_string());
    assert_eq!(lab.selected_step(), Some(0), "still on the shorter diagram");
    finish_steps(&mut lab);
    assert_eq!(lab.steps().unwrap().as_ref().unwrap().len(), 2);
    lab.select_step(None);
    assert_eq!(lab.selected_step(), None);
}

#[test]
fn the_step_view_says_when_a_program_is_too_large_to_follow() {
    let mut lab = Lab::new();
    lab.set_source(format!("qubit q[{}]\nq.h", STEP_VIEW_MAX_QUBITS + 1));
    let message = lab.steps().unwrap().as_ref().unwrap_err();
    assert!(message.contains("qubits"), "{message}");
    assert!(!lab.working_out_steps());
}

#[test]
fn each_register_is_read_as_a_whole_number_with_bit_k_worth_2_to_the_k() {
    // Bits declared as `bit sum[3], seen[3], helper`: the record's first three bits are sum[0],
    // sum[1], sum[2] (worth 1, 2, 4), the next three seen's, and helper on its own.
    let bit_names: Vec<String> = [
        "sum[0]", "sum[1]", "sum[2]", "seen[0]", "seen[1]", "seen[2]",
    ]
    .iter()
    .map(|s| s.to_string())
    .chain(std::iter::once("helper".to_string()))
    .collect();
    let groups = registers(&bit_names);
    assert_eq!(
        groups,
        [
            ("sum".to_string(), vec![(0, 0), (1, 1), (2, 2)]),
            ("seen".to_string(), vec![(3, 0), (4, 1), (5, 2)]),
            ("helper".to_string(), vec![(6, 0)]),
        ]
    );
    // The two outcomes of the adder examples, printed "1110010" and "0001010": 7 with 4, 0 with 5.
    assert_eq!(
        numbers(0b0_100_111, &groups),
        "sum = 7, seen = 4, helper = 0"
    );
    assert_eq!(
        numbers(0b0_101_000, &groups),
        "sum = 0, seen = 5, helper = 0"
    );
    // Every value of a 3-bit register, and the helper alone.
    for value in 0..8u64 {
        let text = numbers(value << 3 | 1 << 6, &groups);
        assert_eq!(text, format!("sum = 0, seen = {value}, helper = 1"));
    }
}

#[test]
fn a_register_s_bits_count_by_their_index_wherever_they_sit_in_the_record() {
    // Registers declared apart (`bit a[2], b, a2[2]`) keep their own names, and the weight comes
    // from the index in the name, not from the place in the record.
    let bit_names: Vec<String> = ["a[0]", "a[1]", "b", "a2[0]", "a2[1]"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let groups = registers(&bit_names);
    assert_eq!(
        numbers(0b10 << 3 | 1 << 2 | 0b10, &groups),
        "a = 2, b = 1, a2 = 2"
    );
    // A report's rows carry the same text.
    let outcomes = Outcomes {
        num_bits: 5,
        probabilities: BTreeMap::from([(0b10 << 3 | 1 << 2 | 0b10, 1.0)]),
        shots: None,
    };
    let (rows, _) = report(&outcomes, &bit_names, 16);
    assert_eq!(rows[0].bits, "01101");
    assert_eq!(rows[0].numbers, "a = 2, b = 1, a2 = 2");
}

#[test]
fn every_bit_of_a_register_shares_its_colour_and_registers_take_them_in_declared_order() {
    // `bit diff[3], seen[3], helper` gives 0, 0, 0, 1, 1, 1, 2: the index of each bit's register,
    // which picks its colour. A register declared in pieces still has one index.
    let names = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let subtract = names(&[
        "diff[0]", "diff[1]", "diff[2]", "seen[0]", "seen[1]", "seen[2]", "helper",
    ]);
    assert_eq!(register_of_each_bit(&subtract), [0, 0, 0, 1, 1, 1, 2]);
    assert_eq!(register_of_each_bit(&names(&["m0", "m1"])), [0, 1]);
    assert_eq!(
        register_of_each_bit(&names(&["a[0]", "b", "a[1]"])),
        [0, 1, 0]
    );
    assert!(register_of_each_bit(&[]).is_empty());
}
