//! The compiler: from the syntax tree to a checked [`Circuit`].
//!
//! The parser has said what was written. The compiler says what it means:
//!
//! - **Names.** Each `qubit` and `bit` declaration gives its names the next free numbers, in the
//!   order declared: `qubit a, b` makes `a` qubit 0 and `b` qubit 1, matching the circuit's
//!   numbering (qubit 0 is the least significant bit of an outcome). A register `q[3]` takes three
//!   numbers in a row, `q[0]` first. A name is usable from the line after its declaration on,
//!   and naming something twice is an error.
//! - **Registers spread.** A call on a whole register acts on each element in turn: `q.h` is
//!   `q[0].h`, `q[1].h`, …, and `q => m` measures `q[i]` into `m[i]` (the two must be the same
//!   size). `sync` is the exception: `q.sync(r)` is one sync of every qubit in `q` and `r`. So is
//!   a custom gate whose first parameter is a register: it takes the whole register at once.
//! - **Indexes are expressions.** `q[i + 1]` is worked out when it is compiled, and must come to
//!   a whole number inside the register.
//! - **Quantities have a kind.** A number is either plain (an angle in radians, an axis
//!   component, a count) or a time (it has a time unit). `wait` needs a time and a rotation needs
//!   a plain number, so `a.rx(200ns)` is an error instead of a rotation by 2·10⁻⁷ radians.
//!   Arithmetic keeps track: a time plus a plain number is an error, a time times a plain number
//!   is a time, and a time over a time is plain. A power takes plain numbers only, since a second
//!   squared is neither an angle nor a time. That is dimensional analysis, the check a physicist
//!   does by hand, done by the compiler.
//! - **Conditions.** Statements inside `when m { … }` become [`Instruction::When`]s on
//!   [`Condition::is_one`] of `m` (`when !m` on [`Condition::is_zero`]). A block inside a block
//!   requires both conditions ([`Condition::and`]).
//! - **Custom gates and loops.** `gate toffoli(x, y, t) { … }` defines a gate, and
//!   `for i in 0..4 { … }` repeats statements. Both are written out in full; see below.
//!
//! Every instruction is then added to the [`Circuit`], which checks it as always (distinct
//! qubits, finite angles, what may be conditioned), and any error is reported at the place in the
//! text the instruction came from.
//!
//! # Custom gates
//!
//! A definition gives a name to a sequence of gates with blanks in it, its **parameters**. A call
//! fills the blanks: in `a.toffoli(b, c)`, `x` is `a` (the subject is always the first
//! parameter, as for `cnot`), `y` is `b` and `t` is `c`. The compiler then writes out the body
//! with those qubits in place, as if it had been typed there. That is **expansion**: the circuit
//! has no notion of a custom gate, only of the gates it is made of, so the engines and the noise
//! model need nothing new. [`Compiled::gate_calls`] keeps a record of which instructions came
//! from which call, so a viewer can draw them as one box.
//!
//! **Why only gates in the body.** Each gate is a unitary matrix `Uₖ`, and a product of unitaries
//! is unitary: `(U₂U₁)†(U₂U₁) = U₁†U₂†U₂U₁ = U₁†U₁ = I`. So a call is a gate in the full sense,
//! one unitary `U = Uₙ⋯U₁`, and can go wherever a gate can, inside `when` included. There a call
//! becomes its gates, each under the same condition. That is the same as conditioning `U` itself,
//! because nothing in the body measures: the condition's bits cannot change during the call, so
//! either every gate runs (giving `U`) or none does (giving `I`). A body that measured or reset
//! would not be a unitary, and conditioning its pieces one by one could split it halfway, so
//! measurements, resets, waits, syncs and `when` stay outside gates. Loops are allowed: a loop
//! only writes out more gates.
//!
//! **What kind each parameter is.** A parameter written `q[]` is a **register** of any size: the
//! body picks its elements (`q[i]`), passes it whole to another gate, spreads a call over it
//! (`q.h`), or asks its size, `len(q)`. Any other parameter is a qubit or a **number** (an angle,
//! or a count for a loop), read from how the body uses it: as a subject or a qubit argument it is
//! a qubit, inside arithmetic it is a number. A parameter used both ways, or never used, is an
//! error at the definition. A call then checks each argument against its parameter's kind, with
//! the units as usual, and that the qubits it is given are all different, which every gate needs.
//! A register parameter accepts a whole register, or one qubit as a register of one.
//!
//! **What a body can see:** its parameters, its own loop variables and `pi`, nothing of the
//! program around it. So a gate means the same wherever it is called.
//!
//! **What a body can call: its scope.** The built-in gates, and the custom gates that could be
//! called where the gate was defined: those defined above it, and those imported above it. A
//! definition keeps that table, its **scope**, and its body is always written out with it,
//! never with the table of the place it is called from. That is the rule many languages call
//! lexical scope, and it is what makes the library work (`library.rs`). `c_mult_mod` calls
//! `qft`. A program that imports only `c_mult_mod` cannot call `qft` itself, yet `c_mult_mod`
//! still finds it, because `qft` is in `c_mult_mod`'s scope. A program that defines a `qft` of
//! its own, doing something else, does not change `c_mult_mod` either. Without scopes, every
//! helper of an imported gate would have to be importable and visible, and a program could break
//! a library gate by reusing one of its helpers' names.
//!
//! **Imports.** `use module.gate` compiles the library module by a compiler of its own (a module
//! holds only `gate` and `use` statements), then puts the named gate, with its scope, into the
//! program's table under its name. A module exports the gates it defines, not those it imports.
//! A name already defined or imported cannot be imported again, and an imported name cannot be
//! defined. Each module is compiled once per program, however often it is named.
//!
//! **Where errors point.** The body is checked when it is defined. A problem that depends on the
//! values a call gives (`a.g(1/0)`, an index past the end of the register given) is found at
//! that call and reported there, with the line in the body where it arose. The instructions of a
//! call carry the call's line, so a viewer's line numbers and the circuit's own errors point at
//! the call.
//!
//! **Why expansion always ends.** A gate can use only gates defined above it, and not itself. A
//! call therefore expands into gates defined strictly earlier, which expand into earlier ones
//! still, and the first gate defined uses built-in gates only. Loops end because their bounds are
//! fixed numbers worked out before the first turn.
//!
//! # Loops
//!
//! `for i in a..b { … }` writes its body out once for each whole number `i` from `a` up to `b − 1`:
//! expansion again, so the circuit has no loops either. The range is **half-open** (it includes
//! `a`, excludes `b`) because then `0..n` runs exactly `n` times, `a..a` runs none, and `0..k`
//! followed by `k..n` covers `0..n` once each, so splitting a loop never shifts a bound by one. A
//! range whose end is at or below its start runs no times.
//!
//! The loop variable is a plain number, usable in indexes (`q[i + 1]`) and in arithmetic
//! (`pi/2^i`). The bounds must be whole numbers. Declarations and gate definitions stay outside
//! loops, since a loop would declare the same name once per turn. Loops nest, and go inside
//! `when` blocks and gate bodies, and the other way round.
//!
//! A short text can stand for an enormous circuit this way, so the compiler counts what it writes
//! out and stops at [`MAX_EXPANSION_STEPS`].

