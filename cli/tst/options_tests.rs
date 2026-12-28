//! Tests for `options.rs`: the defaults, every option, and every mistake named.

use super::*;

fn args(words: &str) -> Vec<String> {
    words.split_whitespace().map(String::from).collect()
}

fn options(words: &str) -> Options {
    match parse_args(&args(words)) {
        Ok(Command::Run(options)) => options,
        other => panic!("expected a run, got {other:?}"),
    }
}

fn mistake(words: &str) -> String {
    parse_args(&args(words)).expect_err("expected an error")
}

#[test]
fn a_program_alone_runs_ideally_and_exactly_with_the_stated_defaults() {
    assert_eq!(
        options("bell.qsim"),
        Options {
            program: PathBuf::from("bell.qsim"),
            device: None,
            transpile: false,
            chip: None,
            circuit: false,
            engine: EngineChoice::Exact,
            shots: DEFAULT_SHOTS,
            seed: DEFAULT_SEED,
            expect: vec![],
            top: DEFAULT_TOP,
        }
    );
}

#[test]
fn every_option_is_read_in_any_order() {
    assert_eq!(
        options(
            "--engine trajectories --shots 4000 a.qsim --device chip.qdev --seed 7 \
             --expect Z(a) --expect X(a)*X(b) --top 3"
        ),
        Options {
            program: PathBuf::from("a.qsim"),
            device: Some(PathBuf::from("chip.qdev")),
            transpile: false,
            chip: None,
            circuit: false,
            engine: EngineChoice::Trajectories,
            shots: 4000,
            seed: 7,
            expect: vec!["Z(a)".to_string(), "X(a)*X(b)".to_string()],
            top: 3,
        }
    );
    assert_eq!(options("a.qsim --engine gpu").engine, EngineChoice::Gpu);
    assert!(options("a.qsim --device chip.qdev --transpile").transpile);
    // A chip to design: fitting is implied, and the circuit can be printed with it.
    let chip = options("a.qsim --chip heavy-hex --circuit");
    assert_eq!(chip.chip, Some(quantum_sim::chip::Shape::HeavyHex));
    assert!(chip.transpile && chip.circuit && chip.device.is_none());
    assert_eq!(parse_args(&args("--help")), Ok(Command::Help));
    assert_eq!(parse_args(&args("a.qsim -h")), Ok(Command::Help));
}

#[test]
fn each_mistake_on_the_command_line_says_what_is_wrong() {
    assert!(mistake("").contains("give a program file"));
    assert!(mistake("a.qsim --device").contains("`--device` needs a value"));
    assert!(mistake("a.qsim --engine quantum").contains("`quantum` is not an engine"));
    assert!(mistake("a.qsim --shots many").contains("takes a whole number, not `many`"));
    assert!(mistake("a.qsim --shots -5").contains("takes a whole number"));
    assert!(mistake("a.qsim --shots 0").contains("at least 1"));
    assert!(mistake("a.qsim --verbose").contains("`--verbose` is not an option"));
    assert!(mistake("a.qsim b.qsim").contains("`b.qsim` is a second program"));
    assert!(mistake("a.qsim --transpile").contains("give one with `--device`"));
    assert!(mistake("a.qsim --chip star").contains("`star` is not a chip shape"));
    assert!(mistake("a.qsim --chip").contains("`--chip` needs a value"));
    assert!(mistake("a.qsim --chip line --device c.qdev").contains("not both"));
}

#[test]
fn the_experiment_is_read_with_its_defaults_and_its_options() {
    let experiment = |words: &str| match parse_args(&args(words)) {
        Ok(Command::Experiment(options)) => options,
        other => panic!("expected an experiment, got {other:?}"),
    };
    assert_eq!(
        experiment("experiment ghz"),
        ExperimentOptions {
            sizes: EXPERIMENT_SIZES.to_vec(),
            shots: EXPERIMENT_SHOTS,
            seed: DEFAULT_SEED,
            engines: vec![
                EngineChoice::Exact,
                EngineChoice::Trajectories,
                EngineChoice::Gpu
            ],
        }
    );
    assert_eq!(
        experiment("experiment ghz --sizes 3,24,27 --shots 50 --seed 9 --engines gpu,exact"),
        ExperimentOptions {
            sizes: vec![3, 24, 27],
            shots: 50,
            seed: 9,
            engines: vec![EngineChoice::Gpu, EngineChoice::Exact],
        }
    );
    assert!(mistake("experiment").contains("name the experiment"));
    assert!(mistake("experiment bell").contains("`bell` is not an experiment"));
    assert!(mistake("experiment ghz --sizes 2,x").contains("takes a whole number, not `x`"));
    assert!(mistake("experiment ghz --engines cpu").contains("`cpu` is not an engine"));
    assert!(mistake("experiment ghz --device a.qdev").contains("not an option of the experiment"));
    assert!(mistake("experiment ghz --shots 0").contains("at least 1"));
}
