# `tst/physics/` — tests for the physics layer

> **Purpose:** Unit tests for [`../../src/physics/`](../../src/physics/README.md).
> **Edit here to:** test a constant or an equilibrium law.
> **Not here:** the code under test, in [`../../src/physics/`](../../src/physics/README.md).

| File | Job |
| --- | --- |
| `thermal_tests.rs` | The population ratio equals the Boltzmann factor at 5 GHz and 50 mK; zero when cold, one half when hot, no overflow when very cold; bad inputs rejected. |

No constants. Wired in by `#[path]` stubs (see [`../README.md`](../README.md)); a new file here
mirrors a new file in `src/physics/`.