use std::collections::HashMap;
use std::f64::consts::PI;
use std::ops::Range;
use std::rc::Rc;

use crate::circuit::{Circuit, Condition, Gate, Instruction};
use crate::error::Error;
use crate::lang::constants::MAX_EXPANSION_STEPS;
use crate::lang::lexer::{tokenize, Span};
use crate::lang::library;
use crate::lang::parser::{
    parse, Call, Declared, Expr, Imported, Kind, Param, Program, Reference, Statement,
};

/// How many of each time unit make one second. Not tunable: these are the SI prefixes (BIPM SI
/// Brochure, 9th edition, 2019, table 7). A value is divided by its count, not multiplied by a
/// fraction such as `1e-9`, because `1e9` is exact in floating point and `1e-9` is not:
/// `200 / 1e9` rounds once, to the double nearest `2e-7`. Both spellings of micro are accepted,
/// the micro sign `µ` (U+00B5) and the Greek letter `μ` (U+03BC), since keyboards produce either.
pub(crate) const TIME_UNITS: [(&str, f64); 6] = [
    // ALGORITHM CONSTANT: SI prefixes
    ("s", 1.0),
    ("ms", 1e3),
    ("us", 1e6),
    ("µs", 1e6),
    ("μs", 1e6),
    ("ns", 1e9),
];

/// Names a program may not declare: the keywords, `len`, and the constant `pi`.
// ALGORITHM CONSTANT: the keywords
const RESERVED: [&str; 9] = [
    "qubit", "bit", "when", "gate", "for", "in", "len", "pi", "use",
];

/// The operations a chain may call, for the message when a name is not one of them.
const OPERATIONS: &str = "idle, x, y, z, h, s, s_inverse, t, t_inverse, phase(angle), \
     rx(angle), ry(angle), rz(angle), rotation(x, y, z, angle), cnot(target), cz(other), \
     swap(other), controlled_phase(other, angle), reset, wait(time), sync(qubits…)";

/// The operations that are not gates, so a custom gate's body may not use them.
// ALGORITHM CONSTANT: the language's operations
const NOT_GATES: [&str; 3] = ["reset", "wait", "sync"];

/// The largest whole number a bound or index may be: `2⁵³`, below which every whole number is
/// exact in `f64`. Not tunable: it is a property of the `f64` type.
// ALGORITHM CONSTANT: 2^53, exact integers in f64
const LARGEST_WHOLE: f64 = 9_007_199_254_740_992.0;

/// A compiled program: the circuit, and the names its qubits and bits were given.
#[derive(Clone, Debug, PartialEq)]
pub struct Compiled {
    /// The checked circuit.
    pub circuit: Circuit,
    /// Qubit `q`'s name at index `q`: `a`, or `q[2]` for a register element.
    pub qubit_names: Vec<String>,
    /// Classical bit `b`'s name at index `b`.
    pub bit_names: Vec<String>,
    /// The source line each instruction of the circuit came from, at the instruction's index.
    pub lines: Vec<usize>,
    /// Each call of a custom gate in the program's own statements, in circuit order. A call made
    /// inside another custom gate's body is part of that gate's call and has no entry of its own.
    pub gate_calls: Vec<GateCall>,
}

/// One call of a custom gate, and what it expanded into.
#[derive(Clone, Debug, PartialEq)]
pub struct GateCall {
    /// The gate's name.
    pub name: String,
    /// The instructions it became: a run of consecutive indices into the circuit's
    /// instructions.
    pub instructions: Range<usize>,
    /// The qubits it was given, in the order of the gate's parameters, each with its
    /// parameter's name: `x`, or `w[2]` for an element of a register parameter `w[]`.
    pub qubits: Vec<(usize, String)>,
}

/// What a custom gate's parameter stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ParamKind {
    Qubit,
    Register,
    Number,
}

impl ParamKind {
    fn name(self) -> &'static str {
        match self {
            ParamKind::Qubit => "qubit",
            ParamKind::Register => "register",
            ParamKind::Number => "number",
        }
    }
}

/// What each argument of a built-in gate is, after the subject; `None` if `name` is not a
/// built-in gate.
fn builtin(name: &str) -> Option<&'static [ParamKind]> {
    use ParamKind::{Number, Qubit};
    match name {
        "idle" | "x" | "y" | "z" | "h" | "s" | "s_inverse" | "t" | "t_inverse" => Some(&[]),
        "phase" | "rx" | "ry" | "rz" => Some(&[Number]),
        "rotation" => Some(&[Number, Number, Number, Number]),
        "cnot" | "cz" | "swap" => Some(&[Qubit]),
        "controlled_phase" => Some(&[Qubit, Number]),
        _ => None,
    }
}

/// The custom gates a name can be called by, at some place in a program or a library module.
type Gates = Rc<HashMap<String, Rc<Definition>>>;

/// A custom gate: its parameters with their kinds, the first a qubit or a register, its body, and
/// its scope: the gates that could be called where it was defined. The body is written out with
/// that scope, so a call in it means what it meant at the definition, whatever is defined or
/// imported later, and a library gate finds its module's gates without the program seeing them.
#[derive(Debug)]
struct Definition {
    params: Vec<(String, ParamKind)>,
    body: Vec<Statement>,
    line: usize,
    scope: Gates,
}

/// What a local name stands for: a loop variable, or a custom gate's parameter during a call.
#[derive(Clone, Debug)]
enum Local {
    /// Qubits: one, or a register's elements in order.
    Qubits { numbers: Vec<usize>, register: bool },
    /// A plain number.
    Number(f64),
}

/// An error unless `call` has `expected` arguments.
fn arity(call: &Call, expected: usize) -> Result<(), Error> {
    if call.args.len() == expected {
        return Ok(());
    }
    let wanted = match expected {
        0 => "no arguments".to_string(),
        1 => "one argument".to_string(),
        n => format!("{n} arguments"),
    };
    Err(call.span.error(format!(
        "`{}` takes {wanted}, not {}",
        call.name,
        call.args.len()
    )))
}

