# Contributing: the code of conduct for this project

Read this before changing anything. It holds every rule the project follows, and the reason for
each, so that anyone can pick the work up at any time and continue it the same way. When a
directory's `README.md` adds a rule for that directory, both apply.

Start with [`README.md`](README.md) for what the project is and where things are.

## 1. Build from the ground up, and learn while building

This is the rule the project exists to keep. The owner is learning quantum computing by building
this system, so the code is also the textbook.

- **Start from direct physics and mathematics.** Every piece of the simulator rests on a law of
  physics or a mathematical fact, worked out here into the formula the code uses. Nothing enters
  as a ready-made result: a formula, a parameterisation, a convention or an algorithm taken whole
  from elsewhere is a step the owner did not get to learn. The laws in use so far:
  - the Schrödinger equation (`circuit/gate.rs`, `noise/channel.rs`, `physics/coupling.rs`);
  - the Born rule (`engine/state.rs`);
  - the Lindblad master equation (`noise/relaxation.rs`);
  - the canonical distribution (`physics/thermal.rs`).

  The mathematics is linear algebra, power series, probability and numerical integration, each
  used directly.
- **Derive every formula where it is used,** in the doc comment of the code. Show each step a
  reader needs to follow and check it, and say what the result means physically before or after
  the algebra. A derivation should let someone who knows the starting law, but not the result,
  arrive at the code.
- **Teach as you go.** When a change introduces a new idea (a new kind of noise, a new way of
  representing a state), explain the idea in plain words before the formulas, and name the test
  that demonstrates it after the physics it shows (for example
  `a_ramsey_experiment_loses_contrast_at_t2`). When reporting work to the owner, explain what was
  built and why it works, not only that it passes.
- **Dependencies are general tools only:** complex arithmetic, random numbers, threads; for
  the lab app alone (`lab/`), a window and UI toolkit; and for the GPU engine alone (`gpu/`), a
  GPU interface (`wgpu`). A library that brings physics or quantum
  computing with it would skip the part we are here to build, so it does not belong. The
  simulator library (`src/`) keeps to the first three, so it builds without any UI or GPU.
- **Cite each law's original source**, in full: authors, year, title, journal, volume, pages and
  DOI. Cite it where the law is used. A result we derived is not cited; its derivation is right
  there.
  - Exact SI constants cite the BIPM SI Brochure, 9th edition (2019).
  - Say when a citation detail could not be confirmed, or comes from memory. Never pass off an
    unchecked detail as checked.
- **Choose our own conventions** (qubit order, matrix layout, how a parameter is stated), and write
  each one's reason where it is defined.

## 2. Verification

- **Test against our own work.** That means closed forms we derived, the master equation
  integrated numerically (`tst/support.rs`), exponentials by their series, full matrices built
  entry by entry, and the exact engine against the trajectory engine. A test that compares two
  independent routes to the same physics both checks the code and teaches why the answer is
  right. Never test against a stored output.
- **Every test sets its inputs explicitly:** each device, channel and circuit states its numbers.
  No test relies on a default that might change.
- **Seed everything random.** Statistical comparisons allow five standard errors (`SIGMAS`), so a
  test always passes or always fails.
- **Show that a new key test can fail:** break the code on purpose, watch the test fail, then
  restore the code. Record what was tried in the test directory's README.
- **A change is finished only when all of these are clean,** run in this order:

  ```bash
  cargo fmt --check
  cargo clippy --all-targets --locked -- -D warnings
  cargo test
  cargo test --release
  cargo doc --no-deps
  ```

  Run in the project root, they cover the whole workspace: the library, the lab app (`lab/`), the
  GPU engine (`gpu/`) and the runner (`cli/`), all default members. Tests that need a GPU, which the
  GitHub runner lacks, are `#[ignore]`d; run them with
  `cargo test --release -p quantum-gpu -p quantum-run -p quantum-lab -- --ignored` whenever
  `gpu/`, `cli/` or `lab/` changes.
  The toolchain is pinned in `rust-toolchain.toml`, so every machine lints
  with the same clippy.
  GitHub runs the same five checks on every pull request into `main`
  ([`.github/workflows/rust.yml`](.github/workflows/rust.yml), job `checks`), on Linux. That
  catches what one machine cannot, such as the last bits of the maths library differing between
  Windows and Linux. A pull request merges only once its run has passed (section 4). There the
  debug tests are compiled with a little optimisation (`opt-level = 1`), which keeps their overflow
  checks and debug assertions and cuts them from minutes to seconds.
  Long measurements are `#[ignore]`d; run them with `cargo test --release -- --ignored` when you
  touch what they measure, and update the numbers they feed (`README.md`, How fast).

## 3. Structure

