# Changelog

Day-by-day record of changes to `quantum-sim`, newest first. One `##` heading per day
(`YYYY-MM-DD`), grouped under `Added` / `Changed` / `Removed` / `Fixed` / `Docs`. Each entry says
what changed and why.

## 2026-12-27

### Added

- **A back-end that fits a circuit to a chip** (`src/transpile/`). A chip runs a few native gates
  (say `rz`, `rx`, `cz`), and a two-qubit gate only between coupled qubits; until now a program
  using anything else was refused. These are the steps silicon design tools take, done for qubits:
  - **Placement:** greedy, by how often qubits interact, trying each first qubit and keeping the
    layout that needs the fewest swaps.
  - **Routing:** swaps along a shortest path (breadth-first search on the chip's graph) until
    a gate's qubits are neighbours. A swap moves a state exactly, so only the layout changes.
  - **Synthesis:** any one-qubit gate as three turns, by Euler angles derived from its matrix;
    a turn about one axis from turns about the others; `CNOT`, `CZ`, the controlled phase and
    `SWAP` from one entangling gate.
  - **Optimisation:** a run of one-qubit gates is one 2×2 unitary, so it becomes at most three
    turns; back-to-back self-inverse pairs are removed.
  - **Equivalence checking:** a circuit's whole unitary, compared up to a global phase by
    `1 − |Tr(U†V)|/D` (zero exactly for a phase, by Cauchy–Schwarz). Every step is tested this
    way, and the whole pipeline against the exact engine's outcomes.

  Chip shapes (`line`, `ring`, `grid`) build topologies for tests; a device's links give its own.
- **`qsim --transpile`** fits the program to the `--device` before running it, prints where each
  qubit went and what that cost (swaps, gate counts, depth, turns about Z), the predicted chance
  of no error, and reads observables where routing left their qubits.
  `cli/devices/line_of_five.qdev` is a chip that runs only `rz`, `rx` and `cz` in a line.
- **Routing that looks ahead.** A gate `d` apart needs `d − 1` swaps whichever are chosen, but
  which ones is free, so each swap is now the one that leaves the next twenty gates' qubits
  closest, nearer gates counting more. Grover's search on a line of five: 70 swaps become 46,
  and its two-qubit gates 330 become 280.
- **Any two-qubit gate, from at most three entangling gates** (`transpile/two_qubit.rs`). Every
  two-qubit unitary is one-qubit gates around a core `exp(i(a·X⊗X + b·Y⊗Y + c·Z⊗Z))` of three
  numbers, found by moving to a basis of Bell states in which one-qubit gates are real rotations
  and diagonalising `UᵀU` there; the core takes three `CNOT`s, two if a coordinate is zero, one
  if it is a `CNOT`'s, none for one-qubit gates alone. All derived, with Jacobi's method for real
  symmetric matrices (`linalg/symmetric.rs`) and a determinant (`Matrix::determinant`) written
  for it. `Unitary2` is now synthesised on any chip, and the optimiser rebuilds every run of
  gates on one pair of qubits that would take fewer: on a line, Grover's search goes from 280
  `CZ`s to 246 (the marked item from 0.075 to 0.091), the ripple adder from 95 to 80, division
  from 469 to 421.
- **A gate that is one turn is written as one turn:** synthesis used to write `Rx(θ)` as three
  gates by its Euler angles; it now checks first. Grover's one-qubit gates 1082 become 996.
- **How likely a run is to have no error** (`noise::no_error_probability`): every channel's Pauli
  twirl does nothing with probability `w_I = Σ|Tr K|²/d²`, so a run with independent errors is
  error-free with the product of them, times each measurement's chance of reading right. This is
  the estimated success probability hardware papers compare against. It sits a little below the
  exact engine's right answer (Bell 0.928 against 0.936), since some errors leave the answer alone.
- **The lab's chip in a line** (`DevicePreset::Line`): the superconducting chip wired as a real
  one, neighbours only, running `rz` (free), `rx` and `cz`. Every program is fitted to it on each
  edit (`lab/src/fitting.rs`) and runs fitted. "as fitted to the chip" in the circuit panel draws
  the fitted circuit, a map of the chip with where each qubit started and ended, and the cost;
  the report says it too. The step view, which follows the program as written, says it does not
  apply there.
- **Designing the chip itself** (`src/chip/`), the second part of designing circuits for a chip.
  The back-end fits a program to a chip that exists; this designs the chip:
  - **Layouts:** a line, a ring, a grid and a heavy hexagon (chains joined by bridges, no qubit
    with more than three neighbours), each at the smallest size with enough qubits.
  - **Collisions:** two coupled qubits stop being separate where a gap between their levels
    (`|Δ|`, `|Δ + α|`, `|Δ − α|`) closes against the coupling; two qubits sharing a neighbour couple
    through it by `J = (g_A·g_B/2)(1/(f_A − f_M) + 1/(f_B − f_M))`, derived by eliminating the
    neighbour, and collide when their own gap closes against `J`.
  - **Frequency plans:** every pair that could collide gets a different colour (distance-two
    graph colouring with the smallest reach between neighbours, by backtracking), colours become
    evenly spaced frequencies, and the spacing and order with the most margin under the `ZZ` budget
    are kept.
  - **Yield:** how often a chip made with its frequencies off by a Gaussian scatter still has no
    collision, with Gaussian draws derived from uniform ones (Box–Muller).
  - **Device:** the plan as a `Device` built from its physics, so a program can be fitted to the
    chip just designed and run.

  First results, with a typical transmon's figures and 20 MHz of scatter: lines, rings and heavy
  hexagons keep 77 MHz of margin and work about 97% of the time at 16 qubits; a grid crowds five or
  more frequencies together and works 45% of the time at 16 and 2.5% at 30. On a six-qubit Fourier
  round trip a grid
  needs the fewest swaps and reads the answer most often (0.25 against 0.14 on a line), and the
  chip's always-on `ZZ` takes a large share of every shape's success.
- **`Error::NoFrequencyPlan`**, for a chip whose frequencies cannot all be kept apart within its
  `ZZ` budget, with the best any plan reaches.
- **`qsim --chip line|ring|grid|heavy-hex`** designs a typical chip of that shape for the
  program, prints its plan (each qubit's frequency, each coupler's `ZZ`, the margin before the
  nearest collision, the worst `ZZ`, the yield of 2 000 chips made 20 MHz off), fits the program
  to it and runs it. So the device a program runs on can come from a design rather than a file.
- **`qsim --circuit`** prints the circuit that runs, one instruction per line, with each
  condition: after `--transpile` or `--chip`, the fitted circuit in native gates on physical
  qubits (`Q0`, `Q1`, …). Until now only its summary was printed.
- **`chip::made`**, one chip as made (each frequency off its plan by a Gaussian draw), the draw
  the yield makes, so a single made chip can be shown; and **`Check::tightest`**, the pair whose
  gap sets the margin.
- **The lab's Chip design window**, a front-end for designing the chip, as a layout tool shows a
  silicon design: choose a shape, a size and the figures (band, anharmonicity, coupling, `ZZ`
  budget, scatter), and see the chip drawn, each qubit shaded by its frequency, each coupler with
  its `ZZ`, the pair that sets the margin marked, the margin, the worst `ZZ` and the yield.
  "Make a chip" draws one chip as made with its collisions in red. "Run programs on this chip"
  selects a new device, **Designed chip**, to which programs are fitted and on which they run;
  the fitted view's chip map now draws any layout, not only a line.

### Fixed

- **A gate that is one turn is recognised on every machine.** Synthesis compared a gate with a
  turn by `phase_distance`, which grows as the square of their difference, against `1e-15`: true
  turns came out up to `6.7e-16` on Windows, and on Linux, whose `sin` and `cos` round differently,
  some crossed the line and were written as three turns, so the fitted circuit differed between
  the two. It now compares entries once the global phase is removed, which grows in proportion to
  the difference, against `1e-12`: true turns are within `1e-15` and every other gate the tests
  make is `1e-3` or more away.
- **A chip test that hung on the exact fitted circuit.** It asserted that on a ring the chip's
  `ZZ` pushes the right answer below the no-error prediction (0.15 against 0.17 on Windows); on
  GitHub's Linux runner it was 0.19, since the fitted circuit, and so how long each qubit idles
  under `ZZ`, came out different. The test now asserts what holds with a wide margin on every
  shape: `ZZ` lowers the right answer, and without it the answer beats the prediction.

### Changed

- **CI compiles the debug tests with a little optimisation** (`CARGO_PROFILE_DEV_OPT_LEVEL: 1` in
  `.github/workflows/rust.yml`). The debug test step had grown to eight and a half minutes, five
  and a half of them the library's tests run unoptimised. Overflow checks and debug assertions,
  the reason for a debug run, stay on at any optimisation level; on this machine the library's
  tests went from 121 s to 9.5 s, every test still run.

## 2026-12-26

### Added

- **The GPU engine holds up to 30 qubits.** One binding on the RTX 4070 SUPER holds at most just
  under 2 GiB (`2²⁷` amplitudes), so 28 qubits did not fit. A larger state is now cut into chunks
  of that size, one buffer each (`gpu/src/kernels.rs`). A qubit below the chunk size is a place
  within a chunk (local); one above picks the chunk (global). A gate's pairs or quadruples are
  the same as before, only spread over up to four chunks bound side by side, so one kernel covers
  every case. A Pauli product's flips and signs split the same way, the signs of the chunk number
  folded into the dispatch's power of `i`. 30 qubits (8 GiB, the library's limit) runs at 11 s
  per trajectory on the speed circuit. `GpuTrajectories::chunk_qubits` cuts a state into smaller
  chunks, for tests that compare the two cuts.
