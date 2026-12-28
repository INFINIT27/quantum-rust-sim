//! Every tunable value of the lab: the superconducting preset's numbers, a run's defaults, and the
//! window's sizes.
//!
//! Per `CONTRIBUTING.md` (section 3) each says why it has its value, what uses it, and what breaks
//! if it changes, and its name carries its unit (`_S`, `_HZ`, `_K`, `_RAD_S`, `_PX`). The chip's
//! numbers are typical of today's superconducting qubits rather than of any one chip.
/// Energy-relaxation time `T1` of every qubit of the superconducting preset.
///
/// **Why this value.** 100 µs is typical of a good transmon today: long enough that a circuit of a
/// few microseconds loses a few percent to decay, which is what makes noise visible but not
/// overwhelming in the lab's examples.
///
/// **Used by.** [`crate::device::DevicePreset::device`].
///
/// **If you change it.** Shorter makes every result noisier. It must stay positive, and
/// [`SC_T2_S`] must stay at most twice it, or the device is rejected (`T2 ≤ 2·T1` is derived
/// in `quantum-sim`'s `noise/relaxation.rs`).
pub const SC_T1_S: f64 = 100e-6;

/// Phase-coherence time `T2` of every qubit of the superconducting preset.
///
/// **Why this value.** 80 µs, a little under `T1`, as measured on transmons, where dephasing adds
/// to the decay.
///
/// **Used by.** [`crate::device::DevicePreset::device`].
///
/// **If you change it.** At most `2 · SC_T1_S`; shorter makes the Ramsey example lose its
/// contrast sooner.
pub const SC_T2_S: f64 = 80e-6;

/// The qubits' transition frequency, for their thermal population.
///
/// **Why this value.** 5 GHz, the middle of the usual transmon range.
///
/// **Used by.** [`crate::device::DevicePreset::device`], with
/// [`SC_TEMPERATURE_K`], through `quantum_sim::physics::excited_population`.
///
/// **If you change it.** Lower frequencies are excited more often at the same temperature.
pub const SC_FREQUENCY_HZ: f64 = 5e9;

/// The chip's temperature, for the qubits' thermal population.
///
/// **Why this value.** 50 mK, a dilution refrigerator's working temperature: it leaves a 5 GHz
/// qubit excited about one time in 10⁵.
///
/// **Used by.** [`crate::device::DevicePreset::device`].
///
/// **If you change it.** Warmer qubits relax towards a larger excited population, so a waiting
/// qubit reads 1 more often.
pub const SC_TEMPERATURE_K: f64 = 0.050;

/// Duration of every one-qubit gate on the superconducting preset.
///
/// **Why this value.** 30 ns, a typical microwave pulse.
///
/// **Used by.** [`crate::device::DevicePreset::device`].
///
/// **If you change it.** Longer gates leave more time for decay during a circuit.
pub const SC_ONE_QUBIT_GATE_S: f64 = 30e-9;

/// Infidelity (average error) of every one-qubit gate on the superconducting preset.
///
/// **Why this value.** One error in a thousand, typical of calibrated one-qubit gates.
///
/// **Used by.** [`crate::device::DevicePreset::device`], which turns it into
/// depolarizing noise.
///
/// **If you change it.** Must stay within `[0, 1]`; larger values blur every outcome.
pub const SC_ONE_QUBIT_INFIDELITY: f64 = 1e-3;

/// Duration of every two-qubit gate on the superconducting preset.
///
/// **Why this value.** 300 ns, typical of a cross-resonance or tunable-coupler gate, ten times a
/// one-qubit gate.
///
/// **Used by.** [`crate::device::DevicePreset::device`].
///
/// **If you change it.** Longer gates leave the other qubits idling, and decaying, for longer.
pub const SC_TWO_QUBIT_GATE_S: f64 = 300e-9;

/// Infidelity of every two-qubit gate on the superconducting preset.
///
/// **Why this value.** One error in a hundred, typical of two-qubit gates, which are the noisiest
/// operation on a chip.
///
/// **Used by.** [`crate::device::DevicePreset::device`].
///
/// **If you change it.** Must stay within `[0, 1]`; it dominates the error of entangling
/// circuits such as the GHZ example.
pub const SC_TWO_QUBIT_INFIDELITY: f64 = 1e-2;

