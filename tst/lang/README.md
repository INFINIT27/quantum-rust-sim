# `tst/lang/` — tests for the language

> **Purpose:** Unit tests for [`../../src/lang/`](../../src/lang/README.md).
> **Edit here to:** test the lexer, the parser or the compiler, or an error message.
> **Not here:** the code under test, in [`../../src/lang/`](../../src/lang/README.md).

| File | Job |
| --- | --- |
| `lexer_tests.rs` | Tokens with their line and column; numbers and their suffixes, including `µs` and the `.` after an index; every symbol; `..` and `^`, and `0..4` split before the dots; a stray character reported where it is. |
| `parser_tests.rs` | A chain's tree; declarations and nested blocks; a gate definition's tree, and one missing its parameters or braces; a power binding tightest and joining from the right, with a leading minus applied after it; indexes as expressions and `len`; a loop's tree and its errors; register parameters written `q[]`; `*` binding tighter than `+` and both joining from the left; how statements end; misplaced tokens reported where they are. |
| `compiler_tests.rs` | Teleportation, registers and nested blocks compiled to the circuits built by hand; every operation to its gate; units and arithmetic to their values; custom gates written out with the qubits and angles a call gives, the Toffoli on all eight inputs, a gate using another and a conditioned call conditioning every piece, every definition error and every call error at its place; loops written out once per value of a half-open range, nesting and inside `when`; the inverse Fourier transform written with loops on a register of any size, decoding every phase ramp for 1 to 4 qubits; register parameters taking a register or one qubit; powers of plain numbers only; every loop error, the expansion limit for a long loop and for gates that double, and register-parameter errors at the definition; quantities of the wrong kind, unknown and misused names, and the circuit's own errors, each at its line and column. |

## Shown to bite

Each key test was checked by breaking the code on purpose, watching the test fail, and restoring
the code (2026-11-29):

- `when` and `when !` swapped: the teleportation and nested-block tests fail.
- `us` taken as milliseconds: the units test fails.
- `sum` reading unary terms instead of products, so `+` binds as tightly as `*`: the precedence,
  teleportation, units and wrong-kind tests fail.
- A custom gate's body written out without the call's condition: the conditioned-call test fails.
- Every qubit parameter bound to the subject: the expansion, Toffoli and conditioned-call tests
  fail.
- A call's instructions reported at the body's lines instead of the call's: the expansion test
  fails.
- A loop's range made inclusive (`..=`): the loop, inverse-transform, register and definition
  tests fail.
- A register parameter bound in reverse order: the inverse-transform and register tests fail.
- `^` computed as `*`: the power, loop and inverse-transform tests fail.

No constants. Wired in by `#[path]` stubs (see [`../README.md`](../README.md)); a new file here
mirrors a new file in `src/lang/`.