- **A parameter slot per dispatch** (`PARAM_SLOTS`): every dispatch reads its parameters at its
  own dynamic offset, so a gate on every chunk, or a sum over them, is one submission to the GPU.

- **The GPU engine in the lab.** A third engine, "Trajectories on the GPU", offered once a GPU is
  found: the lab looks for one on a thread of its own when it opens (finding it and compiling its
  kernels takes a moment), and keeps the engine for every run after. It makes the CPU engine's
  draws, so the same counts: a 22-qubit GHZ state, 2000 shots, in 27 s against 282 s on the CPU.

- **The GPU engine waits for the card once per trajectory.** Counting showed where a small run's
  time went: at 16 qubits, 32 waits of about 150 µs for sums and 110 submissions of about 28 µs,
  not the arithmetic. The draws a run takes do not depend on the state, only the choices they
  steer, so the CPU now passes each draw to the GPU, and a new kernel, `decide`, adds up the sum
  and makes the measurement's or noise step's choice there, keeping the record of classical bits
  on the card. Work is recorded and sent only when the CPU needs an answer: before a condition, and
  at the end of a run. A sum also runs on only as many workgroups as its terms need. A trajectory
  of the speed circuit at 16 qubits went from 10 ms to 1.5 ms (the CPU takes 4 ms), at 12 from
  7 ms to 0.9 ms; from 24 qubits up nothing changed beyond a few percent. The GPU still makes the
  CPU engine's draws. `Gpu::waits` counts the waits, for tests.

### Fixed

- **A large GPU state now gives its memory back at once.** wgpu frees a dropped buffer only once
  the GPU is done and the device is polled, so a 30-qubit state made right after a 29-qubit one
  found the old 4 GiB still held. A state now destroys its buffers when dropped, and a new one
  waits for that before allocating. A GPU without the memory refuses a state as `TooManyQubits`.

### Changed

- **The GPU kernels have fixed sizes** (`apply_one`, `apply_two`, and a sum for one or two qubits),
  and a sum copies its partial sums out in the same submission. Measured the same day, the engine
  is as fast as before at 24 and 27 qubits (131 ms against 130, 1.13 s against 1.09) and faster at
  16 (11 ms against 21).

### Docs

