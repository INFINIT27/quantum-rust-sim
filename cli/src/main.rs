//! The `qsim` command: read the files named on the command line, run, print.
//!
//! Everything but reading the files and printing is in the library ([`quantum_run`]), where it is
//! tested without files or a terminal.

use std::fs;
use std::io::Write;
use std::process::ExitCode;

use quantum_run::{parse_args, run, run_ghz, Command, Sources, USAGE};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match go(&args) {
        Ok(text) => {
            print!("{text}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("qsim: {message}");
            ExitCode::FAILURE
        }
    }
}

/// Parse, read the files, run: what to print, or the error to print.
fn go(args: &[String]) -> Result<String, String> {
    let options = match parse_args(args)? {
        Command::Help => return Ok(USAGE.to_string()),
        Command::Run(options) => options,
        Command::Experiment(options) => {
            // Each line is printed as soon as it is ready: a large size takes minutes.
            run_ghz(&options, &mut |line| {
                print!("{line}");
                let _ = std::io::stdout().flush();
            })?;
            return Ok(String::new());
        }
    };
    let read = |path: &std::path::Path| {
        fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))
    };
    let program_name = options.program.display().to_string();
    let program = read(&options.program)?;
    let device = match &options.device {
        None => None,
        Some(path) => Some((path.display().to_string(), read(path)?)),
    };
    let sources = Sources {
        program_name: &program_name,
        program: &program,
        device: device
            .as_ref()
            .map(|(name, text)| (name.as_str(), text.as_str())),
    };
    run(sources, &options)
}
