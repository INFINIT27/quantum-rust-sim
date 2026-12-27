# `src/noise/` — channels, relaxation, devices, and noisy programs

> **Purpose:** Everything that makes a run imperfect, derived from physics: channels as operators
> that preserve probability; relaxation (`T1`, `T2`, thermal population) from the master equation;
> depolarizing and coupling noise; readout error; the `Device` it is all derived from; and
> `NoiseModel::compile`, which turns a circuit into the `Program` the engines run.
> **Edit here to:** add a kind of noise or a device property; change where noise is inserted or
> how idle time becomes relaxation.
> **Not here:** applying a channel to a state, in [`../engine/`](../engine/README.md). The
> equilibrium population at a temperature and the `ZZ` coupling from the qubits' levels, in
> [`../physics/`](../physics/README.md).

## What lives here

| File | Job |
| --- | --- |
| `mod.rs` | Declares the layer and exports its types. |
| `channel.rs` | `Channel` as a mixture of unitaries (sampled without looking at the state) or general operators. Pauli noise; depolarizing noise, with its expansion into Paulis derived; unitary errors; the `Z⊗Z` coupling, from its Hamiltonian. One channel `then` another, composed. |
| `relaxation.rs` | `Relaxation` and its channel over a time, derived from the master equation with decay, excitation and dephasing; why `T2 ≤ 2·T1`; the construction of its operators; and its average infidelity over a time in closed form. |
| `readout.rs` | `ReadoutError` (two flip probabilities), `scramble` and its inverse `unscramble`, derived. |
| `fidelity.rs` | `average_fidelity`: a channel's average fidelity, `(Σ\|Tr K\|² + d)/(d(d + 1))`, derived from the fourth moments of a uniformly random state; `pauli_twirl`, the Pauli channel with the same average fidelity, derived; why coherent errors add up faster than their twirl. `error_free_probability`, the twirl's weight on doing nothing, and `no_error_probability`, the chance a whole program runs with no error (an estimated success probability), derived, with what it leaves out. |
| `device.rs` | `Device`, `QubitSpec`, `GateSpec`, `Link`, their checks, and gate infidelity to depolarizing noise, derived. `GateSpec::from_published` turns a published gate error, which already includes relaxation, into the error beyond it (the two combined exactly, derived). `Device::from_physics` builds one from `QubitPhysics` and `Coupling`: thermal populations from frequency and temperature, `ZZ` couplings from the qubits' levels ([`../physics/`](../physics/README.md)). |
| `model.rs` | `NoiseModel` (by hand or for a device), `Op` (including `Op::When`, an op under a condition on classical bits), `Program`, and the timed compilation; a skipped conditioned instruction leaves its qubits idle, compiled under the condition's negation. |

No `constants.rs`: the tolerances are shared (`../constants.rs`).

## Sources

- The master equation: G. Lindblad, "On the generators of quantum dynamical semigroups",
  *Communications in Mathematical Physics* 48, 119–130 (1976), doi:10.1007/BF01608499; V. Gorini,
  A. Kossakowski and E. C. G. Sudarshan, "Completely positive dynamical semigroups of N-level
  systems", *Journal of Mathematical Physics* 17, 821–825 (1976), doi:10.1063/1.522979. Both
  checked on 2026-11-28.
- The Schrödinger equation, for the coupling: see [`../circuit/README.md`](../circuit/README.md).
- Everything else here (depolarizing noise in Paulis, the relaxation channel and its operators,
  the readout inverse, infidelity to depolarizing noise) is derived in the doc comments, with no
  other source.

## Rules

- **Every channel preserves probability,** checked when built, and every parameter is checked
  against its physical range (for example `T2 ≤ 2·T1`, which the master equation requires).
- **Timing with a device** (module doc of `model.rs`): the timeline is cut wherever anything starts
  or ends; idle qubits relax and linked idle pairs couple; every qubit idles until the circuit
  ends. Three stated simplifications: relaxation after the ideal gate, no coupling during gates,
  no extra relaxation during measurement or reset. A conditioned instruction's qubits are busy when
  it runs and idle when it is skipped (relaxing and coupling), unless a later measurement
  overwrites a bit it read while it still runs: the fourth simplification.
- **Readout error acts on the record,** never on the state.

## Tests

`../../tst/noise/`: the relaxation channel against the master equation integrated numerically and
against its derived solution; depolarizing noise against its definition; the coupling against the
series for its exponential; readout and its inverse; the conversion from infidelity on every
state; a device from physics; and, on the exact engine, energy decay, Ramsey dephasing, the
coupling phase, a skipped gate or reset leaving its qubit idle, and a device's
gate, readout and reset errors.

## Adding a file here

A new noise source with its own physics. Derive it in the doc comment from a cited law, check its
parameters, and test it against a closed form or a numerical integration.