- **The GPU tests include the lab's** (`CONTRIBUTING.md`, section 2): the command for the tests
  that need a GPU is now `cargo test --release -p quantum-gpu -p quantum-run -p quantum-lab --
  --ignored`, run whenever `gpu/`, `cli/` or `lab/` changes, since the lab runs on the GPU engine
  and has GPU tests of its own. It also runs the lab's two long tests (about a minute together).

## 2026-12-23

### Added

- **`arithmetic.unmul`: undoing a multiplication.** `p ← p − a·b mod 2^len(p)`, so a program
  that multiplies into a helper register, uses the product (marks it with a phase, say) and must
  give the helper back at 0 can do so. It is `mul` with every turn negated, through the new
  `c_phi_sub_at`. The derivation: `mul` is `iqft · D · qft` with `D` a diagonal of phases, its
  inverse is `iqft · D⁻¹ · qft`, and negating every angle conjugates `D`'s matrix (a CNOT's is
  real), which for a diagonal of phases is its inverse. Same cost as `mul`; the alternative,
  multiplying again `2^len(p) − 1` times, costs that many times more. Tested on every pair of
  2-bit numbers, and on a superposition of all sixteen pairs, where `mul` then `unmul` must leave
  no trace: the superposition test the multiplier lacked.

### Changed

- **The Shor example uses the library.** `shor15.qsim` had its own copies of the Toffoli, the
  controlled swap and the inverse Fourier transform. It now imports `controlled.cswap`,
  `fourier.iqft` and `arithmetic.set`, and keeps only what is particular to 15: multiplying by 7
  and by 4 mod 15. The counting qubits now control the powers in the opposite order (`c[2]`
  controls `U`), derived so that the library's `iqft` leaves `m` in `c` with no reversing. Same
  peaks, 0, 2, 4 and 6. The example's tests of its own Toffoli, swap and transform were removed;
  the library's tests cover them.

## 2026-12-19

### Added

- **Comments and messages shown as formatted text in the lab.** The Experiment panel showed a
  program's comments as typed, backticks included (`` `out` ``), broken where the editor breaks
  them. Now `` `code` `` is code, `**bold**` is bold and `*italic*` is italic. Lines that follow
  each other join into paragraphs that fit the panel, lists are lists, and lines indented by four
  spaces (formulas, truth tables) keep their columns. Error messages and the Library's hints
  show their backticks as code too. The parser is our own (`lab/src/prose.rs`), with no new
  dependency. It leaves mathematics alone: `2*a*b` and `a_k` stay as typed.

## 2026-12-17

### Added

- **Saving and deleting examples of one's own in the lab.** "Save…" in the toolbar saves the
  program in the editor under a name. Saved examples are listed under "Saved" at the end of the
  examples menu, each with a Delete button. Saving over a name and deleting both ask first. Each
  is a `.qsim` file in the lab's folder in the user's application data, so it survives closing
  the lab and opens in any editor (`lab/src/saved.rs`). Names are held to what every system
  accepts as a file name, and kept apart from the built-in examples' names.
- **A program's description: lines starting with `##`.** The Experiment panel used to show the
  whole opening comment, often a long derivation, which made it hard to see what the experiment
  is. Now it shows the `##` lines first, in larger text: what the program is about and what to
  expect. The opening comment is folded under them as "How it works". The language reads `##`
  lines as comments, so nothing compiled changes. Every example, and the circuit the Shor panel
  writes, now opens with two such lines.

### Changed

- **The lab's Shor panel shows only with Shor's programs.** It was drawn under the outcomes of
  every program, which made the results of the others harder to read. It now appears when the
  Shor example is loaded, stays for the circuits it writes, and goes when another example is
  loaded; the lab starts without it.

## 2026-12-14

### Added

- **A `logic` module: classical logic, made reversible.** A classical AND forgets its inputs,
  and a quantum gate cannot forget. So each gate keeps `a` and `b` and flips a third qubit by the
  answer, `t ← t ⊕ f(a, b)`. The gates:
  - `and`, a Toffoli;
  - `or` and `nor`, by De Morgan's law, `NOT (a OR b) = NOT a AND NOT b`, which spends one-qubit
    flips in place of CNOTs;
  - `xor`, two CNOTs;
  - `nand` and `xnor`, one more flip of `t`;
  - `not(q[])`, which flips a whole register;
  - `and_bits`, `or_bits`, `xor_bits`, bit by bit on registers.

  `ripple_sub` now flips `b` with `not`.
- **Comparing two registers** (`arithmetic.less`, `arithmetic.equal`). `a < b` is the carry out of
  `NOT a + b`: the `maj` steps of the ripple adder work it out, a CNOT copies it into `t`, and the
  new `unmaj` steps take the carries away again (uncomputation). `equal` is two comparisons,
  since exactly one of `<`, `>` and `=` holds. `14n + 1` and `28n + 2` two-qubit gates.
- **Multiplying two registers** (`arithmetic.mul`): `p ← p + a·b mod 2^len(p)`, shift-and-add.
  For each bit `a[i]`, `b·2^i` is added in phases, controlled by `a[i]` (the new
  `c_phi_add_at`). The product goes into a new register because multiplying in place by an even
  number cannot be undone. `3n³ + 9n² − 2n` two-qubit gates for `n`-bit numbers.
- **Dividing two registers** (`arithmetic.divide`): `r ← r mod d` and `q ← ⌊r/d⌋`, by restoring
  long division. Each quotient bit, from the top, always subtracts `d·2^i` (the new
  `phi_sub_at`), reads the sign from the top qubit of `r` into `q[i]`, and adds `d·2^i` back if
  it went below zero. The sign that decided is the quotient bit, so nothing is left to clean up.