- **Constants:** every tunable value lives in the `constants.rs` of its directory, never in an
  implementation file. Its doc comment says why this value, what uses it, and what breaks if it
  changes, and its name carries its unit (`_S`, `_HZ`, `_K`, `_J_S`).
  - A value used by more than one layer goes in `src/constants.rs`.
  - Not a knob: a number that is part of a formula's meaning (the `½` in `θ/2`).
  - Not a knob: a fixed number of a published algorithm or a type. Keep it private, next to its
    use, with a comment saying it is not tunable, and the marker
    `// ALGORITHM CONSTANT: <what it is>`.
- **One `README.md` per directory that holds code**, `tst/` mirrors included. It opens on its
  third line with a quoted paragraph of three lines:
  - **Purpose:** what the directory owns;
  - **Edit here to:** the tasks that belong there;
  - **Not here:** where nearby concerns live instead.

  Then: its files, its constants, its sources, its rules, its tests, and what a new file must
  satisfy. Keep the tables true in the same change that moves a file. A new directory also gets a
  row in the root `README.md`.
- **Tests live in `tst/`,** mirroring `src/`, each pulled into its module by a stub at the end of
  the source file:

  ```rust
  #[cfg(test)]
  #[path = "../../tst/<layer>/<module>_tests.rs"]
  mod tests;
  ```
- **Layers depend downwards only:** `engine` → `noise` → `circuit` → `linalg`, with `physics` used
  by `noise`, `lang` above `circuit` (and, for device files, above `noise` and `physics`), and
  `transpile` (the back-end) above `engine` and `noise`, and `chip` (designing the chip) above
  `noise` and `physics`. The
  lab app (`lab/`), the GPU engine (`gpu/`) and the runner (`cli/`) are
  separate crates above the whole
  library; nothing in the library reads them.
- **One error type,** `Error`. Every fallible constructor checks its inputs and returns a `Result`;
  a value that exists is valid. The GPU engine runs programs with the same `Error`; only opening
  a GPU, which the library knows nothing of, has its own (`GpuError`).
- **Every public item is documented** (`#![warn(missing_docs)]`). The README explains why a
  directory exists; the doc comments explain the API and hold the derivations.
- **Reproducible:** a sum over a state uses `kernel::fixed_block_sum`, and every random choice
  comes from a per-run stream. The same seed must give the same result on any number of threads.

## 4. Working practice

- **Work on a branch, merge through the UI.** The repository lives on GitHub (`origin`), and
  `main` holds only reviewed work. Every change goes on a branch of its own, never on `main`,
  is pushed to that branch, and reaches `main` through a pull request that the owner reviews
  and merges in GitHub's web UI. Never commit or push to `main`, and never merge from the
  command line. The reason: `main` stays a series of reviewed states, and each pull request
  records what was reviewed and why it went in.
  - Commit and push only when the owner asks. Otherwise leave the change uncommitted in the
    working tree for the owner to review.
  - **The rule on `main`.** A ruleset in GitHub's settings (`merge-prevention`) blocks deleting
    `main` and force-pushing to it, and requires a pull request with one approving review. The
    owner is on its bypass list ("always allow"). That lets the owner merge their own pull
    requests, which GitHub never lets an author approve, but it also lets a push to `main`
    through. So branching first is a habit to keep, not something GitHub enforces for the owner.
    Wait for the CI job `checks` to pass before merging with the bypass: the bypass skips the
    approval, and the checks are what still guards `main`.

  From a change to a merged pull request:

  ```bash
  git switch main && git pull          # 1. start from an up-to-date main
  git switch -c my-change              # 2. a new branch, named after the change
  # 3. make the change; run the five checks of section 2 until all pass
  git status && git diff               # 4. review what changed
  git add path/to/file CHANGELOG.md    #    stage files by name
  git commit -m "feat(lang): add the remainder operator"   # conventional prefix: feat, fix,
                                       #    docs, refactor, test, chore
  git push -u origin my-change         # 5. push the branch (later pushes: plain `git push`)
  ```

  Then open a pull request into `main` on GitHub (the push prints a link), wait for `checks` to
  pass, review it, and merge it there. Afterwards:

  ```bash
  git switch main && git pull
  git branch -d my-change              # -d refuses if the branch was not merged
  git push origin --delete my-change   # unless GitHub already deleted it
  ```

  Rewrite only commits on your own branch. Once a commit is on `main`, undo it with a new commit
  (`git revert <commit>`), and never force-push `main`.
- **Record each day's changes** in `CHANGELOG.md`, newest day first, saying what changed and why.
- **Ask the owner** before a decision that is theirs: the language's syntax, a new dependency, a
  change to a rule in this file. Otherwise make the sensible choice and say what was chosen.
- **Report honestly.** If a check fails or a step is skipped, say so with the output. Never claim a
  result that was not run.
- **Windows:** this machine runs Windows. Edit text files with an editor, not with PowerShell
  5.1's `Set-Content`/`Out-File`, which re-encode UTF-8 and mangle the `→`, `ψ` and `≤` the
  derivations are written with.
