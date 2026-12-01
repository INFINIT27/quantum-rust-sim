# `src/lang/` — the language

> **Purpose:** Program text compiled into a checked `Circuit`: the lexer (characters to tokens),
> the parser (tokens to a syntax tree, by recursive descent) and the compiler (names, units,
> `when` blocks, registers, custom gates, loops), with every error at its line and column.
> **Edit here to:** change the syntax, add an operation or a unit, improve an error message.
> **Not here:** what an instruction means and its checks, in [`../circuit/`](../circuit/README.md).
> Device files and the command-line runner, which are not built yet.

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
gate fan(c, t[]) { for i in 0..len(t) { c.cnot(t[i]) } }   # a register of any size
```

## What lives here

| File | Job |
| --- | --- |
| `mod.rs` | The language described, its grammar, and `compile`. |
| `lexer.rs` | `tokenize`, `Token`, `TokenKind`, `Span`: names, numbers with their suffix, symbols (`..` and `^` included), line ends; comments and spaces dropped. |
| `parser.rs` | `parse` and the syntax tree (`Program`, `Statement`, `Expr`, …); one function per grammar rule; precedence by one rule per level, and why a power joins from the right. |
| `compiler.rs` | `compile_program` and `Compiled` (the circuit, the names of its qubits and bits, the source line of each instruction, and `GateCall`s, which instructions each custom gate's call became); dimensional analysis of times and angles; custom gates, register parameters and their parameters' kinds read from the body, and why a body holds gates only; loops, why their range is half-open, and the expansion limit. |
| `constants.rs` | `MAX_EXPANSION_STEPS`. |

## Constants

| Constant | Value | Why |
| --- | --- | --- |
| `MAX_EXPANSION_STEPS` | 100 000 | Instructions written plus loop turns before the compiler stops: loops and gates are written out in full, and a mistyped bound must give an error at once in the lab, not a frozen window. Well above a 30-qubit circuit a thousand layers deep. |

The fixed tables (the SI prefixes, the keywords, `2⁵³` for whole numbers) are marked
`ALGORITHM CONSTANT` next to their use in `compiler.rs`.

## Sources

The SI prefixes: BIPM, *The International System of Units (SI)*, 9th edition (2019), table 7.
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
- **Depends on `circuit` only.**

## Tests

`../../tst/lang/`:

- the lexer's tokens and their places;
- the parser's trees, precedence and errors;
- the compiler against circuits built by hand: teleportation, registers, nested blocks, every
  operation;
- units and arithmetic, and every kind of error with its line and column.

## Adding a file here

A new step of the language: for example device files, or a printer from `Circuit` back to text.
It reports errors as `Error::Program` with a place.