/// Compile a parsed [`Program`]. See the module documentation.
pub fn compile_program(program: &Program) -> Result<Compiled, Error> {
    let mut compiler = Compiler::default();
    compiler.statements(&program.statements, None)?;
    let mut circuit = Circuit::new(compiler.qubit_names.len(), compiler.bit_names.len());
    let mut lines = Vec::with_capacity(compiler.pending.len());
    for (instruction, span) in compiler.pending {
        circuit
            .add(instruction)
            .map_err(|error| span.error(error.to_string()))?;
        lines.push(span.line);
    }
    Ok(Compiled {
        circuit,
        qubit_names: compiler.qubit_names,
        bit_names: compiler.bit_names,
        lines,
        gate_calls: compiler.gate_calls,
    })
}

/// What a declared name stands for: `count` qubits or bits from number `first`, a register if
/// `register`.
#[derive(Clone, Copy, Debug)]
struct Symbol {
    kind: Kind,
    first: usize,
    count: usize,
    register: bool,
    line: usize,
}

/// A value and whether it is a time (in seconds) or a plain number.
#[derive(Clone, Copy, Debug)]
struct Quantity {
    value: f64,
    time: bool,
}

#[derive(Default)]
struct Compiler {
    symbols: HashMap<String, Symbol>,
    qubit_names: Vec<String>,
    bit_names: Vec<String>,
    pending: Vec<(Instruction, Span)>,
    /// The custom gates that can be called here: defined so far, or imported. While a gate's body
    /// is written out, that gate's scope instead.
    gates: Gates,
    /// The gates the program imported, each with the line of its `use`.
    imported: HashMap<String, usize>,
    /// Library modules loaded so far, each with the gates it defines.
    modules: HashMap<String, Gates>,
    /// The modules being loaded, outermost first, to stop a module that uses itself.
    loading: Vec<String>,
    /// The names local to where the compiler is, innermost last: loop variables, and while a
    /// custom gate's body is written out, its parameters.
    locals: Vec<(String, Local)>,
    /// True while a custom gate's body is written out: the program's own names are hidden.
    in_gate: bool,
    /// How many loops enclose the statement being compiled.
    loop_depth: usize,
    /// While a custom gate's body is written out: where the outermost call is, which every
    /// instruction of the call is reported at.
    site: Option<Span>,
    gate_calls: Vec<GateCall>,
    /// Instructions written and loop turns taken, against [`MAX_EXPANSION_STEPS`].
    steps: usize,
}

impl Compiler {
    fn statements(
        &mut self,
        statements: &[Statement],
        condition: Option<&Condition>,
    ) -> Result<(), Error> {
        for statement in statements {
            match statement {
                Statement::Declare { kind, names, span } => {
                    if let Some(place) = self.nested(condition) {
                        return Err(span.error(format!("declarations go {place}")));
                    }
                    for declared in names {
                        self.declare(*kind, declared)?;
                    }
                }
                Statement::When {
                    negated, bit, body, ..
                } => {
                    let b = self.single(bit, Kind::Bit)?;
                    let here = if *negated {
                        Condition::is_zero(b)
                    } else {
                        Condition::is_one(b)
                    };
                    let both = match condition {
                        Some(outer) => outer.and(&here),
                        None => here,
                    };
                    self.statements(body, Some(&both))?;
                }
                Statement::Gate {
                    name,
                    params,
                    body,
                    span,
                } => {
                    if let Some(place) = self.nested(condition) {
                        return Err(span.error(format!("gates are defined {place}")));
                    }
                    self.define(name, params, body, *span)?;
                }
                Statement::Use { items, span } => {
                    if let Some(place) = self.nested(condition) {
                        return Err(span.error(format!("`use` goes {place}")));
                    }
                    for item in items {
                        self.import(item)?;
                    }
                }
                Statement::For {
                    var,
                    var_span,
                    start,
                    end,
                    body,
                    ..
                } => self.for_loop(var, *var_span, start, end, body, condition)?,
                Statement::Chain {
                    subject,
                    calls,
                    measure,
                } => self.chain(subject, calls, measure.as_ref(), condition)?,
            }
        }
        Ok(())
    }

