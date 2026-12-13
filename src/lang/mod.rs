//! The language: programs written as text, compiled into a [`Circuit`](crate::circuit::Circuit).
//!
//! # What a program looks like
//!
//! The syntax is **wire-centred**: each statement names a qubit, then what happens to it, joined
//! with dots, the way one follows a single wire across a circuit diagram. Teleportation:
//!
//! ```text
//! # teleport.qsim: send the state of `a` to `c`.
//! qubit a, b, c
//! bit m0, m1, out
//!
//! a.ry(2pi/3)            # the state to send
//! b.h.cnot(c)            # b and c share an entangled pair
//! a.cnot(b).h            # a and b in the Bell basis...
//! a => m0                # ...read out
//! b => m1
//! when m1 { c.x }        # corrections, on the bits just read
//! when m0 { c.z }
//! c.wait(200ns) => out
//! ```
//!
//! - `qubit` and `bit` declare names. `qubit q[5]` declares a register, `q[0]` to `q[4]`.
//! - `a.h` applies `H` to `a`. Calls chain: `b.h.cnot(c)` is `H` on `b`, then `CNOT` from `b` to
//!   `c`. A two-qubit gate's subject is its first qubit (the control, for `cnot`).
//! - `a => m0` measures `a` into `m0`, and may end a chain: `a.h => m0`.
//! - `when m { … }` runs the block only if `m` reads 1; `when !m { … }` only if it reads 0.
//!   Blocks nest, and a block may hold gates, measurements and resets.
//! - Numbers carry their unit: `200ns`, `1.5us` (or `µs`), `2ms`, `1s` for times; `90deg` or
//!   `pi/2` for angles, which are otherwise in radians. `2pi` is two times π.
//! - Arithmetic: `+ - * /`, and `^` for powers (`pi/2^k`), which binds tightest and joins from
//!   the right, so `2^3^2` is `2^9`. A power takes plain numbers only. `a % b` is the remainder
//!   of whole numbers, from 0 up to `b − 1`, so `-1 % 5` is 4, as in "mod 5". It binds like `*`
//!   and `/`: `(A * 2^k) % N`.
//! - `for i in 0..n { … }` repeats its body for `i` = 0, 1, …, n − 1 (the end is left out). `i` is
//!   a plain number, usable in indexes and arithmetic: `q[i + 1]`, `pi/2^i`. The bounds and every
//!   index must come to whole numbers. Loops nest and go anywhere a statement goes, except that
//!   declarations and gate definitions stay outside them.
//! - `gate name(a, w[], theta) { … }` defines a new gate, used like a built-in one:
//!   `x.name(r, pi/3)`. The first parameter is what it is called on. A parameter written `w[]`
//!   takes a whole register of any size, whose elements the body picks with `w[i]` and whose size
//!   is `len(w)`; any other parameter is a qubit or a number, depending on how the body uses it.
//!   A call on a register spreads over its elements, as `q.h` does, unless the first parameter is
//!   a register, which takes it whole: `c.inverse_qft`. The body holds gates (built-in, or custom
//!   ones defined above) and loops only, so a call can go inside `when`. Definitions go at the top
//!   level, before their first use. How a call is compiled, and why the body holds gates only, is
//!   in `compiler.rs`.
//!
//!   ```text
//!   gate toffoli(x, y, t) {   # flip t when x and y are both 1
//!     t.h
//!     y.controlled_phase(t, pi/2)
//!     x.cnot(y)
//!     y.controlled_phase(t, -pi/2)
//!     x.cnot(y)
//!     x.controlled_phase(t, pi/2)
//!     t.h
//!   }
//!   gate fan(c, t[]) {        # a CNOT from c to every qubit of t
//!     for i in 0..len(t) { c.cnot(t[i]) }
//!   }
//!   c[0].toffoli(w[0], w[1])
//!   a.fan(w)
//!   ```
//! - `use module.gate, module.gate` takes gates from the language's library ([`library`]):
//!   `use fourier.qft, controlled.toffoli`. Each gate taken is then called by its own name, like
//!   one defined in the program. Only the gates named come in. The gates they call come along
//!   hidden, so they work in any program and never collide with its names. `use` goes at the top
//!   level, before the gate's first call. The modules: `controlled` (`ccphase`, `cccphase`,
//!   `toffoli`, `cswap`), `fourier` (`qft`, `iqft`), and `arithmetic` (adding and multiplying
//!   mod `N`).
//! - A statement ends at the end of the line or at `;`. `#` starts a comment.
//! - Program files end in `.qsim`. (`.qs` would be shorter, but it belongs to Q#, Microsoft's
//!   quantum language, and editors with Q# support would read our files as Q#.)
//!
//! The operations: `idle`, `x`, `y`, `z`, `h`, `s`, `s_inverse`, `t`, `t_inverse`,
//! `phase(angle)`, `rx(angle)`, `ry(angle)`, `rz(angle)`, `rotation(x, y, z, angle)`,
//! `cnot(target)`, `cz(other)`, `swap(other)`, `controlled_phase(other, angle)`, `reset`,
//! `wait(time)`, `sync(other, …)`.
//!
//! # The grammar
//!
//! In the notation the parser's functions follow: `{ x }` is any number of `x`, `[ x ]` is an
//! optional `x`, `|` separates choices, and quoted text is written as is. `block` is
//! `"{" { statement | ";" | line-end } "}"`.
//!
//! ```text
//! program     = { statement | ";" | line-end }
//! statement   = declaration | use | when | gate | for | chain
//! declaration = ("qubit" | "bit") declared { "," declared }
//! use         = "use" name "." name { "," name "." name }
//! declared    = name [ "[" integer "]" ]
//! when        = "when" [ "!" ] reference block
//! gate        = "gate" name "(" param { "," param } ")" block
//! param       = name [ "[" "]" ]
//! for         = "for" name "in" sum ".." sum block
//! chain       = reference { "." call } [ "=>" reference ]
//! call        = name [ "(" [ sum { "," sum } ] ")" ]
//! reference   = name [ "[" sum "]" ]
//! sum         = product { ("+" | "-") product }
//! product     = unary { ("*" | "/" | "%") unary }
//! unary       = "-" unary | power
//! power       = atom [ "^" unary ]
//! atom        = number | "len" "(" reference ")" | reference | "(" sum ")"
//! ```
//!
//! A chain needs at least one call or a measurement, and a statement ends at a line end, a `;`, a
//! `}` or the end of the text.
//!
//! # Device files
//!
//! The hardware a program runs on is text too: a device file (`.qdev`) states each qubit's
//! `T1`, `T2` and readout errors, each gate's time and error, and the links between qubits, with
//! the same numbers, units and arithmetic as programs. [`read_device`] reads one into a
//! [`Device`](crate::noise::Device); the format is described in `device_file.rs`.
//!
//! # From text to circuit, in three steps
//!
//! 1. **Lexer** (`lexer.rs`): characters to tokens (names, numbers with units, symbols), each
//!    with its line and column.
//! 2. **Parser** (`parser.rs`): tokens to a syntax tree, one function per grammar rule.
//! 3. **Compiler** (`compiler.rs`): names to qubit and bit numbers, units checked, custom gates
//!    and loops written out, and each instruction added to a
//!    [`Circuit`](crate::circuit::Circuit), which checks it.
//!
//! Each step stops at the first error, as an [`Error::Program`] with the
//! line and column of the problem.
//!
//! # Example
//!
//! ```
//! use quantum_sim::{lang, Engine, Exact, Program};
//!
//! let compiled = lang::compile("qubit a, b\nbit m[2]\na.h.cnot(b)\na => m[0]; b => m[1]")?;
//! assert_eq!(compiled.qubit_names, ["a", "b"]);
//! let outcomes = Exact.outcomes(&Program::ideal(&compiled.circuit))?;
//! assert!((outcomes.probability(0b11) - 0.5).abs() < 1e-12);
//! # Ok::<(), quantum_sim::Error>(())
//! ```

pub mod compiler;
pub mod constants;
pub mod device_file;
pub mod lexer;
pub mod library;
pub mod parser;

pub use compiler::{compile_program, Compiled, GateCall};
pub use device_file::read_device;
pub use lexer::{tokenize, Span, Token, TokenKind};
pub use parser::{parse, Program as Syntax};

use crate::error::Error;

/// Compile program text into a circuit: [`tokenize`], [`parse`], then [`compile_program`]. See
/// the module documentation for the language.
pub fn compile(source: &str) -> Result<Compiled, Error> {
    compile_program(&parse(&tokenize(source)?)?)
}
