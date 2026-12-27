# `src/linalg/` — complex matrices and Pauli products

> **Purpose:** The arithmetic the other layers are written in: a small dense complex `Matrix`, and
> `PauliProduct` observables stored as a map on basis states, so an expectation value is one pass.
> **Edit here to:** add a matrix operation; change how Pauli products are stored.
> **Not here:** applying matrices to states, in [`../engine/`](../engine/README.md) (`kernel.rs`).
> Gate matrices, in [`../circuit/`](../circuit/README.md).

## What lives here

| File | Job |
| --- | --- |
| `mod.rs` | Declares the layer and exports `Matrix`, `Complex`, `cis`, `ZERO`, `ONE`, `I`, `Pauli`, `PauliProduct`, `Eigen`, `eigen_symmetric`, `diagonalize_together`. |
| `matrix.rs` | `Matrix`: products, tensor product, adjoint, transpose, trace, determinant (by Gaussian elimination, derived), distance, the unitarity check. |
| `symmetric.rs` | `eigen_symmetric`: a real symmetric matrix's eigenvalues and orthogonal eigenvectors by Jacobi's rotations (why they exist, why each rotation's angle, why it ends, derived); `diagonalize_together`: two commuting ones at once. |
| `pauli.rs` | The Pauli matrices (Pauli 1927), and `PauliProduct`, which sends `|k⟩` to `factor(k)·|k ⊕ flips⟩`, derived in its doc comment. |

No `constants.rs`: nothing here is tunable. (Jacobi's method runs until rounding stops it; where
two eigenvalues count as equal is the caller's to say.)

## Sources

The Pauli matrices: W. Pauli, "Zur Quantenmechanik des magnetischen Elektrons", *Zeitschrift für
Physik* 43, 601–623 (1927). Volume and pages were checked on 2026-11-28; a DOI could not be
confirmed, so none is given.

## Rules

- **Ordering of a multi-qubit matrix:** the first listed qubit is the most significant bit of the
  index, so the matrix reads like the tensor product left to right. Every layer relies on this.
- The engines never build a full `2ⁿ×2ⁿ` matrix; `Matrix` is for gates, channel operators and
  tests.

## Tests

`../../tst/linalg/`: a product worked by hand, the tensor product's ordering, the Paulis' defining
relations, and all 64 products on three qubits against their full matrices.

## Adding a file here

General linear algebra, with no notion of circuits or states.
