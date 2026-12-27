# `tst/linalg/` — tests for the linear algebra

> **Purpose:** Unit tests for [`../../src/linalg/`](../../src/linalg/README.md).
> **Edit here to:** test a matrix operation or the Pauli products.
> **Not here:** the code under test, in [`../../src/linalg/`](../../src/linalg/README.md).

| File | Job |
| --- | --- |
| `matrix_tests.rs` | A product worked by hand; the tensor product's ordering; adjoint, conjugate, transpose, trace, `cis`; unitary, zero and finite checks; the determinant against `ad − bc`, `−1` for a swap of rows, `det(AB) = det A·det B` and `|det U| = 1` on random matrices. |
| `symmetric_tests.rs` | Jacobi's method on random symmetric matrices of sizes 1 to 6: `OᵀAO` diagonal, `OᵀO = I`, and known eigenvalues (one repeated) found again; two commuting matrices diagonalised together where one repeats an eigenvalue, which diagonalising it alone does not do; bad input refused. |
| `pauli_tests.rs` | All 64 products on three qubits against their matrices; each Pauli squares to `I`, `Y = iXZ`, `X` and `Z` anticommute; identity factors dropped, repeats rejected. |

## Shown to bite

2026-12-27, each break made on purpose and undone:

- Jacobi's angle with the wrong sign: both `symmetric_tests.rs` tests fail.
- The determinant not negated on a row exchange: the two-qubit decomposition's tests fail
  (`../transpile/`), where it decides the signs that make rotations.

No constants. Wired in by `#[path]` stubs (see [`../README.md`](../README.md)); a new file here
mirrors a new file in `src/linalg/`.