/// Probability of reading a qubit that is truly 0 as 1.
///
/// **Why this value.** 2%, typical of a dispersive readout.
///
/// **Used by.** [`crate::device::DevicePreset::device`].
///
/// **If you change it.** Must stay within `[0, 1]`. Feedback reads the recorded bit, so this also
/// sets how often the active-reset example fails.
pub const SC_READ_FLIP_FROM_0: f64 = 0.02;

/// Probability of reading a qubit that is truly 1 as 0.
///
/// **Why this value.** 4%: twice the other way round, because an excited qubit can decay while it
/// is being read.
///
/// **Used by.** [`crate::device::DevicePreset::device`].
///
/// **If you change it.** Must stay within `[0, 1]`.
pub const SC_READ_FLIP_FROM_1: f64 = 0.04;

/// Probability that a reset leaves the qubit in 1 instead of 0.
///
/// **Why this value.** Half a percent, typical of an active reset.
///
/// **Used by.** [`crate::device::DevicePreset::device`].
///
/// **If you change it.** Must stay within `[0, 1]`.
pub const SC_RESET_ERROR: f64 = 0.005;

/// Duration of a measurement on the superconducting preset.
///
/// **Why this value.** 1 µs, a typical readout pulse. Feedback waits for it, so it is also the
/// delay before a `when` block can act.
///
/// **Used by.** [`crate::device::DevicePreset::device`].
///
/// **If you change it.** Longer readouts leave every other qubit idling for longer.
pub const SC_MEASURE_S: f64 = 1e-6;

/// Duration of a reset on the superconducting preset.
///
/// **Why this value.** 1 µs, the same as a readout, since an active reset is a readout and a
/// conditional flip.
///
/// **Used by.** [`crate::device::DevicePreset::device`].
///
/// **If you change it.** As for [`SC_MEASURE_S`].
pub const SC_RESET_S: f64 = 1e-6;

/// Strength of the always-on `Z⊗Z` coupling between neighbouring qubits (`q` and `q + 1`), as an
/// angular frequency.
///
/// **Why this value.** 2π·50 kHz, a typical residual coupling: over a microsecond of idling it
/// turns a neighbour's phase by a visible fraction of a radian.
///
/// **Used by.** [`crate::device::DevicePreset::device`]. Qubits further apart are linked
/// with no coupling, so any two qubits can share a gate.
///
/// **If you change it.** Zero turns the crosstalk off; larger values make idle neighbours dephase
/// each other faster.
pub const SC_NEIGHBOUR_ZZ_RAD_S: f64 = 2.0 * std::f64::consts::PI * 50e3;

/// Shots a trajectory run takes when the lab opens.
///
/// **Why this value.** 2 000 shots give a standard error of about one percent on each outcome, and
/// run in well under a second for the examples.
///
/// **Used by.** [`crate::lab::Lab::new`].
///
/// **If you change it.** The standard error falls as one over its square root, and the run time
/// grows in proportion.
pub const DEFAULT_SHOTS: usize = 2_000;

/// The most shots the lab's slider offers.
///
/// **Why this value.** 100 000 shots give a standard error of about 0.15% while staying within a
/// minute for small circuits.
///
/// **Used by.** the shots slider in `crate::app`, and [`crate::lab::Lab::set_shots`],
/// which clamps to it.
///
/// **If you change it.** Larger values allow longer runs, which hold the result until they end.
pub const MAX_SHOTS: usize = 100_000;

/// The seed every trajectory run starts from.
///
/// **Why this value.** Any fixed number works: a fixed seed makes the same program give the same
/// histogram every time it is run, so a change in the result comes from a change in the program.
///
/// **Used by.** [`crate::lab::run_program`].
///
/// **If you change it.** Trajectory results move within their standard errors.
pub const TRAJECTORY_SEED: u64 = 2026;

/// The largest denominator a gate's angle is written with as a fraction of π in the diagram.
///
/// **Why this value.** 8 covers `π/2`, `π/3`, `π/4` (the `T` gate) and their multiples, which is
/// what programs are written with. Other angles are shown in radians.
///
/// **Used by.** [`crate::diagram::angle_label`].
///
/// **If you change it.** Larger values write more angles as fractions, with longer labels that
/// widen the diagram's columns.
pub const ANGLE_LABEL_MAX_DENOMINATOR: i64 = 8;

