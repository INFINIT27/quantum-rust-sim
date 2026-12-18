//! The library: gates written in the language itself, which a program takes with `use`.
//!
//! # Why a library
//!
//! Some gates are needed again and again: a Toffoli, the Fourier transform, adding a constant.
//! Without a library, every program that needs one carries its own copy, and a fix to one copy
//! leaves the others wrong. Here each is written once, derived in its comments, tested once, and
//! taken by any program that names it:
//!
//! ```text
//! use controlled.toffoli
//! use fourier.qft, fourier.iqft
//! ```
//!
//! # What a module is
//!
//! A module is a text of `gate` definitions, and of `use` lines taking gates from other modules,
//! nothing else. It is compiled into the binary (`include_str!`), so a program needs no files at
//! run time. The modules are in `library/`, one file each:
//!
//! - `controlled`: phases and flips controlled by two or three qubits (`ccphase`, `cccphase`,
//!   `toffoli`, `cswap`).
//! - `fourier`: the quantum Fourier transform and its inverse (`qft`, `iqft`), on a register of
//!   any size.
//! - `arithmetic`: writing a number into a register (`set`); adding one register to another
//!   and subtracting it, in phases (`add`, `sub`) or with carries (`ripple_add`, `ripple_sub`,
//!   built from `maj` and `uma`); comparing (`less`, `equal`, from the carry of an addition);
//!   multiplying (`mul`, shift-and-add) and dividing (`divide`, long division), in phases. Also
//!   adding a constant to a number held as phases, adding mod `N` and multiplying mod `N` (`phi_add`, `c_phi_add`, `cc_phi_add`, `cc_add_mod`,
//!   `c_mult_mod`), the arithmetic of Shor's algorithm.
//! - `logic`: classical logic made reversible, each gate keeping its inputs and flipping a target
//!   by the answer (`not`, `and`, `or`, `xor`, `nand`, `nor`, `xnor`, and `and_bits`, `or_bits`,
//!   `xor_bits` on registers).
//!
//! # How a gate is taken, and why only the gates named
//!
//! `use fourier.qft` makes `qft` callable by that name, and nothing else: a program can read off
//! its `use` lines which library gates it uses, and a name it defines for itself never collides
//! with a gate it did not ask for. A library gate may call others, its module's or another
//! module's: `c_mult_mod` calls `qft`, `cswap` and more. Those come with it, hidden. Each gate
//! carries its **scope**, the gates that were callable where it was defined, and its body is
//! written out with that scope (`compiler.rs`). So `c_mult_mod` finds `qft` even in a program
//! that does not import it, or that defines a `qft` of its own.
//!
//! A module is compiled by a compiler of its own, apart from the program, so the program cannot
//! change what a library gate means. Defining a gate with an imported gate's name, or importing
//! one name twice, is an error.

/// Every library module: its name, as written in `use`, and its text.
// ALGORITHM CONSTANT: the table of modules
pub const MODULES: [(&str, &str); 4] = [
    ("arithmetic", include_str!("library/arithmetic.qsim")),
    ("controlled", include_str!("library/controlled.qsim")),
    ("fourier", include_str!("library/fourier.qsim")),
    ("logic", include_str!("library/logic.qsim")),
];

/// The text of module `name`, or `None` if there is no such module.
pub fn source(name: &str) -> Option<&'static str> {
    MODULES
        .iter()
        .find(|(module, _)| *module == name)
        .map(|(_, text)| *text)
}

#[cfg(test)]
#[path = "../../tst/lang/library_tests.rs"]
mod tests;