- **Four lab examples:** "Multiplying" (3 × 2 or 3), "Dividing" (6 or 7 by 3), "Logic gates" (a
  whole truth table in one run) and "Comparing numbers" (every 2-bit `a` against 2).
  - On the lab's chip they read 0.15, 0.10, 0.73 and 0.31.
  - The multiplier comes out at less than half the carry adder's 0.35, although gate errors alone
    would put them close (`0.99⁵⁶ = 0.57` against `0.99⁴² = 0.66`). Its number is held in phases,
    which dephasing and the ZZ coupling turn. Measured with `qsim`, the loss splits between ZZ
    coupling, relaxation and gate errors in roughly equal shares.

## 2026-12-13

### Added

- **Adding and subtracting one register to another**, in the `arithmetic` module. Before, only a
  constant could be added to a register; now both numbers can be in qubits, and in superposition.
  There are two ways, each derived in its comments:
  - `add(a[], b[])` and `sub(a[], b[])` work in phases. `a = Σ a_k·2^k`, so adding it to `b`,
    held in its Fourier form, is one controlled turn of `π/2^(j−k)` from each bit `k` of `a` onto
    each qubit `j ≥ k` of `b`; the remaining turns are whole turns, which do nothing. No helper
    qubit; `(3n² − n)/2` two-qubit gates.
  - `ripple_add(a[], b[], c)` and `ripple_sub` are the school method with carries, made
    reversible. On the way up, `maj` keeps each column's carry in `a`'s own qubit. On the way
    down, `uma` writes the sum bit and puts `a` back, so every carry is unmade and only one helper
    is needed. Subtraction goes through the complement: flip `b`, add, flip again. `14n`
    two-qubit gates, every one a whole flip.
  - The Fourier adder is the smaller of the two up to 9 bits. On a noisy chip with every pair of
    qubits linked, it also read the right sum more often, from 3 to 6 bits
    (`src/lang/library/README.md`).
- **Two adder examples in the lab**, which draw the two adders:
  - **"Adding with carries"** (`adder_carries.qsim`) declares its qubits column by column and
    calls `maj` and `uma` one column at a time. The diagram therefore shows the carry stepping
    up the columns and back down.
  - **"Adding in phases"** (`adder_phases.qsim`) shows `qft`, the six controlled turns, and
    `iqft`.

  Both add 3 to a superposition of 4 and 5, giving 7 or 0. On the lab's chip, the right pair
  reads 0.35 with carries (42 two-qubit gates) and 0.68 in phases (12).
- **The lab's Experiment panel**, above the outcomes, chosen by the owner. It shows two things:
  - **The program's opening comment**, which says what the program does, its inputs and what to
    expect.
  - **After a run, each outcome read as one whole number per bit register**, beside its
    probability: `sum = 7, seen = 4` instead of `111001`. Bit `[k]` of a register is worth `2^k`,
    while the raw bits print lowest first, the reverse of how binary is usually written, so they
    were easy to misread.

  Each outcome row carries this reading (`numbers`, from `registers` in `lab.rs`).
- **`set(q[], n)`, writing a number into a register** (`arithmetic`), asked for by the owner, so
  a program writes `b.set(3)` instead of flipping each qubit by hand.
  - Bit `k` of `n` is `(n % 2^(k+1) − n % 2^k)/2^k`.
  - The language has no `if`, so a loop from 0 up to that bit flips the qubit once or not at all.
    Only the X gates `n` needs are written, so a qubit that stays at 0 costs nothing on a device.
  - A negative `n` is written as its two's complement, because `%` is never negative.
  - "Adding in phases" now writes its inputs with it.
- **Each bit register in a colour of its own in the lab**, asked for by the owner, so the bits of
  `sum` can be told from those of `seen` in a row such as `1110010`. The colours appear in four
  places:
  - the diagram's bit wires;
  - the list of bit names;
  - every outcome's bits;
  - the outcomes read as numbers.

  `REGISTER_COLORS_RGB` holds six hues; `register_of_each_bit` assigns them.
- **A subtraction example in the lab, "Subtracting"** (`subtract.qsim`). It computes `3 − 4` and
  `3 − 5` in one run, giving 7 and 6, which are −1 and −2 in 3-bit arithmetic. It is drawn as the
  complement trick: X on `b`, the adder, then X again. The library already had `sub` and
  `ripple_sub`; this shows how they work.
  - On the chip it reads 0.41, against the carry adder's 0.35 with the same 42 two-qubit gates.
    With T1 made very long, both are near 0.5, so the gap comes from energy decay: different
    qubits sit at 1 in the two runs.

## 2026-12-12

### Added

- **Device files** (`src/lang/device_file.rs`, `lang::read_device`), so a run picks its hardware
  without recompiling. The format, chosen by the owner, is blocks like programs (`.qdev`):
  `qubit 0..3 { t1 100us; t2 80us; readout 2%, 4% }`, `gate cnot { time 300ns; error 1% published }`,
  `link 0, 1 { zz 50kHz }`. It is read by the program lexer and the program arithmetic, with
  every error at its line and column. A qubit may state a temperature and frequency instead of a
  population, and a link an exchange coupling instead of `zz`, so a frequency plan works out what
  `Device::from_physics` does. A published gate error is converted so relaxation is not counted
  twice. Quantities carry their dimension as powers of the second and the kelvin, so frequencies
  and temperatures join the times of programs: multiplying adds the powers, adding needs them
  equal (`1/10kHz` is a time, `1us + 5GHz` an error). Every frequency is in hertz and turned into
  radians per second once, where the model needs it. A setting left out is the ideal value.
- **`qsim`, the command-line runner** (`cli/`, a new crate in the workspace, package
  `quantum-run`): `qsim program.qsim --device chip.qdev --engine exact|trajectories|gpu --shots N
  --seed S --expect "Z(a)*Z(b)"`. It prints the outcomes, likeliest first, with each bit under its
  declared name, and the expectations, each with its standard error when sampled (`√(p̂(1 − p̂)/N)`
  for a probability, derived in `run.rs`). A crate of its own because it offers the GPU engine.
  The command line is read by hand, with no new dependency. An example device file,
  `cli/devices/three_qubit_chip.qdev`, comes with it.