/// The most outcomes the results list shows; the rest are counted.
///
/// **Why this value.** Sixteen rows fit the lab window, and cover every outcome of a four-bit
/// program. A program with more bits shows its sixteen most likely outcomes.
///
/// **Used by.** [`crate::lab::report`].
///
/// **If you change it.** More rows need a taller window. The count of hidden outcomes is always
/// shown, so nothing disappears silently.
pub const MAX_OUTCOME_ROWS: usize = 16;

/// The quantum lab window's width when it opens.
///
/// **Why this value.** Room for the editor beside a ten-column circuit and its results, inside a
/// 1280-pixel-wide screen.
///
/// **Used by.** [`crate::app`].
///
/// **If you change it.** The window is resizable; this is only where it starts.
pub const WINDOW_WIDTH_PX: f32 = 1180.0;

/// The quantum lab window's height when it opens.
///
/// **Why this value.** The editor's rows, plus the diagram and sixteen result rows, inside a
/// 720-pixel-high screen.
///
/// **Used by.** [`crate::app`].
///
/// **If you change it.** As for [`WINDOW_WIDTH_PX`].
pub const WINDOW_HEIGHT_PX: f32 = 680.0;

/// The width of the program editor.
///
/// **Why this value.** About sixty characters of monospace text, enough for a statement and its
/// comment.
///
/// **Used by.** [`crate::app`].
///
/// **If you change it.** Wider leaves less room for the diagram.
pub const EDITOR_WIDTH_PX: f32 = 420.0;

/// How many lines of program the editor shows before it scrolls.
///
/// **Why this value.** Every example fits whole.
///
/// **Used by.** [`crate::app`].
///
/// **If you change it.** More rows need a taller window.
pub const EDITOR_ROWS: usize = 26;

/// The tallest the circuit diagram gets before it scrolls.
///
/// **Why this value.** Seven wires at [`WIRE_SPACING_PX`], leaving the rest of the
/// window to the results.
///
/// **Used by.** [`crate::app`].
///
/// **If you change it.** Taller shows more wires at once and fewer result rows.
pub const DIAGRAM_MAX_HEIGHT_PX: f32 = 300.0;

/// The height a library module's window opens at (its width is [`EDITOR_WIDTH_PX`], as wide as
/// the editor, since it shows the same kind of text).
///
/// **Why this value.** About thirty lines of monospace text, enough to read a gate and its
/// derivation without scrolling, and shorter than the window ([`WINDOW_HEIGHT_PX`]).
///
/// **Used by.** [`crate::app`].
///
/// **If you change it.** Only the window's opening size changes; it can be resized.
pub const LIBRARY_WINDOW_HEIGHT_PX: f32 = 500.0;

/// The vertical distance between two wires of the diagram.
///
/// **Why this value.** A gate box plus a clear gap, so boxes on neighbouring wires never touch.
///
/// **Used by.** [`crate::app`].
///
/// **If you change it.** Keep it above [`BOX_HEIGHT_PX`].
pub const WIRE_SPACING_PX: f32 = 40.0;

/// The width of the wire labels at the left of the diagram.
///
/// **Why this value.** Fits a register element's name such as `q[12]` and a little space.
///
/// **Used by.** [`crate::app`].
///
/// **If you change it.** Longer names would overlap the first column.
pub const LABEL_WIDTH_PX: f32 = 64.0;

/// The narrowest a column of the diagram gets.
///
/// **Why this value.** A one-letter gate box with room on each side.
///
/// **Used by.** [`crate::app::column_centres`]; a column with a longer label is widened to
/// fit it.
///
/// **If you change it.** Narrower packs the circuit tighter.
pub const COLUMN_MIN_PX: f32 = 40.0;

/// The space between two columns' boxes.
///
/// **Why this value.** Enough that adjacent boxes read as separate steps.
///
/// **Used by.** [`crate::app::column_centres`].
///
/// **If you change it.** Only the spacing changes.
pub const COLUMN_GAP_PX: f32 = 12.0;

/// The height of a gate box.
///
/// **Why this value.** One line of [`FONT_PX`] text with padding.
///
/// **Used by.** [`crate::app`].
///
/// **If you change it.** Keep it below [`WIRE_SPACING_PX`].
pub const BOX_HEIGHT_PX: f32 = 26.0;