    /// Where a declaration or definition must go instead, if the compiler is inside a `when`
    /// block or a loop.
    fn nested(&self, condition: Option<&Condition>) -> Option<&'static str> {
        if condition.is_some() {
            Some("outside `when` blocks")
        } else if self.loop_depth > 0 {
            Some("outside `for` loops")
        } else {
            None
        }
    }

    /// Count one instruction or loop turn, and stop past [`MAX_EXPANSION_STEPS`].
    fn step(&mut self, span: Span) -> Result<(), Error> {
        self.steps += 1;
        if self.steps > MAX_EXPANSION_STEPS {
            return Err(self.site.unwrap_or(span).error(format!(
                "the program writes out more than {MAX_EXPANSION_STEPS} instructions and loop \
                 turns; is a loop's end too large?"
            )));
        }
        Ok(())
    }

    /// The innermost local called `name`.
    fn local(&self, name: &str) -> Option<&Local> {
        self.locals
            .iter()
            .rev()
            .find(|(local, _)| local == name)
            .map(|(_, local)| local)
    }

    /// An error if `name` cannot be given to something new here: a reserved word, a name in
    /// use.
    fn check_new_name(&self, name: &str, span: Span) -> Result<(), Error> {
        if RESERVED.contains(&name) {
            return Err(span.error(format!("`{name}` is a reserved word")));
        }
        if self.local(name).is_some() {
            return Err(span.error(format!("`{name}` is already used here")));
        }
        if let Some(symbol) = self.symbols.get(name).filter(|_| !self.in_gate) {
            return Err(span.error(format!(
                "`{name}` is already declared, on line {}",
                symbol.line
            )));
        }
        Ok(())
    }

    fn declare(&mut self, kind: Kind, declared: &Declared) -> Result<(), Error> {
        let name = &declared.name;
        if RESERVED.contains(&name.as_str()) {
            return Err(declared.span.error(format!(
                "`{name}` is a reserved word and cannot be declared"
            )));
        }
        if let Some(earlier) = self.symbols.get(name) {
            return Err(declared.span.error(format!(
                "`{name}` is already declared, on line {}",
                earlier.line
            )));
        }
        let names = match kind {
            Kind::Qubit => &mut self.qubit_names,
            Kind::Bit => &mut self.bit_names,
        };
        let first = names.len();
        let count = match declared.size {
            Some(0) => {
                return Err(declared
                    .span
                    .error(format!("`{name}[0]` would have no elements")))
            }
            Some(size) => {
                names.extend((0..size).map(|i| format!("{name}[{i}]")));
                size
            }
            None => {
                names.push(name.clone());
                1
            }
        };
        self.symbols.insert(
            name.clone(),
            Symbol {
                kind,
                first,
                count,
                register: declared.size.is_some(),
                line: declared.span.line,
            },
        );
        Ok(())
    }

    /// `for var in start..end { body }`. See "Loops" in the module documentation.
    fn for_loop(
        &mut self,
        var: &str,
        var_span: Span,
        start: &Expr,
        end: &Expr,
        body: &[Statement],
        condition: Option<&Condition>,
    ) -> Result<(), Error> {
        self.check_new_name(var, var_span)?;
        let first = self.whole(start, "a loop's first value")?;
        let last = self.whole(end, "a loop's end")?;
        for i in first..last {
            self.step(var_span)?;
            self.locals.push((var.to_string(), Local::Number(i as f64)));
            self.loop_depth += 1;
            let result = self.statements(body, condition);
            self.loop_depth -= 1;
            self.locals.pop();
            result?;
        }
        Ok(())
    }

    /// The value of `expr`, which must be a plain whole number; `what` names it in errors.
    fn whole(&self, expr: &Expr, what: &str) -> Result<i64, Error> {
        let q = self.evaluate(expr)?;
        if q.time {
            return Err(expr
                .span()
                .error(format!("{what} must be a plain whole number, not a time")));
        }
        if q.value.fract() != 0.0 || q.value.abs() > LARGEST_WHOLE {
            return Err(expr.span().error(format!(
                "{what} must be a whole number, but this comes to {}",
                q.value
            )));
        }
        Ok(q.value as i64)
    }

    /// The value of an index expression: a whole number, not negative.
    fn index(&self, expr: &Expr) -> Result<usize, Error> {
        let i = self.whole(expr, "an index")?;
        usize::try_from(i).map_err(|_| {
            expr.span().error(format!(
                "an index cannot be negative, but this comes to {i}"
            ))
        })
    }

    /// The numbers a reference stands for: one, or every element of a register used whole.
    fn resolve(&self, reference: &Reference, kind: Kind) -> Result<Vec<usize>, Error> {
        let name = &reference.name;
        let what = |k: Kind| match k {
            Kind::Qubit => "qubit",
            Kind::Bit => "bit",
        };
        let (numbers, register) = match self.local(name) {
            Some(Local::Qubits { numbers, register }) if kind == Kind::Qubit => {
                (numbers.clone(), *register)
            }
            Some(Local::Qubits { .. }) => {
                return Err(reference
                    .span
                    .error(format!("`{name}` is a qubit, not a {}", what(kind))))
            }
            Some(Local::Number(_)) => {
                return Err(reference
                    .span
                    .error(format!("`{name}` is a number, not a {}", what(kind))))
            }
            // The definition checked every name in a gate's body, so this is for safety only.
            None if self.in_gate => {
                return Err(reference
                    .span
                    .error(format!("`{name}` is not a parameter of this gate")))
            }
            None => {
                let symbol = match self.symbols.get(name) {
                    Some(symbol) => symbol,
                    None if name == "pi" => {
                        return Err(reference
                            .span
                            .error(format!("expected a {}, found the number `pi`", what(kind))))
                    }
                    None => {
                        return Err(reference.span.error(format!(
                            "`{name}` is not declared; declare it with `{} {name}` first",
                            what(kind)
                        )))
                    }
                };
                if symbol.kind != kind {
                    return Err(reference.span.error(format!(
                        "`{name}` is a {}, not a {}",
                        what(symbol.kind),
                        what(kind)
                    )));
                }
                (
                    (symbol.first..symbol.first + symbol.count).collect(),
                    symbol.register,
                )
            }
        };
        match (&reference.index, register) {
            (None, _) => Ok(numbers),
            (Some(index), true) => {
                let i = self.index(index)?;
                match numbers.get(i) {
                    Some(&n) => Ok(vec![n]),
                    None => Err(reference.span.error(format!(
                        "`{name}` has {} elements, so `{name}[{i}]` does not exist",
                        numbers.len()
                    ))),
                }
            }
            (Some(_), false) => Err(reference
                .span
                .error(format!("`{name}` is not a register and has no `[ ]`"))),
        }
    }

    /// The one number a reference stands for; a whole register is an error.
    fn single(&self, reference: &Reference, kind: Kind) -> Result<usize, Error> {
        let numbers = self.resolve(reference, kind)?;
        if numbers.len() == 1 && (reference.index.is_some() || !self.is_register(reference)) {
            return Ok(numbers[0]);
        }
        Err(reference.span.error(format!(
            "`{}` is a register; pick one element, such as `{}[0]`",
            reference.name, reference.name
        )))
    }

    fn is_register(&self, reference: &Reference) -> bool {
        match self.local(&reference.name) {
            Some(Local::Qubits { register, .. }) => *register,
            Some(Local::Number(_)) => false,
            None => {
                !self.in_gate
                    && self
                        .symbols
                        .get(&reference.name)
                        .is_some_and(|s| s.register)
            }
        }
    }

    /// `len(reference)`: how many elements the register has (1 for a single qubit or bit).
    fn length(&self, reference: &Reference) -> Result<usize, Error> {
        let name = &reference.name;
        if reference.index.is_some() {
            return Err(reference
                .span
                .error("`len` takes a whole register, without `[ ]`"));
        }
        match self.local(name) {
            Some(Local::Qubits { numbers, .. }) => Ok(numbers.len()),
            Some(Local::Number(_)) => Err(reference
                .span
                .error(format!("`{name}` is a number, not a register"))),
            None if self.in_gate => Err(reference
                .span
                .error(format!("`{name}` is not a parameter of this gate"))),
            None => match self.symbols.get(name) {
                Some(symbol) => Ok(symbol.count),
                None => Err(reference.span.error(format!("`{name}` is not declared"))),
            },
        }
    }

    /// Add an instruction from the text at `span`, or, inside a custom gate, from its call.
    fn push(
        &mut self,
        instruction: Instruction,
        span: Span,
        condition: Option<&Condition>,
    ) -> Result<(), Error> {
        self.step(span)?;
        let span = self.site.unwrap_or(span);
        let instruction = match condition {
            Some(condition) => Instruction::When {
                condition: condition.clone(),
                instruction: Box::new(instruction),
            },
            None => instruction,
        };
        self.pending.push((instruction, span));
        Ok(())
    }

    fn chain(
        &mut self,
        subject: &Reference,
        calls: &[Call],
        measure: Option<&Reference>,
        condition: Option<&Condition>,
    ) -> Result<(), Error> {
        let qubits = self.resolve(subject, Kind::Qubit)?;
        for call in calls {
            if call.name == "sync" {
                let mut all = qubits.clone();
                for arg in &call.args {
                    all.extend(self.qubits_arg(arg)?);
                }
                self.push(Instruction::Sync { qubits: all }, call.span, condition)?;
                continue;
            }
            // A gate whose first parameter is a register takes the subject whole.
            if let Some(definition) = self.gates.get(&call.name).cloned() {
                if definition.params[0].1 == ParamKind::Register {
                    self.expand(&definition, qubits.clone(), call, condition)?;
                    continue;
                }
            }
            for &q in &qubits {
                self.call(q, call, condition)?;
            }
        }
        if let Some(target) = measure {
            let bits = self.resolve(target, Kind::Bit)?;
            if bits.len() != qubits.len() {
                return Err(target.span.error(format!(
                    "{} qubit(s) cannot be measured into {} bit(s); the sizes must match",
                    qubits.len(),
                    bits.len()
                )));
            }
            for (&qubit, &bit) in qubits.iter().zip(&bits) {
                self.push(Instruction::Measure { qubit, bit }, target.span, condition)?;
            }
        }
        Ok(())
    }

    /// Add what `call` on qubit `q` does: an operation, a built-in gate, or a custom gate
    /// written out.
    fn call(&mut self, q: usize, call: &Call, condition: Option<&Condition>) -> Result<(), Error> {
        let name = call.name.as_str();
        match name {
            "reset" => {
                arity(call, 0)?;
                return self.push(Instruction::Reset { qubit: q }, call.span, condition);
            }
            "wait" => {
                arity(call, 1)?;
                let seconds = self.duration(&call.args[0])?;
                return self.push(
                    Instruction::Wait { qubit: q, seconds },
                    call.span,
                    condition,
                );
            }
            _ => {}
        }
        if let Some(signature) = builtin(name) {
            arity(call, signature.len())?;
            let mut qubits = vec![q];
            let mut angles = Vec::new();
            for (kind, arg) in signature.iter().zip(&call.args) {
                match kind {
                    ParamKind::Qubit => qubits.push(self.qubit_arg(arg)?),
                    _ => angles.push(self.angle(arg)?),
                }
            }
            let gate = match name {
                "idle" => Gate::Idle,
                "x" => Gate::X,
                "y" => Gate::Y,
                "z" => Gate::Z,
                "h" => Gate::H,
                "s" => Gate::S,
                "s_inverse" => Gate::SInverse,
                "t" => Gate::T,
                "t_inverse" => Gate::TInverse,
                "phase" => Gate::Phase(angles[0]),
                "rx" => Gate::Rx(angles[0]),
                "ry" => Gate::Ry(angles[0]),
                "rz" => Gate::Rz(angles[0]),
                "rotation" => Gate::rotation([angles[0], angles[1], angles[2]], angles[3])
                    .map_err(|error| self.site.unwrap_or(call.span).error(error.to_string()))?,
                "cnot" => Gate::Cnot,
                "cz" => Gate::Cz,
                "swap" => Gate::Swap,
                "controlled_phase" => Gate::ControlledPhase(angles[0]),
                _ => unreachable!("`builtin` gives a signature only for the gates built here"),
            };
            return self.push(Instruction::Gate { gate, qubits }, call.span, condition);
        }
        if let Some(definition) = self.gates.get(name).cloned() {
            return self.expand(&definition, vec![q], call, condition);
        }
        let mut message = format!(
            "`{name}` is not an operation or a gate defined above; the operations are: \
             {OPERATIONS}"
        );
        if !self.gates.is_empty() {
            let mut defined: Vec<&str> = self.gates.keys().map(String::as_str).collect();
            defined.sort_unstable();
            message.push_str(&format!(
                "; the gates defined so far: {}",
                defined.join(", ")
            ));
        }
        Err(call.span.error(message))
    }

    /// Record a custom gate. See "Custom gates" in the module documentation.
    fn define(
        &mut self,
        name: &str,
        params: &[Param],
        body: &[Statement],
        span: Span,
    ) -> Result<(), Error> {
        if RESERVED.contains(&name) || builtin(name).is_some() || NOT_GATES.contains(&name) {
            return Err(span.error(format!(
                "`{name}` is already a word of the language; give the gate another name"
            )));
        }
        if let Some(line) = self.imported.get(name) {
            return Err(span.error(format!(
                "a gate `{name}` is already imported, on line {line}; give this one another name"
            )));
        }
        if let Some(earlier) = self.gates.get(name) {
            return Err(span.error(format!(
                "a gate `{name}` is already defined, on line {}",
                earlier.line
            )));
        }
        for (i, param) in params.iter().enumerate() {
            if RESERVED.contains(&param.name.as_str()) {
                return Err(param.span.error(format!(
                    "`{}` is a reserved word and cannot be a parameter",
                    param.name
                )));
            }
            if params[..i].iter().any(|other| other.name == param.name) {
                return Err(param
                    .span
                    .error(format!("`{name}` already has a parameter `{}`", param.name)));
            }
        }
        let mut inference = Inference {
            gate: name,
            params,
            kinds: params
                .iter()
                .map(|p| p.register.then_some((ParamKind::Register, p.span.line)))
                .collect(),
            loop_vars: Vec::new(),
            gates: &self.gates,
        };
        inference.statements(body)?;
        let mut typed = Vec::with_capacity(params.len());
        for (param, kind) in params.iter().zip(&inference.kinds) {
            match kind {
                Some((kind, _)) => typed.push((param.name.clone(), *kind)),
                None => {
                    return Err(param.span.error(format!(
                        "`{}` is never used in `{name}`, so it is neither a qubit nor a number",
                        param.name
                    )))
                }
            }
        }
        if typed[0].1 == ParamKind::Number {
            let first = &params[0].name;
            return Err(params[0].span.error(format!(
                "`{first}` is used as a number, but a gate's first parameter is the qubit (or \
                 register) it is called on, as in `{first}.{name}(…)`"
            )));
        }
        let definition = Rc::new(Definition {
            params: typed,
            body: body.to_vec(),
            line: span.line,
            scope: Rc::clone(&self.gates),
        });
        Rc::make_mut(&mut self.gates).insert(name.to_string(), definition);
        Ok(())
    }

    /// Take `item`'s gate from its library module and make it callable by its name here. Its
    /// scope comes with it, so the module's other gates it calls work without being callable
    /// from the program.
    fn import(&mut self, item: &Imported) -> Result<(), Error> {
        let (module, gate) = (item.module.as_str(), item.gate.as_str());
        let exports = self.module(module, item.span)?;
        let Some(definition) = exports.get(gate) else {
            let mut names: Vec<&str> = exports.keys().map(String::as_str).collect();
            names.sort_unstable();
            return Err(item.span.error(format!(
                "`{module}` has no gate `{gate}`; its gates are: {}",
                names.join(", ")
            )));
        };
        if let Some(line) = self.imported.get(gate) {
            return Err(item
                .span
                .error(format!("`{gate}` is already imported, on line {line}")));
        }
        if let Some(earlier) = self.gates.get(gate) {
            return Err(item.span.error(format!(
                "a gate `{gate}` is already defined, on line {}; `use {module}.{gate}` would \
                 give the name two meanings",
                earlier.line
            )));
        }
        self.imported.insert(gate.to_string(), item.span.line);
        Rc::make_mut(&mut self.gates).insert(gate.to_string(), Rc::clone(definition));
        Ok(())
    }

    /// The gates library module `name` defines (not those it imports), loading it the first time.
    /// A module is compiled like a program of `use` and `gate` statements only, by a compiler of
    /// its own, so nothing of the program around it can change what its gates mean.
    fn module(&mut self, name: &str, span: Span) -> Result<Gates, Error> {
        if let Some(exports) = self.modules.get(name) {
            return Ok(Rc::clone(exports));
        }
        let Some(source) = library::source(name) else {
            return Err(span.error(format!(
                "`{name}` is not a library module; the modules are: {}",
                library::MODULES
                    .iter()
                    .map(|(module, _)| *module)
                    .collect::<Vec<_>>()
                    .join(", ")
            )));
        };
        if self.loading.iter().any(|m| m == name) {
            return Err(span.error(format!(
                "library module `{name}` uses itself, through {}",
                self.loading.join(" → ")
            )));
        }
        let inside = |error: Error| match error {
            Error::Program {
                line,
                column,
                message,
            } => span.error(format!(
                "in library module `{name}`, line {line}, column {column}: {message}"
            )),
            other => other,
        };
        let program = parse(&tokenize(source).map_err(inside)?).map_err(inside)?;
        let mut own = Vec::new();
        for statement in &program.statements {
            match statement {
                Statement::Gate { name, .. } => own.push(name.clone()),
                Statement::Use { .. } => {}
                _ => {
                    return Err(span.error(format!(
                        "library module `{name}` holds something other than `use` and `gate`"
                    )))
                }
            }
        }
        let mut loader = Compiler {
            modules: std::mem::take(&mut self.modules),
            loading: self
                .loading
                .iter()
                .cloned()
                .chain([name.to_string()])
                .collect(),
            ..Compiler::default()
        };
        let result = loader.statements(&program.statements, None);
        self.modules = std::mem::take(&mut loader.modules);
        result.map_err(inside)?;
        let exports: Gates = Rc::new(
            own.into_iter()
                .map(|gate| {
                    let definition = Rc::clone(&loader.gates[&gate]);
                    (gate, definition)
                })
                .collect(),
        );
        self.modules.insert(name.to_string(), Rc::clone(&exports));
        Ok(exports)
    }

    /// Write out custom gate `definition`'s body for `call` on `subject`: one qubit, or the
    /// whole register for a gate whose first parameter is a register.
    fn expand(
        &mut self,
        definition: &Definition,
        subject: Vec<usize>,
        call: &Call,
        condition: Option<&Condition>,
    ) -> Result<(), Error> {
        arity(call, definition.params.len() - 1)?;
        let mut given: Vec<(usize, String)> = Vec::new();
        let mut locals = Vec::with_capacity(definition.params.len());
        let (first, first_kind) = &definition.params[0];
        let register = *first_kind == ParamKind::Register;
        locals.push((first.clone(), bind(first, register, subject, &mut given)));
        for ((param, kind), arg) in definition.params[1..].iter().zip(&call.args) {
            let local = match kind {
                ParamKind::Number => Local::Number(self.angle(arg)?),
                ParamKind::Qubit | ParamKind::Register => {
                    let numbers = match kind {
                        ParamKind::Qubit => vec![self.qubit_arg(arg)?],
                        _ => self.qubits_arg(arg)?,
                    };
                    if let Some(&twice) = numbers.iter().find(|n| given.iter().any(|g| g.0 == **n))
                    {
                        return Err(arg.span().error(format!(
                            "`{}` is given qubit `{}` twice; its qubits must be different",
                            call.name, self.qubit_names[twice]
                        )));
                    }
                    bind(param, *kind == ParamKind::Register, numbers, &mut given)
                }
            };
            locals.push((param.clone(), local));
        }
        let outermost = self.site.is_none();
        if outermost {
            self.site = Some(call.span);
        }
        let start = self.pending.len();
        let outer_locals = std::mem::replace(&mut self.locals, locals);
        let outer_in_gate = std::mem::replace(&mut self.in_gate, true);
        let outer_gates = std::mem::replace(&mut self.gates, Rc::clone(&definition.scope));
        // An error while the body is written out depends on what this call gave, so it is
        // reported at the outermost call, naming where in the body it arose.
        let result = self
            .statements(&definition.body, condition)
            .map_err(|error| match error {
                Error::Program {
                    line,
                    column,
                    message,
                } if outermost && (line, column) != (call.span.line, call.span.column) => call
                    .span
                    .error(format!("in `{}`, at line {line}: {message}", call.name)),
                other => other,
            });
        self.locals = outer_locals;
        self.in_gate = outer_in_gate;
        self.gates = outer_gates;
        if outermost {
            self.site = None;
        }
        result?;
        if outermost && start < self.pending.len() {
            self.gate_calls.push(GateCall {
                name: call.name.clone(),
                instructions: start..self.pending.len(),
                qubits: given,
            });
        }
        Ok(())
    }

    /// An argument that must be one qubit.
    fn qubit_arg(&self, arg: &Expr) -> Result<usize, Error> {
        match arg {
            Expr::Name(reference) => self.single(reference, Kind::Qubit),
            other => Err(other.span().error("expected a qubit here")),
        }
    }

    /// An argument that may be one qubit or a whole register.
    fn qubits_arg(&self, arg: &Expr) -> Result<Vec<usize>, Error> {
        match arg {
            Expr::Name(reference) => self.resolve(reference, Kind::Qubit),
            other => Err(other.span().error("expected a qubit or a register here")),
        }
    }

    fn angle(&self, arg: &Expr) -> Result<f64, Error> {
        let q = self.evaluate(arg)?;
        if q.time {
            return Err(arg.span().error(
                "this is a time; an angle is a plain number in radians, or written with `deg` \
                 or `pi`",
            ));
        }
        Ok(q.value)
    }

    fn duration(&self, arg: &Expr) -> Result<f64, Error> {
        let q = self.evaluate(arg)?;
        if !q.time {
            return Err(arg
                .span()
                .error("a wait needs a time with its unit, such as `200ns` or `1.5us`"));
        }
        if q.value < 0.0 {
            return Err(arg.span().error("a wait cannot be negative"));
        }
        Ok(q.value)
    }

    /// The value of an arithmetic expression, with its kind. See the module documentation.
    fn evaluate(&self, expr: &Expr) -> Result<Quantity, Error> {
        let plain = |value| Quantity { value, time: false };
        match expr {
            Expr::Number {
                value,
                suffix,
                span,
            } => match suffix.as_deref() {
                None => Ok(plain(*value)),
                Some("pi") => Ok(plain(value * PI)),
                Some("deg") => Ok(plain(value * PI / 180.0)),
                Some(unit) => match TIME_UNITS.iter().find(|(u, _)| *u == unit) {
                    Some((_, per_second)) => Ok(Quantity {
                        value: value / per_second,
                        time: true,
                    }),
                    None => Err(span.error(format!(
                        "`{unit}` is not a unit; use s, ms, us (or µs), ns, deg or pi"
                    ))),
                },
            },
            Expr::Name(reference) if reference.name == "pi" && reference.index.is_none() => {
                Ok(plain(PI))
            }
            Expr::Name(reference) => {
                let name = &reference.name;
                match self.local(name) {
                    Some(Local::Number(value)) if reference.index.is_none() => Ok(plain(*value)),
                    Some(Local::Number(_)) => Err(reference
                        .span
                        .error(format!("`{name}` is a number and has no `[ ]`"))),
                    Some(Local::Qubits { .. }) => Err(reference
                        .span
                        .error(format!("`{name}` is a qubit, not a number"))),
                    None if self.in_gate => Err(reference
                        .span
                        .error(format!("`{name}` is not a known number"))),
                    None => match self.symbols.get(name) {
                        Some(symbol) => Err(reference.span.error(format!(
                            "`{name}` is a {}, not a number",
                            match symbol.kind {
                                Kind::Qubit => "qubit",
                                Kind::Bit => "bit",
                            }
                        ))),
                        None => Err(reference
                            .span
                            .error(format!("`{name}` is not a known number"))),
                    },
                }
            }
            Expr::Len(reference, _) => Ok(plain(self.length(reference)? as f64)),
            Expr::Negate(inner, _) => {
                let q = self.evaluate(inner)?;
                Ok(Quantity {
                    value: -q.value,
                    time: q.time,
                })
            }
            Expr::Binary {
                op,
                left,
                right,
                span,
            } => {
                let (a, b) = (self.evaluate(left)?, self.evaluate(right)?);
                let time = match op {
                    '+' | '-' if a.time != b.time => {
                        return Err(span.error("a time and a plain number cannot be added"))
                    }
                    '+' | '-' => a.time,
                    '*' if a.time && b.time => {
                        return Err(span.error("a time times a time is not an angle or a time"))
                    }
                    '*' => a.time || b.time,
                    '^' if a.time || b.time => {
                        return Err(span.error("a power takes plain numbers, without units"))
                    }
                    '^' => false,
                    '%' if a.time || b.time => {
                        return Err(
                            span.error("a remainder takes plain whole numbers, without units")
                        )
                    }
                    '%' => false,
                    _ if b.time && !a.time => {
                        return Err(span.error("a plain number over a time is a frequency"))
                    }
                    _ => a.time && !b.time,
                };
                let value = match op {
                    '+' => a.value + b.value,
                    '-' => a.value - b.value,
                    '*' => a.value * b.value,
                    '^' => a.value.powf(b.value),
                    '%' => remainder(a.value, b.value, *span)?,
                    _ => a.value / b.value,
                };
                if !value.is_finite() {
                    return Err(span.error("the result is not a finite number"));
                }
                Ok(Quantity { value, time })
            }
        }
    }
}