- **An experiment that takes every engine to its limits** (`qsim experiment ghz`,
  `cli/src/experiment.rs`): a GHZ state of `n` qubits left to dephase, from 2 qubits to the
  largest each engine holds, against the prediction `⟨X⊗…⊗X⟩ = e^(−n·t/T2)`, derived: a GHZ
  state's coherence is one corner of its density matrix, and every qubit's dephasing multiplies
  it. Also derived and tested: a GHZ state is blind to `ZZ` coupling, which a product state on the
  same device feels. Each size's program and device are written as text and read by the language
  and the device-file reader, so the whole path runs at every size. Each engine is timed per
  trajectory, and each estimate is printed with its distance from the prediction in standard
  errors. Measured on this machine: see `cli/README.md`, How far it goes.

### Changed

- The parser shares its arithmetic rule (`sum`) with device files, and the compiler its table of
  time units. `lang` now also uses `noise` and `physics`, both below it, for the devices it
  builds (`CONTRIBUTING.md`, Layers).
- `CONTRIBUTING.md`: the checks and the layers name the runner; tests needing a GPU are in
  `quantum-gpu` and `quantum-run`.

## 2026-12-11

### Added

- **The trajectory engine on the GPU** (`gpu/`, a new crate in the workspace, with `wgpu`; the
  owner chose a crate of its own so the library keeps its three dependencies). `GpuTrajectories`
  implements `Engine`: the CPU engine's algorithm and random draws, with every pass over the state
  in a compute shader (`kernels.wgsl`). Sums are cut the same way every time and finished in `f64`,
  so a run depends only on its seed; amplitudes are `f32` (WGSL has no `f64`), and every
  measurement and noise step renormalises, so rounding does not build up (derived in
  `kernels.rs`). It agrees with the exact engine within five standard errors and makes the CPU
  engine's draws exactly from the same seed. On an RTX 4070 SUPER it takes 124 ms per trajectory
  at 24 qubits against the CPU's 1.5 s, and reaches 27 qubits, the most one storage buffer holds
  there. Its tests need a GPU, so they are ignored by default and run with `--ignored`.
- **A device from physics** (`physics/coupling.rs`, `Device::from_physics`). A link's `ZZ`
  coupling `ζ` is worked out from the two qubits' frequencies, anharmonicities and exchange
  coupling by second-order perturbation theory, `ζ = 2g²(α_A + α_B)/((Δ + α_A)(Δ − α_B))`,
  derived step by step: it comes entirely through each qubit's second excited level, so it
  vanishes for evenly spaced levels. Tested against the exact levels of the same Hamiltonian, the
  error shrinking as `g²`. Each qubit's thermal population comes from its frequency and
  temperature. `T1`, `T2`, readout and reset still come from measurement.
- **A skipped conditioned instruction leaves its qubits idle** (`noise/model.rs`). Before, its
  reserved slot counted them busy whether it ran or not, so a skipped gate's qubits missed their
  coupling to idle neighbours, and a skipped measurement's or reset's qubit did not relax. Now
  the idle case is compiled under the condition's negation, split into cases of which exactly one
  holds (`Condition::otherwise`), so the engines need nothing new. One case stays as before, and
  is stated as the fourth simplification: a bit overwritten while the instruction that read it
  still runs.
- **The average fidelity of a channel, and the Pauli twirl** (`noise/fidelity.rs`), the first
  research-driven items. `F̄ = (Σ|Tr Kₖ|² + d)/(d(d + 1))`, derived from the fourth moments of a
  uniformly random state using only its symmetries, and checked against an average over 20 000
  random states. The Pauli twirl of any channel, derived, keeps `F̄` but turns a coherent error
  into a stochastic one: the same small rotation repeated `N` times loses fidelity as `N²`, its
  twirl as `N`, a ratio of about `N` (Tang et al., arXiv:2612.17296, found coherent errors failing
  a code up to four times as often). `Channel::then` composes two channels.
- **A published gate error no longer has to count relaxation twice** (`GateSpec::from_published`,
  `Relaxation::average_infidelity`). A randomized-benchmarking figure already includes the
  relaxation during the gate, which the model adds separately. Relaxation's share has a closed
  form, `(1 − e^(−t/T1))/6 + (1 − e^(−t/T2))/3` (the thermal population drops out), and how it
  combines with depolarizing noise is derived exactly, so the conversion makes a compiled gate's
  total error equal the published figure, and refuses a figure below relaxation's share (Saad,
  arXiv:2612.15947, found calibration-based simulators over-predicting hardware fidelity).

### Changed

- **A faster CPU kernel** (`engine/kernel.rs`, `engine/state.rs`). The local state of the qubits
  a measurement or noise step acts on, the sum a trajectory spends most time in, is written
  separately for one and for two qubits, adding only the entries it needs; a noise step's apply
  and renormalisation are one pass instead of two; and a measurement's collapse runs through the
  parallel kernel instead of a single-threaded loop. Per trajectory, `measure_speed` went from
  10 ms to 8 ms at 16 qubits, 89 to 43 ms at 20, and 2.47 to 1.52 s at 24.
- **The simulator's plan, rebuilt from that day's research.** The open simulator work now follows
  recent arXiv papers that bear on it: calibration-based noise against real hardware (and not
  counting relaxation twice in a published gate error), coherent errors against their Pauli
  twirl, noise with memory (Brownian dephasing, echo against Ramsey `T2`), two qubits sharing a
  reservoir, leakage, and biased and correlated gate noise. The owner chose to replace the
  simulator's list with these, then asked for four of the replaced items to be built first (the
  four above).
- `CONTRIBUTING.md`: the GPU engine's dependency, its ignored tests, its place above the library,
  and its error type for opening a GPU.

### Removed

- **Dropped from the simulator's plan** (nothing here was built):
  - a decision time for feedback (`circuit/timing.rs`);
  - relaxation during gates, interleaved with the gate's Hamiltonian, and coupling during gates
    (the first two simplifications of `noise/model.rs`);
  - reading measured qubits from the exact engine's final state instead of splitting histories;
  - merging back-to-back idle relaxations, which make a chain of `n` CNOTs compile to about `n²`
    ops.