/// The space between a box's label and its sides.
///
/// **Why this value.** Keeps the text off the border.
///
/// **Used by.** [`crate::app`].
///
/// **If you change it.** Only the boxes' width changes.
pub const BOX_PADDING_PX: f32 = 8.0;

/// The space between the experiment's description and its outcomes read as numbers, and between
/// the paragraphs of a comment.
///
/// **Why this value.** About half a line of [`FONT_PX`] text: enough to set the table apart from
/// the description above it without a separator line, which would split one panel into two, and
/// to show where a paragraph ends.
///
/// **Used by.** [`crate::app`] (the Experiment panel).
///
/// **If you change it.** Only those gaps change.
pub const SECTION_GAP_PX: f32 = 8.0;

/// The colours bit registers are painted in, as red, green and blue from 0 to 255: the first
/// register declared takes the first, and so on, starting again after the last.
///
/// **Why these values.** Six hues far apart on the colour wheel (blue, amber, green, pink,
/// violet, teal), each of middle lightness, so each reads on both the dark and the light theme
/// and no two are confused. Six registers are more than a program usually measures.
///
/// **Used by.** [`crate::app`]: the bit wires' labels in the diagram, the bits of each outcome,
/// the list of bit names above them, and the outcomes read as numbers.
///
/// **If you change it.** Keep every colour readable on both themes and the hues apart; a seventh
/// register shares the first one's colour.
pub const REGISTER_COLORS_RGB: [[u8; 3]; 6] = [
    [59, 130, 246],
    [217, 140, 20],
    [22, 163, 74],
    [219, 39, 119],
    [139, 92, 246],
    [13, 148, 136],
];

/// The size of the diagram's text.
///
/// **Why this value.** egui's usual body size, so the diagram reads like the rest of the window.
///
/// **Used by.** [`crate::app`].
///
/// **If you change it.** Columns widen with it, since they are sized to their labels.
pub const FONT_PX: f32 = 14.0;

/// The size of a program's description (its `##` lines) at the top of the Experiment panel.
///
/// **Why this value.** A step above [`FONT_PX`], so the few lines saying what the experiment is
/// about stand out from the longer explanation folded under them and from the tables below.
///
/// **Used by.** [`crate::app`] (the Experiment panel).
///
/// **If you change it.** Only the description's size changes; much larger and a long line wraps
/// often in a narrow window.
pub const ABOUT_FONT_PX: f32 = 16.0;

/// The radius of a control dot.
///
/// **Why this value.** Clearly visible on a one-pixel wire without crowding the wire.
///
/// **Used by.** [`crate::app`]; a condition's dot on a bit wire is drawn the same size.
///
/// **If you change it.** Only the dots change.
pub const DOT_RADIUS_PX: f32 = 4.5;

/// The radius of the `⊕` drawn on a `CNOT`'s target.
///
/// **Why this value.** A little over a third of [`BOX_HEIGHT_PX`], the usual size of the
/// mark beside a gate box.
///
/// **Used by.** [`crate::app`].
///
/// **If you change it.** Keep it under half of [`WIRE_SPACING_PX`].
pub const TARGET_RADIUS_PX: f32 = 10.0;

/// Half the gap between the two lines of a classical wire.
///
/// **Why this value.** Two lines three pixels apart read as one double line, the usual mark of a
/// classical bit.
///
/// **Used by.** [`crate::app`].
///
/// **If you change it.** Zero draws classical wires like quantum ones.
pub const CLASSICAL_HALF_GAP_PX: f32 = 1.5;

/// The width of an outcome's probability bar.
///
/// **Why this value.** Wide enough to tell 0.47 from 0.50 by eye.
///
/// **Used by.** [`crate::app`].
///
/// **If you change it.** Only the bars change.
pub const BAR_WIDTH_PX: f32 = 320.0;

/// The corner radius of a gate box.
///
/// **Why this value.** Slightly rounded, matching egui's buttons, so a box does not read as a
/// text field.
///
/// **Used by.** [`crate::app`].
///
/// **If you change it.** Zero gives square boxes.
pub const BOX_ROUNDING_PX: f32 = 3.0;

