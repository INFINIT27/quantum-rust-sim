# `src/noise/` — channels, relaxation, devices, and noisy programs

> **Purpose:** Everything that makes a run imperfect, derived from physics: channels as operators
> that preserve probability; relaxation (`T1`, `T2`, thermal population) from the master equation;
> depolarizing and coupling noise; readout error; the `Device` it is all derived from; and
> `NoiseModel::compile`, which turns a circuit into the `Program` the engines run.
> **Edit here to:** add a kind of noise or a device property; change where noise is inserted or
> how idle time becomes relaxation.
> **Not here:** applying a channel to a state, in [`../engine/`](../engine/README.md). The
> equilibrium population at a temperature, in [`../physics/`](../physics/README.md).

## What lives here

| File | Job |
| --- | --- |
| `mod.rs` | Declares the layer and exports its types. |
| `channel.rs` | `Channel` as a mixture of unitaries (sampled without looking at the state) or general operators. Pauli noise; depolarizing noise, with its expansion into Paulis derived; unitary errors; the `Z⊗Z` coupling, from its Hamiltonian. |
| `relaxation.rs` | `Relaxation` and its channel over a time, derived from the master equation with decay, excitation and dephasing; why `T2 ≤ 2·T1`; and the construction of its operators. |
| `readout.rs` | `ReadoutError` (two flip probabilities), `scramble` and its inverse `unscramble`, derived. |
| `device.rs` | `Device`, `QubitSpec`, `GateSpec`, `Link`, their checks, and gate infidelity to depolarizing noise, derived. |
| `model.rs` | `NoiseModel` (by hand or for a device), `Op` (including `Op::When`, an op under a condition on classical bits), `Program`, and the timed compilation. |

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
  no extra relaxation during measurement or reset.
- **Readout error acts on the record,** never on the state.

## Tests

`../../tst/noise/`: the relaxation channel against the master equation integrated numerically and
against its derived solution; depolarizing noise against its definition; the coupling against the
series for its exponential; readout and its inverse; the conversion from infidelity on every
state; and, on the exact engine, energy decay, Ramsey dephasing, the coupling phase, and a device's
gate, readout and reset errors.

## Adding a file here

A new noise source with its own physics. Derive it in the doc comment from a cited law, check its
parameters, and test it against a closed form or a numerical integration.