## 2026-12-01

### Added

- **A library of gates, and `use` to import them** (`src/lang/library/`, `library.rs`), in the
  syntax the owner chose: `use fourier.qft, controlled.toffoli`. It was asked for because the same
  gates had been copied between programs: `ccphase` in two, `toffoli` in two. The modules, each
  gate derived in its comments:
  - `controlled`: `ccphase`, `cccphase`, `toffoli`, `cswap`;
  - `fourier`: `qft`, `iqft`;
  - `arithmetic`: `phi_add`, `c_phi_add`, `cc_phi_add`, `cc_add_mod`, `c_mult_mod`.

  Only the gates named come in. The gates they call come along hidden, because each gate now
  carries its **scope**, the gates callable where it was defined, and its body is written out
  with it. A program's own `qft` cannot break `c_mult_mod`. Modules are built in, compiled into
  the binary; files of the owner's own come later, with the command-line runner. The lab's
  toolbar gains a Library menu showing each module, read only, so the derivations stay readable.
  Tested in `tst/lang/library_tests.rs`, which also takes over the tests of these gates from the
  lab.

- **Shor's algorithm for any N below 128.** Multiplying by 7 mod 15 was a trick of bit rotations.
  A general N needs real arithmetic, now built as custom gates (first in `lab/src/shor_gates.qsim`,
  then moved the same day into the library's `arithmetic`, `fourier` and `controlled` modules),
  each derived in its comments:
  - numbers held as phases (`qft`, `iqft`), so adding a constant is one phase per qubit with no
    carries (`phi_add`, controlled by one or two qubits);
  - adding mod N (`cc_add_mod`), with a sign bit and a helper qubit put back to 0;
  - multiplying mod N (`c_mult_mod`), which takes the input back out with `A⁻¹`, so no garbage
    is left to hide the period.

  `shor::program` writes the whole circuit for a chosen N and a. Phase estimation is read one bit
  at a time, on one counting qubit reused with feedback, so N = 21 takes 13 qubits instead of 22.
  The classical constants of each round, `a^(2^p) mod N` and its inverse (`mod_inverse`, extended
  Euclid), are worked out first. A "Write Shor's circuit" button in the Shor panel loads it and
  selects the trajectory engine with 50 shots (`SHOR_RUN_SHOTS`). Measured with 20 ideal shots
  each, it factored 21, 33, 35, 55, 63, 85 and 91, with 70–90% of shots giving the factors.
  `SHOR_MAX_WORK_BITS` = 7, because every 8-bit N passes the language's expansion limit. Tested
  piece by piece:
  - the one-qubit readout exactly against phase estimation's distribution;
  - the adder on every input, exactly;
  - the multiplier on every `y`;
  - 15 landing only on its four peaks;
  - 21 against the distribution for period 6 (`#[ignore]`d: 20 s in release).
- **Grover's search** (`grover.qsim`, "Grover: search among 16"): one marked item among 16 in
  three queries. It is derived as two reflections making a turn by `2θ`, on a phase controlled by
  three qubits (`use controlled.cccphase`). Tested against `sin²((2k + 1)θ)` for 0 to 6
  steps. On the chip it finds the item about 15% of the time against 96% ideal: 102 two-qubit
  gates are too deep for today's error rates, which the example explains.
- **The remainder operator `%`** in the language, chosen by the owner: `a % b` on whole numbers,
  binding like `*` and `/`. It is never negative (`-1 % 5 = 4`), as "mod" means. A gate can then
  work out `(A * 2^k) % N` itself.
- **CI:** `.github/workflows/rust.yml` runs the five checks on every pull request into `main` and
  every push to it, as in `rust-sim-project`.

### Changed

- **Working practice** (`CONTRIBUTING.md`, section 4), as the owner asked: work goes on a branch,
  never on `main`, and reaches `main` through a pull request merged in GitHub's UI once the CI job
  `checks` passes. It replaces "never commit or push; not yet a repository", since the folder is
  now a GitHub repository. The steps from branch to merge are written out there, with the rule
  on `main` as set up on GitHub: the `merge-prevention` ruleset (no deletion, no force push, a
  pull request with one approval), with the owner on its bypass list.

### Fixed

- **The lab's Shor panel now shows the factors.** They were always computed (every outcome
  of 2, 4 or 6 gives `3 × 5`, ideal or noisy, on either engine), but the results scrolled
  only up and down. On a narrow window the table's last column, the factors, was cut off,
  and the line under the table gave only a probability. Now:
  - the results scroll sideways too;
  - the answer (`15 = 3 × 5`) stands above the table, from the new `shor::factorisations`,
    tested by `the_answer_lists_each_factorisation_found_once`.

## 2026-11-29

### Added

- **Classical feedback.** A gate, measurement or reset can run only if classical bits read given
  values. Teleportation, active reset and error correction need it, and the language's `when`
  compiles to it.
  - `circuit::Condition`: terms `bit = value` that must all hold.
  - `Instruction::When` and `Circuit::when`. A conditioned `wait` or `sync`, or a `when` inside a
    `when`, is rejected with the new `Error::CannotCondition`.
  - `Op::When`: a conditioned instruction compiles to its ops, noise included, each under the
    condition.
  - The time layout makes a conditioned instruction wait for the measurement it reads, and keeps
    each classical bit's reads and writes in circuit order across qubits (derived in
    `circuit/timing.rs`).
  - With a device, a conditioned instruction's slot is reserved whether or not it runs. Its qubits
    relax through the slot either way, and the skipped case's coupling to idle neighbours is left
    out (a fourth simplification, stated in `noise/model.rs`).
- **The language**, `src/lang/`, in the wire-centred syntax the owner chose. It has qubit and bit
  declarations with registers, chained calls on a wire, `=>` for measurement, `when` and `when !`
  blocks that nest, and numbers with units (`200ns`, `90deg`, `2pi`). It comes in three parts:
  - a lexer;
  - a recursive-descent parser, its grammar written out in `lang/mod.rs`;
  - a compiler into `Circuit`, which checks times against angles (dimensional analysis).

  Every error is the new `Error::Program`, with a line and column. `lang::compile` returns the
  circuit, the names of its qubits and bits, and the source line of each instruction, so a viewer
  can label wires.