/// The length of a dash in a sync's barrier.
///
/// **Why this value.** Short dashes read as a barrier and not as a wire or a joining line.
///
/// **Used by.** [`crate::app`].
///
/// **If you change it.** Only the barrier's look changes.
pub const BARRIER_DASH_PX: f32 = 4.0;

/// The gap between two dashes of a sync's barrier.
///
/// **Why this value.** A little shorter than a dash, so the barrier stays visible.
///
/// **Used by.** [`crate::app`].
///
/// **If you change it.** Only the barrier's look changes.
pub const BARRIER_GAP_PX: f32 = 3.0;

/// Half the size of the `×` drawn at each end of a `SWAP`.
///
/// **Why this value.** A cross a little wider than a control dot, so the two are not confused.
///
/// **Used by.** [`crate::app`].
///
/// **If you change it.** Keep it under half of [`WIRE_SPACING_PX`].
pub const CROSS_HALF_PX: f32 = 7.0;

/// The width of the diagram's lines: wires, joining lines, box borders.
///
/// **Why this value.** One logical pixel, the width of egui's own separators, so the diagram is
/// crisp at any scale factor.
///
/// **Used by.** [`crate::app`].
///
/// **If you change it.** Thicker lines make the double classical wires merge unless
/// [`CLASSICAL_HALF_GAP_PX`] grows too.
pub const LINE_WIDTH_PX: f32 = 1.0;

/// How often the window checks for a finished run while one is going.
///
/// **Why this value.** egui repaints only on input, so a running lab asks to be repainted at this
/// interval. 50 ms shows a result within a twentieth of a second, which feels instant, and costs
/// nothing between runs.
///
/// **Used by.** [`crate::app::LabApp`].
///
/// **If you change it.** Shorter repaints more often while a run goes on; longer delays the
/// result's appearance by up to this much.
pub const RUN_POLL_INTERVAL_S: f64 = 0.05;

/// The most qubits the step view follows.
///
/// **Why this value.** A snapshot is an exact density matrix, `4ⁿ` entries, and the view works out
/// one per column. At 8 qubits that is 65 536 entries per snapshot, a few milliseconds each, so the
/// view keeps up with typing. Measurements multiply the matrices the exact engine keeps, so larger
/// registers would stall or be refused.
///
/// **Used by.** [`crate::lab::Lab`], which says so instead of working out larger programs.
///
/// **If you change it.** Each extra qubit makes every snapshot four times as costly.
pub const STEP_VIEW_MAX_QUBITS: usize = 8;

/// The most basis states a snapshot lists; the rest are counted.
///
/// **Why this value.** Eight rows cover every basis state of three qubits, and the most likely of
/// larger registers, while the before and after columns stay a screen tall.
///
/// **Used by.** [`crate::steps::view`].
///
/// **If you change it.** More rows make the step panel taller. The count of hidden states is
/// always shown.
pub const STEP_BASIS_ROWS: usize = 8;

/// How close to 1 a purity must be for the state to count as pure, and below which a basis
/// state's probability counts as zero.
///
/// **Why this value.** A pure state's purity comes out as 1 up to rounding, about `1e-15` after a
/// few dozen operations. `1e-9` is far above that, and far below the purity of any state that
/// noise or a measurement has touched.
///
/// **Used by.** [`crate::steps::view`]: amplitudes and phases are shown only for a pure state.
///
/// **If you change it.** Too small and rounding hides the phases of pure states; too large and a
/// slightly mixed state is shown with amplitudes it does not have.
pub const PURITY_TOLERANCE: f64 = 1e-9;

/// How much a number must change across a step to be highlighted.
///
/// **Why this value.** The step panel shows four decimals, so anything above rounding is a real
/// change. `1e-9` marks what a step did and ignores floating-point noise.
///
/// **Used by.** [`crate::app`].
///
/// **If you change it.** Larger values highlight only big changes; small decay on a device would
/// go unmarked.
pub const CHANGE_TOLERANCE: f64 = 1e-9;

/// How strongly the selected column is shaded, as a fraction of the selection colour.
///
/// **Why this value.** Light enough that the gates in the column stay readable on top of it.
///
/// **Used by.** [`crate::app`].
///
/// **If you change it.** 0 hides the selection; 1 makes it as strong as selected text.
pub const SELECTION_OPACITY: f32 = 0.35;

