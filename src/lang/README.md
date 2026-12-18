# `src/lang/` — the language

> **Purpose:** Program text compiled into a checked `Circuit`: the lexer (characters to tokens),
> the parser (tokens to a syntax tree, by recursive descent) and the compiler (names, units,
> `when` blocks, registers, custom gates, loops, imports), with every error at its line and
> column; the library of gates that programs import with `use`; and device files, the hardware
> a program runs on, read into a `Device`.
> **Edit here to:** change the syntax, add an operation or a unit, improve an error message, add a
> gate or a module to the library, change the device-file format.
> **Not here:** what an instruction means and its checks, in [`../circuit/`](../circuit/README.md).
> What a device's numbers mean, in [`../noise/`](../noise/README.md). The command-line runner, in
> [`../../cli/`](../../cli/README.md).

## The syntax

Program files end in `.qsim` (`.qs` is taken by Q#).

Wire-centred, chosen by the owner on 2026-11-29: each statement names a qubit, then what happens to
it, joined with dots. The full description and the grammar are in `mod.rs`; in short:

```text
qubit a, b, c          # declarations; `qubit q[5]` is a register
bit m0, m1, out
a.ry(2pi/3)            # a call, with an angle
b.h.cnot(c)            # calls chain on one wire; a two-qubit gate's subject is its first qubit
a => m0                # measure into a bit
when m0 { c.z }        # classical feedback: run if m0 reads 1 (`when !m0` if it reads 0)
c.wait(200ns) => out   # numbers carry their unit
gate cz2(x, y) { y.h; x.cnot(y); y.h }   # a custom gate, used as `a.cz2(b)`
for i in 0..3 { q[i].cnot(q[i + 1]) }    # a loop: i = 0, 1, 2
a.phase(pi * ((5 * 2^3) % 21) / 32)      # % is the remainder of whole numbers, 0 to 20 here
gate fan(c, t[]) { for i in 0..len(t) { c.cnot(t[i]) } }   # a register of any size
use fourier.qft, controlled.toffoli      # gates from the library, called by their names
```

`use module.gate` was chosen by the owner on 2026-12-01: each gate is named, so a program says
which library gates it uses, and nothing unused comes in.

## Device files

Device files end in `.qdev`. Their format was chosen by the owner on 2026-12-12: blocks, like
programs, read by the same lexer, with the same numbers, units and arithmetic. The full
description is in `device_file.rs`; in short:

```text
measure 1us; reset 500ns
qubit 0..3 { t1 100us; t2 80us; temperature 50mK; frequency 5GHz; readout 2%, 4% }
gate one_qubit { time 30ns; error 0.1% }
gate cnot { time 300ns; error 1% published }   # a published figure, relaxation included
link 0, 1 { zz 50kHz }                         # or { exchange 5MHz }, from the levels
```

A setting left out is the ideal value. Every frequency is in hertz (cycles per second), turned
into radians per second where the model needs it.

## What lives here

| File | Job |
| --- | --- |
| `mod.rs` | The language described, its grammar, and `compile`. |
| `lexer.rs` | `tokenize`, `Token`, `TokenKind`, `Span`: names, numbers with their suffix, symbols (`..` and `^` included), line ends; comments and spaces dropped. |
| `parser.rs` | `parse` and the syntax tree (`Program`, `Statement`, `Expr`, …); one function per grammar rule; precedence by one rule per level, and why a power joins from the right. |
| `compiler.rs` | `compile_program` and `Compiled` (the circuit, the names of its qubits and bits, the source line of each instruction, and `GateCall`s, which instructions each custom gate's call became); dimensional analysis of times and angles; the remainder `%` of whole numbers, never negative, derived; custom gates, register parameters and their parameters' kinds read from the body, and why a body holds gates only; each gate's scope, the gates callable where it was defined, which its body is written out with; imports, a module compiled by a compiler of its own; loops, why their range is half-open, and the expansion limit. |
| `library.rs` | `MODULES` and `source`: the library, why it exists, what a module is, and why `use` takes only the gates named while their helpers come along hidden. |
| [`library/`](library/README.md) | The library's modules, one `.qsim` file each: `controlled`, `fourier`, `arithmetic` (adding and subtracting registers, two ways; comparing, multiplying and dividing them; and Shor's arithmetic), `logic` (NOT, AND, OR, XOR and their negations, made reversible), each gate derived in its comments. |
| `device_file.rs` | `read_device`: a device file read into a `Device`, with every error at its line and column. Dimensions as powers of the second and the kelvin, so frequencies and temperatures join times, and why multiplying adds the powers; hertz against radians per second; percentages; a published gate error converted; a link's coupling from an exchange coupling. |
| `constants.rs` | `MAX_EXPANSION_STEPS`, `MAX_DEVICE_QUBITS`. |

## Constants

| Constant | Value | Why |
| --- | --- | --- |
| `MAX_EXPANSION_STEPS` | 100 000 | Instructions written plus loop turns before the compiler stops: loops and gates are written out in full, and a mistyped bound must give an error at once in the lab, not a frozen window. Well above a 30-qubit circuit a thousand layers deep. |
| `MAX_DEVICE_QUBITS` | 1024 | The most qubits a device file may describe: any published chip fits, and a mistyped range (`qubit 0..5000000`) is an error at once. |

The fixed tables (the SI prefixes, the keywords, `2⁵³` for whole numbers) are marked
`ALGORITHM CONSTANT` next to their use in `compiler.rs`.

## Sources

The SI prefixes, for times, frequencies and temperatures: BIPM, *The International System of
Units (SI)*, 9th edition (2019), table 7.
Nothing else is taken from elsewhere. The syntax is our own and copies no existing quantum
language, and lexing and recursive-descent parsing are explained where they are used.

## Rules

- **One error, at its place.** Every step stops at the first problem and returns
  `Error::Program { line, column, message }`. A message says what was expected or what to write
  instead.
- **The circuit does the checking it already does.** The compiler resolves names and units. The
  checks on instructions (distinct qubits, finite angles, what may be conditioned) stay in
  `Circuit::add`, and its errors are reported at the instruction's place in the text.
- **Units are part of the value.** A time needs a time unit, and an angle cannot have one.
  Arithmetic checks the kinds.
- **A custom gate is written out at each call.** The circuit knows only built-in gates, so the
  engines and noise model need nothing new. A gate uses only gates defined above it, so writing
  out always ends. Loops are written out the same way, and the compiler counts what it writes.
- **A gate sees only its parameters,** its own loop variables and `pi`, so it means the same
  wherever it is called.
- **Depends on `circuit`;** device files also on `noise` (the `Device` they build) and `physics`
  (the population and the coupling a frequency plan gives). Both are below it.

## Tests

`../../tst/lang/`:

- the lexer's tokens and their places;
- the parser's trees, precedence and errors;
- the compiler against circuits built by hand: teleportation, registers, nested blocks, every
  operation;
- units and arithmetic, and every kind of error with its line and column;
- device files against the devices built by hand and from physics, dimensions, and their errors.

## Adding a file here

A new step of the language: for example a printer from `Circuit` back to text.
It reports errors as `Error::Program` with a place.