- **The quantum lab** (`lab/`), a desktop app in a new workspace with the library. It edits a
  program, draws its circuit as it is typed, and runs it.
  - **Running:** ideal, or on a typical superconducting chip, with the exact engine or
    trajectories.
  - **Results:** the outcomes are bars with their standard errors.
  - **Examples:** six example programs, each checked by a test against the result its comments
    promise.
  - **Why a crate of its own:** the library keeps its general-tools-only dependencies, and only
    the app brings a window (`eframe` 0.37). It is a default member of the workspace, so the five
    checks in the root cover it, and it adds 21 tests (54 with the step view, Shor and custom
    gates).

  The owner chose to keep the lab here, after a first version as a page of `rust-sim-project`'s
  menu tied the two repositories together through a path dependency. That version was removed the
  same day, and `rust-sim-project` is back to its committed state.
- **The lab's step view.** Click a column of the circuit (or use ◀ ▶) to see the register before
  and after that step, side by side, with what changed highlighted.
  - **What it shows:** for each qubit, P(1), its Bloch vector and its purity; the classical bits;
    and the basis states, with their phases while the register is pure. A phase gate shows in ⟨X⟩
    ⟨Y⟩, and entanglement shows as a purity below 1. A checkbox writes each qubit's P(1) on its
    wire between the columns.
  - **How the states are worked out:** each is the exact density matrix of the instructions in
    the columns before it, on the chosen device, computed on a thread of their own for programs of
    up to 8 qubits (`lab/src/steps.rs`). The doc comments derive why that partial circuit is the
    state after those steps, the Bloch vector and purity, and how a pure state's amplitudes are
    read off its density matrix.
  - **Tests:** 14 new ones, each checking a closed form: H, Z and S on the Bloch vector, a Bell
    pair's mixed halves, a measurement removing the phase, teleportation, and decay on the chip.
    Two were shown to bite (`lab/tst/README.md`).
- **Shor's algorithm in the lab**, after the owner's notebook (Qiskit, `N = 247`, `a = 5`), done
  as the algorithm requires.
  - **The circuit:** `shor15.qsim` factors 15 with `a = 7` on 7 qubits. It uses phase estimation
    of multiplication by 7 mod 15, derived as bit rotations and a NOT, built from controlled swaps
    and a Toffoli made of controlled phases, then the inverse Fourier transform. Ideally it gives
    `m = 0, 2, 4, 6`, a quarter each.
  - **The post-processing:** `lab/src/shor.rs`, shown in a panel under the outcomes. It reads
    each outcome by continued fractions to the period, then by gcd to `3 × 5`, and says how often
    one run factors N.
  - **Why not the notebook's case:** its modular-multiplication gate ignores `a` and `N`. It is
    the N = 15 rotation trick applied to 8 qubits, so its peaks are not the period of `5ˣ mod 247`
    (36). Its post-processing then tries each measured value itself as the period, and found
    `13 × 19` by trial. A real circuit for 247 needs about 24 qubits and modular arithmetic that
    the language cannot yet write compactly (no loops or user gates).
  - **Tests:** 12 new ones. They check the peaks, the Toffoli, the controlled swap and both
    controlled multiplications on every input, the number theory against hand-worked cases, and
    that the period comes from the measurement rather than a classical search. Three
    post-processing breaks were shown to bite.
- **Custom gates in the language**, in the form the owner chose: `gate toffoli(x, y, t) { … }`,
  then `c.toffoli(a, b)`, with the first parameter as the subject, as for `cnot`.
  - **What a body may hold:** gates only, built-in or defined above. A product of unitaries is
    unitary, so a call is a gate and can go inside `when`. Measurements, resets, waits, syncs and
    `when` stay outside gates (derived in `lang/compiler.rs`).
  - **Parameters:** qubits or angles, each kind read from how the body uses it, so `gate crx(c,
    t, theta)` takes `c.crx(t, pi/3)`.
  - **How a call compiles:** the body is written out with the call's qubits and angles in place,
    so the engines and noise model need nothing new. Its instructions carry the call's line.
    `Compiled::gate_calls` (a new `GateCall`) records which instructions each call became.
  - **Checks:** a definition is checked where it is written (unknown names, a parameter used both
    ways or never, non-gates, a gate using itself or one defined below it) and a call where it is
    made (argument kinds and count, the same qubit given twice). `gate` is now a reserved word.
  - **Tests:** 8 new ones (2 in the parser, 6 in the compiler). Three breaks shown to bite.
- **The lab draws a custom gate's call as one box** across its qubits, with each wire marked by
  its parameter. The step view treats it as one step: before and after the whole gate. Each
  `Item` now says which instructions it stands for (`Item::instructions`), and
  `Diagram::of(&Compiled)` lays out a compiled program with its calls.
- **"Hide comments" in the lab's editor** shows the program without its comments, read only.
  A comment-only line is dropped and runs of blank lines become one.
