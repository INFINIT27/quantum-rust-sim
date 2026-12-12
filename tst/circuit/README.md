# `tst/circuit/` — tests for circuits

> **Purpose:** Unit tests for [`../../src/circuit/`](../../src/circuit/README.md).
> **Edit here to:** test a gate, the checks on instructions, or the time layout.
> **Not here:** the code under test, in [`../../src/circuit/`](../../src/circuit/README.md).

| File | Job |
| --- | --- |
| `gate_tests.rs` | Every gate unitary; each rotation equal to the series for `exp(−i(θ/2)·n·σ)`; rotations about one axis add; `H`, `S`, `T`, `Phase` and the Paulis satisfy their definitions; two-qubit gates on basis states; malformed gates rejected. |
| `circuit_tests.rs` | Valid instructions kept in order; bad indices, repeats, wrong counts, bad angles and waits rejected, leaving the circuit unchanged; a conditioned instruction checked like its inner one, and a conditioned `wait` or nested `when` rejected. |
| `condition_tests.rs` | A condition holds only when every term does; a contradiction never holds; a bit beyond the record reads 0; the cases of its negation never overlap and hold exactly when it fails, on every record of four bits. |
| `timing_tests.rs` | Separate qubits run together, a shared one waits, `Sync` aligns, a bad duration stops the layout; a conditioned gate waits for the measurement it reads; a measurement waits to overwrite a bit until it has been read and written. |

No constants. Wired in by `#[path]` stubs (see [`../README.md`](../README.md)); a new file here
mirrors a new file in `src/circuit/`.