/// The size of the probabilities written on the wires between columns.
///
/// **Why this value.** Smaller than the gate labels, so the numbers read as notes on the wires and
/// not as gates.
///
/// **Used by.** [`crate::app`].
///
/// **If you change it.** Larger numbers can collide with neighbouring boxes in narrow columns.
pub const WIRE_NOTE_FONT_PX: f32 = 10.0;

/// The width of a qubit's P(1) bar in the step panel.
///
/// **Why this value.** Wide enough to see a change of a few percent, narrow enough that the before
/// and after columns fit side by side.
///
/// **Used by.** [`crate::app`].
///
/// **If you change it.** Only the bars change.
pub const STEP_BAR_WIDTH_PX: f32 = 90.0;

/// The most multiples of a convergent's denominator tried as the period in Shor's algorithm.
///
/// **Why this value.** The denominator is `r / g` with `g = gcd(s, r)`, and `g` is small for most
/// outcomes. Trying the denominator and up to four of its multiples recovers `r` for every `g` up
/// to 4, while staying far from a classical search of every exponent, which would find the period
/// without the quantum part.
///
/// **Used by.** [`crate::shor::period_from_outcome`].
///
/// **If you change it.** Larger values recover `r` from more outcomes but do more of the work
/// classically; 1 trusts the denominator alone.
pub const SHOR_MAX_MULTIPLE: u64 = 4;

/// The number to factor that the Shor panel starts with.
///
/// **Why this value.** 15 is what the example program `shor15.qsim` factors.
///
/// **Used by.** [`crate::app::LabApp`].
///
/// **If you change it.** Only the panel's starting value changes; it is editable in the window.
pub const SHOR_DEFAULT_N: u64 = 15;

/// The base `a` the Shor panel starts with.
///
/// **Why this value.** 7, the base `shor15.qsim` uses.
///
/// **Used by.** [`crate::app::LabApp`].
///
/// **If you change it.** As for [`SHOR_DEFAULT_N`].
pub const SHOR_DEFAULT_A: u64 = 7;

/// The most bits the number to factor may have when the lab writes Shor's circuit for it.
///
/// **Why this value.** The circuit grows as about `n³` for `n` bits: `2n` rounds, each with `2n`
/// additions mod `N`, each with four Fourier transforms of `n + 1` qubits. Measured on
/// 2026-12-01, `N = 91` (7 bits, 17 qubits) writes out 50 477 instructions, and every 8-bit `N`
/// tried (143, 221) passes the language's limit of 100 000 instructions and loop turns
/// (`quantum_sim::lang::constants::MAX_EXPANSION_STEPS`). So 7 bits, `N < 128`, is the largest
/// size that compiles. It is also about the slowest that is pleasant to run: 2.5 s per ideal
/// trajectory for `N = 91` in a release build.
///
/// **Used by.** [`crate::shor::program`].
///
/// **If you change it.** Above 7, the program it writes fails to compile, with the expansion
/// limit's error, unless that limit is raised too. Below, fewer numbers can be factored.
pub const SHOR_MAX_WORK_BITS: usize = 7;

/// The shots the lab selects when it writes Shor's circuit for a chosen `N`.
///
/// **Why this value.** Each shot factors `N` with probability around 0.7 to 0.9 (measured on
/// 2026-12-01 for `N` from 21 to 91), so a handful would do. 50 shots show the peaks well
/// enough to read, and take about 10 s for `N = 21` (0.2 s per shot), 50 s for 15-qubit `N`
/// (33 to 63) and two minutes for `N = 91`, in a release build.
///
/// **Used by.** [`crate::app`].
///
/// **If you change it.** A run's time grows in proportion. The slider still sets any count
/// afterwards.
pub const SHOR_RUN_SHOTS: usize = 50;

/// The lab's folder inside the user's application data, where its saved examples are kept
/// (`crate::saved::default_dir`).
///
/// **Why this value.** The binary's own name, so the folder is easy to find and to tell apart
/// from other applications'.
///
/// **Used by.** [`crate::saved::default_dir`].
///
/// **If you change it.** Examples saved under the old name are no longer listed; they stay on
/// disk, in the old folder.
pub const SAVED_APP_DIR: &str = "quantum-lab";