- **`shor15.qsim` rewritten with custom gates:** `toffoli`, `cswap`, `times7_mod15`,
  `times4_mod15` and `inverse_qft3`, each from the ones above it. The program itself is now ten
  lines and the circuit is the same, instruction for instruction. Its tests now run the gates
  defined in the example itself instead of copies of their text. The lab has 53 tests, 6 of them
  new (the custom box, the Shor layout, one step over a gate, the description, hiding comments,
  the Shor boxes' sizes). Two breaks were shown to bite; the comment test needed one more case
  first.
- **Loops, register parameters and powers in the language**, in the forms the owner chose:
  - **Loops:** `for i in 0..n { … }`, a half-open range, written out once per value like a gate.
    Indexes are now expressions (`q[i + 1]`), worked out when compiled and checked to be whole
    and inside the register.
  - **Register parameters:** `gate qft(q[])` takes a register of any size, with `len(q)` its
    size. A gate whose first parameter is a register takes the subject whole (`c.inverse_qft`)
    instead of spreading over it. A gate's body may now hold loops, still gates only.
  - **Powers:** `^`, binding tightest and joining from the right (`2^3^2 = 2^9`, `-2^2 = -4`),
    plain numbers only.
  - **A limit on writing out:** `MAX_EXPANSION_STEPS` (100 000 instructions and loop turns, in the
    new `lang/constants.rs`), so a mistyped bound or gates that double give an error at once
    instead of freezing the lab.
  - **Errors inside a call** (an index past the register a call passed in) are now reported at
    the call, naming the body's line.
  - `for`, `in` and `len` are reserved words. A gate parameter's kind is now called a number
    rather than an angle, since it can also be a loop's bound.
  - **Tests:** 11 new in the library (lexer 1, parser 4, compiler 6), among them the inverse
    Fourier transform written with loops, decoding every phase ramp on 1 to 4 qubits. Three
    breaks shown to bite.
- **`shor15.qsim` rewritten again with these:** `times7_mod15(c, w[])` and `times4_mod15(c, w[])`
  take the work register whole and loop over it, and `inverse_qft(q[])` works for any size,
  replacing `inverse_qft3`. The measured peaks are unchanged. One new lab test runs the example's
  `inverse_qft` on 1 to 4 qubits (54 lab tests).
- **Tests:** 130, from 83, plus the two doc tests. They cover:
  - teleportation with classical corrections;
  - active reset failing with probability `(f₀ + f₁)/2`, from a derived closed form;
  - a conditioned measurement;
  - a skipped gate still relaxing for its slot;
  - trajectories against exact with every kind of conditioned op on a noisy device;
  - the time layout of bits;
  - the language end to end, with every error's place.

  Each key test was shown to bite (`tst/engine/README.md`, `tst/lang/README.md`).

### Changed

- **The exact engine keys histories by the recorded bits**, readout error included at each
  measurement (derived in `engine/exact.rs`), instead of by the true outcomes with readout applied
  at the end. A conditioned op reads what the controller received, so the engine has to track it.
  Without feedback the two give the same distribution, and every earlier test still passes.
- **Two measurements into one bit on different qubits now keep circuit order** in time, so the bit
  holds the later one. Before, the one that started later in time won, whatever the circuit said.

### Docs

- `notes.md`: syntax, parser, compiler and classical feedback marked done; concepts 12 (classical
  feedback), 13 (a language), 14 (a qubit's Bloch vector and purity) and 15 (Shor) added; new
  items for feedback latency, for the exact engine's histories under final measurements, and for
  merging idle relaxation (both found while running the simulator on 2026-11-29).
- `CONTRIBUTING.md`: the layer list now names `lang`, above `circuit`, and the lab app above the
  library. The dependency rule allows a window and UI toolkit for the lab alone. The checks are
  noted to cover the whole workspace.
- READMEs updated for `lang/`, conditions, feedback and the tests.
- **Program files end in `.qsim`.** The examples were first named `.qs`, which is the extension
  of Q#, Microsoft's quantum language. Editors with Q# support then read them as Q# and
  flagged every `#` comment, so they were renamed the same day.
- **The local notes are kept out of the published files, and hold only what is open** (the
  owner's rules, in `.claude/CLAUDE.md`). `notes.md` is the owner's local tracking file, so
  `README.md`, `CONTRIBUTING.md` and the directory READMEs no longer mention it; what is not built
  yet is named in plain words instead. In the notes, a finished item is removed in the same
  change that finishes it, and recorded here instead; items are named, not numbered, so a
  reference stays true as others leave. The finished parser, compiler, classical-feedback and
  loop items were removed; their open parts (feedback latency, coupling while a gate is skipped)
  became items of their own, and new items were added for Markdown in comments and Shor beyond
  15.
- `CLAUDE.md` moved to `.claude/CLAUDE.md`, with a `README.md` there, so instructions for Claude
  Code can grow in their own directory (the owner's request). Its imports now point up a level
  (`@../CONTRIBUTING.md`, `@../notes.md`); both files stay at the root, where people read them.

## 2026-11-28

### Added

- **The project**, phase 1 of a quantum programming language: a quantum computer simulated on
  this machine, noise included, built from the physics up. No existing quantum software was used
  as a source, convention or reference. Every formula is derived in the doc comment of the code
  that uses it, from the Schrödinger equation, the Born rule, the Lindblad master equation and the
  canonical distribution, and only those laws' original papers are cited.
  - **Circuits:** our own gate set, with rotations derived as Schrödinger evolution; checked
    circuits; layout in time.
  - **Noise:**
    - relaxation (`T1`, `T2`, thermal population) solved from the master equation, including why
      `T2 ≤ 2·T1`;
    - depolarizing noise, with its expansion into Paulis derived;
    - Pauli and unitary errors, and `Z⊗Z` coupling from its Hamiltonian;
    - readout error and its inverse;
    - a device model that turns measured numbers and gate durations into noise during gates and
      idle time.
  - **Engines:** an exact density-matrix engine (up to 12 qubits), the reference, and a trajectory
    engine (up to 30 qubits) that gives the same result from the same seed on any number of
    threads.
  - **Tests:** 83, checked against our own derivations, against the master equation integrated
    numerically, and the trajectory engine against the exact one. The key comparisons were shown
    to fail when the code was broken on purpose.

### Docs

- **The code of conduct** (`CONTRIBUTING.md`): every rule of the project with its reason, so the
  work can be picked up at any time. Its first rule: build from the ground up, from direct physics
  and mathematics, and explain each new idea as it is introduced, because the owner is learning by
  building. `CLAUDE.md` includes it, so every Claude Code session here starts from it.
- **Notes** (`notes.md`): the project's background, the concepts so far in learning order with the
  test that demonstrates each, and the next items, with the decisions that are the owner's marked.
