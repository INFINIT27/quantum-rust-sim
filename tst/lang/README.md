# `tst/lang/` — tests for the language

> **Purpose:** Unit tests for [`../../src/lang/`](../../src/lang/README.md).
> **Edit here to:** test the lexer, the parser, the compiler or device files, or an error message.
> **Not here:** the code under test, in [`../../src/lang/`](../../src/lang/README.md).

| File | Job |
| --- | --- |
| `lexer_tests.rs` | Tokens with their line and column; numbers and their suffixes, including `µs` and the `.` after an index; every symbol; `..`, `^` and `%`, and `0..4` split before the dots; a stray character reported where it is. |
| `parser_tests.rs` | A chain's tree; declarations and nested blocks; a gate definition's tree, and one missing its parameters or braces; a power binding tightest and joining from the right, with a leading minus applied after it; indexes as expressions and `len`; a loop's tree and its errors; register parameters written `q[]`; `*` binding tighter than `+` and both joining from the left; `%` binding like `*` and joining from the left; how statements end; misplaced tokens reported where they are. |
| `compiler_tests.rs` | Teleportation, registers and nested blocks compiled to the circuits built by hand; every operation to its gate; units and arithmetic to their values; custom gates written out with the qubits and angles a call gives, the Toffoli on all eight inputs, a gate using another and a conditioned call conditioning every piece, every definition error and every call error at its place; loops written out once per value of a half-open range, nesting and inside `when`; the inverse Fourier transform written with loops on a register of any size, decoding every phase ramp for 1 to 4 qubits; register parameters taking a register or one qubit; powers of plain numbers only; the remainder against its definition (`a = ⌊a/b⌋·b + ρ`, `0 ≤ ρ < b`) for `a` from −30 to 30 and `b` from 1 to 7, exact up to `2⁵³`, and its errors (a divisor below 1, a fraction, a time); every loop error, the expansion limit for a long loop and for gates that double, and register-parameter errors at the definition; quantities of the wrong kind, unknown and misused names, and the circuit's own errors, each at its line and column. |
| `library_tests.rs` | Every gate of every module importable by name, all of a module's gates at once; `use` taking only the gates it names, and a module exporting only its own gates; a library gate keeping its own helpers when the program defines a `qft`, `toffoli` and `cswap` of its own; every error of `use` at its place (an unknown module or gate, `.gate` missing, a name imported twice, defined after or before an import, `use` inside `when`, `for` or a gate, `use` as a name). Each gate against its derivation: the Toffoli and the controlled swap on all eight inputs; the triply controlled phase acting on `|1111⟩` only, by phase kickback for π and π/2; `qft` leaving every number on 1 to 4 qubits as turns of `π·b/2ʲ`, and `iqft` undoing it; adding a constant as phases wrapping mod `2⁴`; `set` writing every `n` from −20 to 40 into 4 qubits as `n mod 16`, with one X per bit that is 1 and no other gate, and XORing into a register that is not at 0; `maj` and `uma` on all eight inputs of a column; both register adders and both subtractors on every pair of 3-bit numbers, with `a` and the helper left as they were; a 2-bit number added into 3 qubits, keeping its carry; a superposition of eight numbers added in one run, then taken back to `|000⟩`, which a leftover record of `a` would spoil; the two-qubit gates of each adder for 1 to 12 bits against the derived counts, with the Fourier adder the smaller up to 9 bits; each logic gate (`and`, `or`, `xor`, `nand`, `nor`, `xnor`) on all eight inputs, XORing its truth table into `t` and undone by a second application; `not` on every 3-bit number, and the bitwise gates on every pair of 2-bit numbers and every `t`; `less` (both ways round) and `equal` on every pair of 3-bit numbers and both values of `t`, with `a`, `b` and the helper left as they were; `mul` adding every product of 2-bit numbers into 4 qubits from 0 and from 5, and of 3-bit numbers into 6 qubits whole and into 3 mod 8 (trajectory engine); `unmul` taking every product of 2-bit numbers out of 4 qubits, from 0 (wrapping below zero) and from 13, and `mul` then `unmul` on the even superposition of all sixteen pairs leaving no trace, which `mul` alone does not; `divide` for every divisor of 2 bits and every dividend whose quotient fits, top qubits of `r` included, and every 3-bit dividend by every 3-bit divisor (trajectory engine); the two-qubit gates of `less`, `equal`, `mul`, `unmul` and `divide` against the derived counts; the modular adder for every `b`, `A < 7` and pair of controls, with its helper cleared (exact engine); the modular multiplier taking `y` to `A·y mod 7` with its helpers back at 0 (trajectory engine, every shot agreeing). |
| `device_file_tests.rs` | The documentation's three-qubit chip read to the device built by hand with the same numbers (a group of gates, a named gate over it, a published error converted, a link's `zz` in hertz turned to radians per second); a frequency plan read to the device `Device::from_physics` builds; 100 µs written as `100us`, `0.1ms`, `1/10kHz` and `2 * 50µs`, and quantities of the wrong dimension refused, naming both (a frequency for a time, a time plus a frequency, a time times a frequency, a time over a temperature, a power of a time, an unknown unit, a remainder); a setting left out as the ideal value, `T2` as `2·T1`; a published error refused where qubits differ in `T1` or where relaxation alone exceeds it; every other error at its line and column; a program run on the device its file describes, keeping its excitation with probability `1/e` after one `T1`. |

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
- `%` taking the sign of the left side (Rust's `%` for `rem_euclid`, so `-1 % 5` is `-1`), on
  2026-12-01: the remainder test fails.

The library's tests, on 2026-12-01 (the first three breaks were made while these gates were still
in the lab's `shor_gates.qsim` and `grover.qsim`, with the same tests there):

- The middle piece of `cccphase` turned by `+θ/2` instead of `−θ/2`: the triply controlled phase
  test fails, and with it Grover's.
- The modular adder without the flips around its sign bit, so `anc` is set from the sign instead
  of its opposite: the adder test fails.
- The multiplier uncomputing with `A` instead of `A⁻¹`, leaving `b` holding a value: the
  multiplier test fails.
- A gate's body written out with the gates of the place it is called from, not its own scope: the
  helper test fails, and so do the Toffoli, triply controlled phase, adder and multiplier tests,
  whose gates no longer find their helpers.
- A module exporting every gate it can call, imported ones included: the test of `use` taking
  only what it names fails, since `arithmetic.qft` then works.

Device files, on 2026-12-12:

- Multiplying quantities by subtracting their powers instead of adding them: the dimensions test
  fails.
- A link's `zz` taken as radians per second, without the `2π`: the hand-built and
  frequency-plan tests fail.

The register adders, on 2026-12-13:

- `uma` putting `b` back instead of writing the sum bit (`a` into `b` in place of `c`): the
  column, adder and superposition tests fail.
- The Fourier adder turning by half (`π/2^(j−k+1)`): the shorter-number, adder and superposition
  tests fail.
- `ripple_sub` without its second flip of `b`: the adder and superposition tests fail.
- `add` leaving a phase on `a` (a `z` on `a[0]` at the end): only the superposition test fails.
  Every basis state still adds correctly, so only a test on a superposition can see it.
- `set` without its division by `2^k`, so bit `k`'s loop runs `2^k` times instead of once: the
  `set` test fails. An even number of flips leaves the qubit at 0, and the gate count is wrong.

Logic, comparing, multiplying and dividing, on 2026-12-14:

- `or` without its last flip of `t` (so it is `nor`): the logic-gate and bitwise tests fail.
- `less` without its `unmaj` steps, leaving the carries in `a` and `c`: the comparison and
  gate-count tests fail.
- `equal` without its first flip of `t`: the comparison test fails.
- `c_phi_add_at` turning by the whole angle in its last piece instead of half: the
  multiplication and division tests fail, as both are built on it.
- `divide` without flipping `q[i]`, leaving the sign in place of the quotient bit: the division
  test fails.
- `divide` reading the sign from the second-highest qubit of `r`: the division test fails.

Undoing a multiplication, on 2026-12-23:

- `unmul` calling `c_phi_add_at` (adding again): the unmultiplying test fails.
- `c_phi_sub_at` with its middle turns not negated: the unmultiplying test fails.
- `c_phi_sub_at` with its turns from `c` not negated: the unmultiplying test fails.

No constants. Wired in by `#[path]` stubs (see [`../README.md`](../README.md)); a new file here
mirrors a new file in `src/lang/`.