/// The folder, inside [`SAVED_APP_DIR`], holding the saved examples, one `.qsim` file each.
///
/// **Why this value.** It says what is in it, and leaves room beside it for other kinds of
/// saved work later (device files, say).
///
/// **Used by.** [`crate::saved::default_dir`].
///
/// **If you change it.** As for [`SAVED_APP_DIR`].
pub const SAVED_EXAMPLES_DIR: &str = "examples";

/// The most characters a saved example's name may have.
///
/// **Why this value.** Long enough for a descriptive name ("Grover with two marked items on the
/// chip" is 41), short enough to fit the examples menu and to stay far below every system's
/// limit on a file name (255) and, on Windows, on a whole path (260).
///
/// **Used by.** [`crate::saved::check_name`].
///
/// **If you change it.** A longer name widens the menu; past about 200 a save can fail on
/// Windows, where the folder's own path counts towards the 260.
pub const SAVED_NAME_MAX_CHARS: usize = 60;

/// The most qubits a sum may take in the calculator.
///
/// **Why this value.** Each qubit doubles a trajectory's state and so its time. Measured on
/// 2026-12-23 in a release build, 100 ideal shots take 1.2 s for `13 × 7` (16 qubits), 9 s for
/// `200 / 9` (18 qubits) and 17 s for `29 × 23` (20 qubits), and the chip's noise adds operations
/// on top. 18 qubits keeps a run under about half a minute on the chip, and still takes sums of
/// 8-bit numbers, products of a 4-bit by a 5-bit number, and an 8-bit number divided by any
/// smaller one.
///
/// **Used by.** [`crate::calculator::parse`].
///
/// **If you change it.** Larger sums are allowed, and each qubit more doubles their time.
pub const CALCULATOR_MAX_QUBITS: usize = 18;

/// The shots the calculator runs.
///
/// **Why this value.** On the ideal device one shot would do, since every shot reads the same
/// answer; on the chip, 100 shots give the share of right answers to within about 0.05 (its
/// standard error is at most `√(0.25/100)`), enough to tell a circuit that usually works from one
/// that usually fails.
///
/// **Used by.** [`crate::app`] (the Calculator window).
///
/// **If you change it.** A run's time grows in proportion; the slider still sets any count
/// afterwards.
pub const CALCULATOR_SHOTS: usize = 100;

/// The most answers the Calculator window lists after a run on the chip.
///
/// **Why this value.** The right answer and the few wrong ones that noise makes most often fit
/// without scrolling; the rest are counted, never dropped silently.
///
/// **Used by.** [`crate::app`] (the Calculator window).
///
/// **If you change it.** Only the length of that list changes.
pub const CALCULATOR_ANSWER_ROWS: usize = 8;

/// The radius of a qubit in the map of the chip a program was fitted to.
///
/// **Why this value.** Room for its label, `Q12`, at the window's font size.
///
/// **Used by.** [`crate::app`], drawing the chip under the fitted circuit.
///
/// **If you change it.** Keep it under half of [`CHIP_QUBIT_SPACING_PX`], or neighbours touch.
pub const CHIP_QUBIT_RADIUS_PX: f32 = 16.0;

/// The distance between neighbouring qubits' centres in the map of the chip.
///
/// **Why this value.** Wide enough for a register element's name (`q[12]`) above and below each
/// qubit, so a line of 12 fits the window without scrolling.
///
/// **Used by.** [`crate::app`].
///
/// **If you change it.** Smaller crowds the names; larger makes long lines scroll sooner.
pub const CHIP_QUBIT_SPACING_PX: f32 = 72.0;

/// The qubits the design window asks for when it opens.
///
/// **Why this value.** A heavy hexagon of 12 is two chains with a bridge between them, the
/// smallest that shows the shape's loop of twelve; every shape of 12 draws in the window at once.
///
/// **Used by.** [`crate::chip_design::ChipSettings::default`].
///
/// **If you change it.** Only the chip shown when the window opens changes.
pub const CHIP_DESIGN_DEFAULT_QUBITS: usize = 12;

