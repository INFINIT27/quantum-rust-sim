# quantum-sim

A quantum computer simulated on this machine, noise included, built from the physics up, as the
base of a quantum programming language. Phase 1 (the simulator) is done; phase 2 (the language)
is under way.

Before doing anything, read the three files below. The first two are included in full; the third
is in `README.md`.

- **The code of conduct**, every rule and its reason. The one that matters most: build from the
  ground up, from direct physics and mathematical formulas, deriving each result where the code
  uses it. The owner is learning by building, so explain each new idea as it is introduced.
- **Where the project stands and what comes next**, with its background: `notes.md`, the owner's
  local tracking file.
- **What the project is and where things are**: `README.md`, then the `README.md` of the directory
  you are working in.

@../CONTRIBUTING.md

@../notes.md

## The local notes (`notes.md`)

`notes.md` is the owner's local tracking file. It is not published, so nothing that is published
refers to it: `README.md`, `CONTRIBUTING.md`, the directory READMEs and the code never mention
`notes.md`. Name what is not built yet in plain words instead ("not built yet").

- **It holds only what is open.** When an item is finished (or dropped), remove it from
  `notes.md` in the same change, and record it in `CHANGELOG.md`; a part of an item still open
  stays as an item of its own. Add new items as they are found. Name items rather than numbering
  them, so a reference to one stays true as others leave. The notes then always say where things
  stand, with nothing to remember about where an item was left.
- **The concepts list:** when a change introduces a new idea, add it to the concepts list, in
  learning order, with where it is derived and the test that demonstrates it.
- **Open citation checks** are listed there: a citation detail that could not be confirmed, or
  comes from memory.
- **Decisions that are the owner's** are recorded under Background, Decided, with their date.

## Quick reference

- Never commit or push to `main`, and never merge. Work goes on a branch of its own and reaches
  `main` through a pull request the owner merges in GitHub's UI. Commit and push only when the
  owner asks. Ask the owner before decisions that are theirs (see the code of conduct,
  section 4).
- Checks, in order:
  `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test`,
  `cargo test --release`, `cargo doc --no-deps`.
- Update `CHANGELOG.md` and `notes.md` in the same change as the work; a finished item leaves
  `notes.md`.