/// `a % b`: the remainder of dividing the whole number `a` by the whole number `b ≥ 1`.
///
/// Dividing `a` by `b` means writing `a = q·b + ρ` with a whole quotient `q`. There is one such
/// `ρ` with `0 ≤ ρ < b`: take `q = ⌊a/b⌋`, the largest whole number with `q·b ≤ a`. Then
/// `ρ = a − q·b ≥ 0`, and `ρ < b`, because otherwise `q + 1` would fit too. That `ρ` is the
/// remainder. It is never negative, even for a negative `a` (`-1 % 5 = 4`, since
/// `-1 = (−1)·5 + 4`), so `x % N` is always one of `0, 1, …, N − 1`: what "x mod N" means in
/// number theory, and what an arithmetic circuit mod `N` needs as a constant.
///
/// Both sides must be whole and at most `2⁵³`, below which `f64` holds every whole number
/// exactly, so the remainder is exact. A divisor below 1 has no such `ρ` (`b = 0`) or is not what
/// "mod" means here (a negative `b`), so it is an error.
fn remainder(a: f64, b: f64, span: Span) -> Result<f64, Error> {
    let whole = |x: f64| x.fract() == 0.0 && x.abs() <= LARGEST_WHOLE;
    if !whole(a) || !whole(b) {
        return Err(span.error(format!(
            "a remainder takes whole numbers, but this is {a} % {b}"
        )));
    }
    if b < 1.0 {
        return Err(span.error(format!(
            "a remainder needs a divisor of at least 1, but this is {a} % {b}"
        )));
    }
    Ok(a.rem_euclid(b))
}