/// The most qubits the design window's slider offers.
///
/// **Why this value.** The library's largest state is 30 qubits, and a grid of 30 is the largest a
/// program could run on; 40 also shows a heavy hexagon of three chains, and a plan of 40 takes a
/// fraction of a second, quick enough to follow a slider.
///
/// **Used by.** [`crate::app`], the design window's qubit slider.
///
/// **If you change it.** Larger grids take longer to plan as the slider moves.
pub const CHIP_DESIGN_MAX_QUBITS: usize = 40;

/// How far off each frequency is made, as a Gaussian's spread, when the design window opens; in
/// hertz.
///
/// **Why this value.** Fixed-frequency transmons land within a few tens of megahertz of their
/// target; 20 MHz is a middling chip, the same as the runner's `--chip` reports.
///
/// **Used by.** [`crate::chip_design::ChipSettings::default`].
///
/// **If you change it.** Only the yield first shown changes; the window's slider moves it.
pub const CHIP_DESIGN_SCATTER_HZ: f64 = 20e6;

/// How many chips are made, in simulation, for the design window's yield.
///
/// **Why this value.** A fraction from `N` samples has a standard error of at most `0.5/√N`,
/// about 0.016 at 1000, fine enough to compare designs; 1000 checks of a 40-qubit chip take a few
/// milliseconds, so the yield follows a slider.
///
/// **Used by.** [`crate::chip_design::design_view`].
///
/// **If you change it.** More is steadier and slower to follow a slider.
pub const CHIP_DESIGN_YIELD_SAMPLES: usize = 1000;

/// The seed of the chips made for the design window's yield.
///
/// **Why this value.** Any fixed seed: the same design always shows the same yield, so a change
/// in it comes from the design, not from the draws.
///
/// **Used by.** [`crate::chip_design::design_view`].
///
/// **If you change it.** Each yield moves by about its standard error.
pub const CHIP_DESIGN_YIELD_SEED: u64 = 2026;

/// The ranges of the design window's sliders: the band's edges (hertz), the anharmonicity
/// (hertz), the couplers' exchange rate (hertz), the `ZZ` budget (hertz) and the scatter
/// (hertz), each as `[lowest, highest]`.
///
/// **Why these values.** Each spans what transmon chips are designed with and somewhat past it,
/// so moving a slider to an end shows what goes wrong there (a narrow band with no room, a
/// coupling so strong that no plan meets the budget), without values that leave the physics the
/// plan rests on (an anharmonicity near zero, where the qubit is no longer two levels apart from
/// the rest).
///
/// **Used by.** [`crate::app`], the design window.
///
/// **If you change it.** Only the sliders' reach changes.
pub const CHIP_DESIGN_BAND_RANGE_HZ: [f64; 2] = [4.0e9, 6.0e9];
/// See [`CHIP_DESIGN_BAND_RANGE_HZ`].
pub const CHIP_DESIGN_ANHARMONICITY_RANGE_HZ: [f64; 2] = [-500e6, -100e6];
/// See [`CHIP_DESIGN_BAND_RANGE_HZ`].
pub const CHIP_DESIGN_EXCHANGE_RANGE_HZ: [f64; 2] = [0.5e6, 5e6];
/// See [`CHIP_DESIGN_BAND_RANGE_HZ`].
pub const CHIP_DESIGN_ZZ_BUDGET_RANGE_HZ: [f64; 2] = [10e3, 300e3];
/// See [`CHIP_DESIGN_BAND_RANGE_HZ`].
pub const CHIP_DESIGN_SCATTER_RANGE_HZ: [f64; 2] = [0.0, 80e6];

/// The distance between neighbouring qubits' centres in the design window's drawing.
///
/// **Why this value.** Room between two qubits for the coupler's `ZZ` label, and below each for
/// its frequency, without either reaching the next row of a grid.
///
/// **Used by.** [`crate::app`], the design window.
///
/// **If you change it.** Smaller crowds the labels; larger makes big chips scroll.
pub const CHIP_DESIGN_SPACING_PX: f32 = 96.0;

/// The radius of a qubit in the design window's drawing.
///
/// **Why this value.** Room for `Q39` inside it at the window's font size.
///
/// **Used by.** [`crate::app`], the design window.
///
/// **If you change it.** Keep it well under half of [`CHIP_DESIGN_SPACING_PX`].
pub const CHIP_DESIGN_QUBIT_RADIUS_PX: f32 = 18.0;
