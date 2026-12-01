# `tst/noise/` — tests for the noise layer

> **Purpose:** Unit tests for [`../../src/noise/`](../../src/noise/README.md): each kind of noise
> against its derivation, and a device's timing against the textbook experiments.
> **Edit here to:** test a channel, relaxation, readout, a device's checks, or the noise model.
> **Not here:** the code under test, in [`../../src/noise/`](../../src/noise/README.md).

| File | Job |
| --- | --- |
| `relaxation_tests.rs` | The channel against the master equation integrated numerically (four regimes, cold and warm, `T2` below and at `2·T1`); against the derived populations and coherence; relaxing twice equals relaxing for the total time; every state ends at equilibrium; `T2 > 2·T1` rejected. |
| `channel_tests.rs` | Depolarizing noise against its definition on mixed states of one and two qubits; Pauli noise; the two-qubit Pauli layout; the coupling against the series for its exponential; zero weights dropped; malformed channels rejected; every channel preserves probability over its range (proptest). |
| `readout_tests.rs` | Recording, `scramble` against its definition, `unscramble` as its inverse, uninformative readout rejected. |
| `device_tests.rs` | A device's checks; links in either order; converted depolarizing noise has the asked-for fidelity on every state, as derived. |
| `model_tests.rs` | Noise inserted where asked; on the exact engine, energy decay to the thermal population, Ramsey dephasing at `T2`, the coupling phase, a finished qubit relaxing until the end, and a device's gate, readout and reset errors; what a device cannot run refused; a conditioned gate that does not run still spending its slot, relaxing as a wait would. |

No constants. Wired in by `#[path]` stubs (see [`../README.md`](../README.md)); a new file here
mirrors a new file in `src/noise/`.