/// The local for a qubit or register parameter `param` bound to `numbers`, recording each qubit
/// with its parameter's name in `given`.
fn bind(
    param: &str,
    register: bool,
    numbers: Vec<usize>,
    given: &mut Vec<(usize, String)>,
) -> Local {
    for (k, &n) in numbers.iter().enumerate() {
        let name = if register {
            format!("{param}[{k}]")
        } else {
            param.to_string()
        };
        given.push((n, name));
    }
    Local::Qubits { numbers, register }
}

/// The check of a custom gate's body at its definition: every name it uses is a parameter, a
/// loop variable of its own, or `pi`; it holds gates only; and each parameter that is not a
/// register is used as one kind, a qubit or a number, recorded with the line of its first use.
struct Inference<'a> {
    gate: &'a str,
    params: &'a [Param],
    kinds: Vec<Option<(ParamKind, usize)>>,
    loop_vars: Vec<String>,
    gates: &'a HashMap<String, Rc<Definition>>,
}

impl Inference<'_> {
    fn statements(&mut self, statements: &[Statement]) -> Result<(), Error> {
        statements.iter().try_for_each(|s| self.statement(s))
    }

    fn statement(&mut self, statement: &Statement) -> Result<(), Error> {
        match statement {
            Statement::Chain {
                subject,
                calls,
                measure,
            } => self.chain(subject, calls, measure.as_ref()),
            Statement::For {
                var,
                var_span,
                start,
                end,
                body,
                ..
            } => {
                if RESERVED.contains(&var.as_str()) {
                    return Err(var_span.error(format!("`{var}` is a reserved word")));
                }
                if self.params.iter().any(|p| p.name == *var) || self.loop_vars.contains(var) {
                    return Err(
                        var_span.error(format!("`{var}` is already used in `{}`", self.gate))
                    );
                }
                self.number(start)?;
                self.number(end)?;
                self.loop_vars.push(var.clone());
                let result = self.statements(body);
                self.loop_vars.pop();
                result
            }
            Statement::Declare { span, .. } => {
                Err(span.error("declarations go outside gate definitions"))
            }
            Statement::When { span, .. } => Err(span.error(
                "a gate's body holds gates only; put the `when` around the gate's call instead",
            )),
            Statement::Gate { span, .. } => {
                Err(span.error("gates are defined at the top level, not inside a gate"))
            }
            Statement::Use { span, .. } => {
                Err(span.error("`use` goes at the top level, not inside a gate"))
            }
        }
    }

    fn chain(
        &mut self,
        subject: &Reference,
        calls: &[Call],
        measure: Option<&Reference>,
    ) -> Result<(), Error> {
        if let Some(bit) = measure {
            return Err(bit
                .span
                .error("a gate's body holds gates only, so it cannot measure"));
        }
        self.qubits(subject, true)?;
        for call in calls {
            let name = call.name.as_str();
            let signature: Vec<ParamKind> = if let Some(signature) = builtin(name) {
                signature.to_vec()
            } else if let Some(definition) = self.gates.get(name) {
                definition.params[1..]
                    .iter()
                    .map(|&(_, kind)| kind)
                    .collect()
            } else if name == self.gate {
                return Err(call.span.error(format!("`{name}` cannot use itself")));
            } else if NOT_GATES.contains(&name) {
                return Err(call.span.error(format!(
                    "`{name}` is not a gate, and a gate's body holds gates only"
                )));
            } else {
                return Err(call.span.error(format!(
                    "`{name}` is not a gate, or not one defined above `{}`",
                    self.gate
                )));
            };
            arity(call, signature.len())?;
            for (kind, arg) in signature.iter().zip(&call.args) {
                match (kind, arg) {
                    (ParamKind::Number, expr) => self.number(expr)?,
                    (_, Expr::Name(reference)) => {
                        self.qubits(reference, *kind == ParamKind::Register)?
                    }
                    (ParamKind::Qubit, other) => {
                        return Err(other.span().error("expected a qubit here"))
                    }
                    (_, other) => {
                        return Err(other.span().error("expected a qubit or a register here"))
                    }
                }
            }
        }
        Ok(())
    }

    /// `reference` used as qubits: one qubit, or with `whole`, a register used whole.
    fn qubits(&mut self, reference: &Reference, whole: bool) -> Result<(), Error> {
        let name = &reference.name;
        if self.loop_vars.contains(name) {
            return Err(reference.span.error(format!(
                "`{name}` is a loop variable, a number, not a qubit"
            )));
        }
        let i = self.param(reference)?;
        match (&reference.index, self.params[i].register) {
            (Some(index), true) => self.number(index),
            (Some(_), false) => Err(reference.span.error(format!(
                "`{name}` is not a register parameter (written `{name}[]`), so it has no `[ ]`"
            ))),
            (None, true) if whole => Ok(()),
            (None, true) => Err(reference.span.error(format!(
                "`{name}` is a register; pick one element, such as `{name}[0]`"
            ))),
            (None, false) => self.note(i, reference, ParamKind::Qubit),
        }
    }

    /// `expr` used as a plain number.
    fn number(&mut self, expr: &Expr) -> Result<(), Error> {
        match expr {
            Expr::Number { .. } => Ok(()),
            Expr::Negate(inner, _) => self.number(inner),
            Expr::Binary { left, right, .. } => {
                self.number(left)?;
                self.number(right)
            }
            Expr::Len(reference, _) => {
                let name = &reference.name;
                if self.loop_vars.contains(name) {
                    return Err(reference
                        .span
                        .error(format!("`{name}` is a loop variable, not a register")));
                }
                let i = self.param(reference)?;
                if !self.params[i].register {
                    return Err(reference.span.error(format!(
                        "`len` takes a register parameter, written `{name}[]`"
                    )));
                }
                if reference.index.is_some() {
                    return Err(reference
                        .span
                        .error("`len` takes a whole register, without `[ ]`"));
                }
                Ok(())
            }
            Expr::Name(reference) => {
                let name = &reference.name;
                if (name == "pi" || self.loop_vars.contains(name)) && reference.index.is_none() {
                    return Ok(());
                }
                if self.loop_vars.contains(name) {
                    return Err(reference
                        .span
                        .error(format!("`{name}` is a number and has no `[ ]`")));
                }
                let i = self.param(reference)?;
                if self.params[i].register {
                    return Err(reference.span.error(format!(
                        "`{name}` is a register, not a number; `len({name})` is its size"
                    )));
                }
                if reference.index.is_some() {
                    return Err(reference.span.error(format!(
                        "`{name}` is not a register parameter (written `{name}[]`), so it has \
                         no `[ ]`"
                    )));
                }
                self.note(i, reference, ParamKind::Number)
            }
        }
    }

    /// The position of the parameter `reference` names.
    fn param(&self, reference: &Reference) -> Result<usize, Error> {
        self.params
            .iter()
            .position(|p| p.name == reference.name)
            .ok_or_else(|| {
                reference.span.error(format!(
                    "`{}` is not a parameter of `{}`; a gate's body can use only its parameters, \
                     its loop variables and `pi`",
                    reference.name, self.gate
                ))
            })
    }

    /// Note that parameter `i` is used as a `kind` at `reference`.
    fn note(&mut self, i: usize, reference: &Reference, kind: ParamKind) -> Result<(), Error> {
        match self.kinds[i] {
            Some((earlier, line)) if earlier != kind => Err(reference.span.error(format!(
                "`{}` is used as a {} on line {line}, so it cannot be used as a {} here",
                reference.name,
                earlier.name(),
                kind.name()
            ))),
            Some(_) => Ok(()),
            None => {
                self.kinds[i] = Some((kind, reference.span.line));
                Ok(())
            }
        }
    }
}

#[cfg(test)]
#[path = "../../tst/lang/compiler_tests.rs"]
mod tests;
