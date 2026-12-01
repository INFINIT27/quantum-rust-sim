# `tst/linalg/` — tests for the linear algebra

> **Purpose:** Unit tests for [`../../src/linalg/`](../../src/linalg/README.md).
> **Edit here to:** test a matrix operation or the Pauli products.
> **Not here:** the code under test, in [`../../src/linalg/`](../../src/linalg/README.md).

| File | Job |
| --- | --- |
| `matrix_tests.rs` | A product worked by hand; the tensor product's ordering; adjoint, conjugate, trace, `cis`; unitary, zero and finite checks. |
| `pauli_tests.rs` | All 64 products on three qubits against their matrices; each Pauli squares to `I`, `Y = iXZ`, `X` and `Z` anticommute; identity factors dropped, repeats rejected. |

No constants. Wired in by `#[path]` stubs (see [`../README.md`](../README.md)); a new file here
mirrors a new file in `src/linalg/`.
