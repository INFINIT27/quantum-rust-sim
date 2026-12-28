//! The window: a toolbar, the program editor on the left, and on the right the circuit drawn as it
//! is typed and the outcomes of the last run.
//!
//! The model (the program, its compilation, the run on its own thread, the diagram's layout) is in
//! [`crate::lab`] and [`crate::diagram`] and tested there. This module only paints it, with egui,
//! an immediate-mode toolkit: every frame, `LabApp`'s `ui` describes the whole window again
//! from the current state, and egui works out what changed.
//!
//! # How the diagram is drawn
//!
//! Each wire is a horizontal line: single for a qubit, double for a classical bit. Each column is
//! as wide as its widest glyph, so a long label (`Ry(2π/3)`, `wait 200 ns`) widens its own column
//! only ([`column_centres`]). Joining lines are drawn first, and boxes on top with an opaque fill,
//! so a line passes behind a box instead of through its label. A condition is a double line from
//! its bit's wire to the glyph, with a filled dot on the bit for "reads 1" and a hollow one for
//! "reads 0". A custom gate is a tall box from its highest wire to its lowest, its name in the
//! middle and each of its qubits' parameter names at the left edge, on that qubit's wire.
//!
//! # The chip design window
//!
//! The Chip design window draws a chip as a layout tool draws a silicon design: each qubit where it
//! sits, shaded from blue at the bottom of the frequency band to orange at the top, its frequency
//! under it; each coupler a line labelled with its `ZZ` shift. The pair whose gap sets the margin
//! is marked; on a chip as made, every collision is drawn in red where it happens (a coupler, or a
//! dashed line between two qubits that collide through a neighbour). The model is in
//! [`crate::chip_design`].
//!
//! # Hiding comments
//!
//! The editor can show the program without its comments ([`without_comments`]), to read the code
//! alone. That view is read only: the program is still the text with its comments, and an edit
//! made where the comments cannot be seen would have no place to go back to.

use std::time::Duration;

use eframe::egui;
use quantum_sim::lang::library;

use crate::calculator::{parse, Calculation};
use crate::chip_design::{design_view, made_chip, shade, ChipSettings, DesignView};
use crate::constants::{
    ABOUT_FONT_PX, BARRIER_DASH_PX, BARRIER_GAP_PX, BAR_WIDTH_PX, BOX_HEIGHT_PX, BOX_PADDING_PX,
    BOX_ROUNDING_PX, CHANGE_TOLERANCE, CLASSICAL_HALF_GAP_PX, COLUMN_GAP_PX, COLUMN_MIN_PX,
    CROSS_HALF_PX, DIAGRAM_MAX_HEIGHT_PX, DOT_RADIUS_PX, EDITOR_ROWS, EDITOR_WIDTH_PX, FONT_PX,
    LABEL_WIDTH_PX, LIBRARY_WINDOW_HEIGHT_PX, LINE_WIDTH_PX, MAX_SHOTS, REGISTER_COLORS_RGB,
    RUN_POLL_INTERVAL_S, SECTION_GAP_PX, SELECTION_OPACITY, STEP_BAR_WIDTH_PX, TARGET_RADIUS_PX,
    WIRE_NOTE_FONT_PX, WIRE_SPACING_PX,
};
use crate::constants::{CALCULATOR_ANSWER_ROWS, CALCULATOR_SHOTS, SC_TWO_QUBIT_INFIDELITY};
use crate::constants::{
    CHIP_DESIGN_ANHARMONICITY_RANGE_HZ, CHIP_DESIGN_BAND_RANGE_HZ, CHIP_DESIGN_EXCHANGE_RANGE_HZ,
    CHIP_DESIGN_MAX_QUBITS, CHIP_DESIGN_QUBIT_RADIUS_PX, CHIP_DESIGN_SCATTER_RANGE_HZ,
    CHIP_DESIGN_SPACING_PX, CHIP_DESIGN_ZZ_BUDGET_RANGE_HZ,
};
use crate::constants::{CHIP_QUBIT_RADIUS_PX, CHIP_QUBIT_SPACING_PX};
use crate::constants::{SHOR_DEFAULT_A, SHOR_DEFAULT_N, SHOR_MAX_WORK_BITS, SHOR_RUN_SHOTS};
use crate::device::DevicePreset;
use crate::diagram::{angle_label, Diagram, Glyph, Item, Mark};
use crate::examples::Example;
use crate::fitting::Fit;
use crate::lab::{register_of_each_bit, EngineChoice, Lab, OutcomeRow, Report};
use crate::prose::{blocks, spans, Block, Span};
use crate::saved::{check_name, Shelf};
use crate::shor::{bits, check_inputs, factorisations, program, readings};
use crate::steps::Snapshot;
use quantum_sim::chip::{Check, Collision, Layout, Levels, Shape};

/// The centre of each column, from the left edge of the diagram, and the diagram's total width:
/// the wire labels take `label_width`, then each column takes its width (at least `min_width`)
/// plus `gap`.
pub fn column_centres(
    widths: &[f32],
    label_width: f32,
    min_width: f32,
    gap: f32,
) -> (Vec<f32>, f32) {
    let mut x = label_width;
    let centres = widths
        .iter()
        .map(|&w| {
            let w = w.max(min_width);
            let centre = x + gap / 2.0 + w / 2.0;
            x += w + gap;
            centre
        })
        .collect();
    (centres, x)
}

/// The boundaries between columns, from the left edge of the diagram: `widths.len() + 1` of them,
/// laid out as in [`column_centres`]. Boundary `k` is where snapshot `k` sits (`crate::steps`):
/// after column `k − 1`, before column `k`.
pub fn column_edges(widths: &[f32], label_width: f32, min_width: f32, gap: f32) -> Vec<f32> {
    let mut edges = vec![label_width];
    for &w in widths {
        let last = edges[edges.len() - 1];
        edges.push(last + w.max(min_width) + gap);
    }
    edges
}

/// The column under `x`, given the boundaries from [`column_edges`]; `None` outside every column.
pub fn column_at(x: f32, edges: &[f32]) -> Option<usize> {
    edges
        .windows(2)
        .position(|pair| pair[0] <= x && x < pair[1])
}

/// One line saying what a column does: each instruction in it, joined by commas, such as
/// `H on a, when m0: X on c`.
pub fn step_description(diagram: &Diagram, column: usize) -> String {
    let wire = |w: usize| diagram.wires.get(w).map_or("?", String::as_str);
    let parts: Vec<String> = diagram
        .items
        .iter()
        .filter(|item| item.column == column)
        .map(|item| {
            let action = match &item.glyph {
                Glyph::Box { wire: w, label } => format!("{label} on {}", wire(*w)),
                Glyph::Pair { first, second } => {
                    let (a, b) = (wire(first.0), wire(second.0));
                    match (&first.1, &second.1) {
                        (Mark::Dot, Mark::Target) => format!("CNOT {a} → {b}"),
                        (Mark::Dot, Mark::Dot) => format!("CZ {a}, {b}"),
                        (Mark::Cross, Mark::Cross) => format!("SWAP {a}, {b}"),
                        (Mark::Dot, Mark::Labelled(label)) => {
                            format!("controlled {label} {a} → {b}")
                        }
                        _ => format!("two-qubit gate on {a}, {b}"),
                    }
                }
                Glyph::Measure { qubit, bit } => {
                    format!("measure {} → {}", wire(*qubit), wire(*bit))
                }
                Glyph::Barrier { wires } => {
                    let names: Vec<&str> = wires.iter().map(|&w| wire(w)).collect();
                    format!("sync {}", names.join(", "))
                }
                Glyph::Custom { label, wires } => {
                    let names: Vec<&str> = wires.iter().map(|(w, _)| wire(*w)).collect();
                    format!("{label} on {}", names.join(", "))
                }
            };
            if item.condition.is_empty() {
                action
            } else {
                let terms: Vec<String> = item
                    .condition
                    .iter()
                    .map(|&(bit, value)| {
                        if value {
                            wire(bit).to_string()
                        } else {
                            format!("!{}", wire(bit))
                        }
                    })
                    .collect();
                format!("when {}: {action}", terms.join(" and "))
            }
        })
        .collect();
    parts.join(", ")
}

/// The text of a description line: the line without its leading `#`s and the one space after
/// them, if it is a line of `min_marks` or more `#`s and nothing before them but spaces.
fn marked(line: &str, min_marks: usize) -> Option<&str> {
    let trimmed = line.trim_start();
    let text = trimmed.trim_start_matches('#');
    let marks = trimmed.len() - text.len();
    (marks >= min_marks).then(|| text.strip_prefix(' ').unwrap_or(text).trim_end())
}

/// What the program is about, in a few lines: its lines that start with `##` (or more `#`s),
/// wherever they are, each without its `#`s and the one space after them. Lines next to each
/// other make one paragraph; a line of other text between two runs starts a new one. `None` when
/// the program has no such line.
///
/// The language takes any `#` to the end of the line as a comment, so these lines are comments
/// to it, and a program with them compiles exactly as without them: `##` marks a comment meant
/// for the reader of the Experiment panel, as `///` marks a Rust comment meant for the reader of
/// the documentation.
pub fn about(source: &str) -> Option<String> {
    let mut lines: Vec<&str> = Vec::new();
    let mut in_run = false;
    for line in source.lines() {
        match marked(line, 2) {
            Some(text) => {
                if !in_run && !lines.is_empty() {
                    lines.push("");
                }
                lines.push(text);
                in_run = true;
            }
            None => in_run = false,
        }
    }
    let text = lines.join("\n").trim().to_string();
    (!text.is_empty()).then_some(text)
}

/// The program's opening comment, which says how it works: the run of `#` lines at its top
/// (blank lines before it skipped), each without its `#` and the one space after it, so an
/// indented formula keeps its indent. The [`about`] lines (`##`) are left out, as the Experiment
/// panel shows them on their own, and they and blank lines around them may come first. `None`
/// when the program does not start with a comment.
pub fn opening_comment(source: &str) -> Option<String> {
    let lines: Vec<&str> = source
        .lines()
        .filter(|line| marked(line, 2).is_none())
        .skip_while(|line| line.trim().is_empty())
        .map_while(|line| marked(line, 1))
        .collect();
    let text = lines.join("\n").trim().to_string();
    (!text.is_empty()).then_some(text)
}

/// The program without its comments, for reading the code alone.
///
/// In the language `#` always starts a comment that runs to the end of the line (there are no
/// strings for a `#` to hide in), so each line is cut at its first `#`. A line that was only a
/// comment is dropped, so a block of explanation leaves no hole. Of the blank lines left, a run
/// becomes one, which keeps the program's paragraphs apart, and none are kept at the start or
/// the end.
pub fn without_comments(source: &str) -> String {
    let mut lines: Vec<&str> = Vec::new();
    for line in source.lines() {
        let (code, comment) = match line.find('#') {
            Some(at) => (&line[..at], true),
            None => (line, false),
        };
        let code = code.trim_end();
        if code.is_empty() && (comment || lines.last().is_none_or(|last| last.is_empty())) {
            continue;
        }
        lines.push(code);
    }
    while lines.last().is_some_and(|last| last.is_empty()) {
        lines.pop();
    }
    lines.join("\n")
}

/// How a row's probability is written: `0.4783`, or `0.4783 ± 0.0035` with a standard error.
pub fn probability_text(row: &OutcomeRow) -> String {
    if row.standard_error > 0.0 {
        format!("{:.4} ± {:.4}", row.probability, row.standard_error)
    } else {
        format!("{:.4}", row.probability)
    }
}

/// The app: the lab's state, painted every frame.
#[derive(Debug)]
pub struct LabApp {
    /// The model.
    pub lab: Lab,
    /// Whether each qubit's P(1) is written on its wire between the columns.
    pub wire_notes: bool,
    /// Whether the editor shows the program without its comments, read only.
    pub hide_comments: bool,
    /// The number Shor's post-processing factors.
    pub shor_n: u64,
    /// The base Shor's post-processing assumes the circuit used.
    pub shor_a: u64,
    /// Whether the Shor panel is drawn: from loading the Shor example until another example is
    /// loaded, so the panel stays with the circuits it writes and is gone from every other program.
    shor_shown: bool,
    /// Set when the Shor example is loaded, so its panel opens once.
    shor_reveal: bool,
    /// The library module shown in its own window, read only, if one is open.
    pub library_view: Option<&'static str>,
    /// The examples saved from the lab.
    pub shelf: Shelf,
    /// The saved example last loaded or saved, which the Save window offers as the name.
    saved_name: Option<String>,
    /// The Save window, while it is open.
    save_dialog: Option<SaveDialog>,
    /// The saved example the Delete window asks about, while it is open.
    delete_asked: Option<String>,
    /// A message about the saved examples (one that failed to load, say), shown under the
    /// toolbar until the next action on them.
    shelf_notice: Option<String>,
    /// The Calculator window's state.
    calculator: CalculatorState,
    /// The Chip design window's state.
    chip_design: ChipDesignState,
}

/// The Chip design window: whether it is open, the settings, the design they give for the
/// program's size (worked out again only when either changes), and the chip as made that is
/// shown, if one is.
#[derive(Debug, Default)]
struct ChipDesignState {
    open: bool,
    settings: ChipSettings,
    view: Option<(ChipSettings, usize, Result<DesignView, String>)>,
    made: Option<u64>,
    next_seed: u64,
}

/// The Calculator window: whether it is open, the sum being typed, why it could not be read, and
/// the last sum computed with the program written for it.
#[derive(Debug, Default)]
struct CalculatorState {
    open: bool,
    text: String,
    error: Option<String>,
    current: Option<(Calculation, String)>,
}

/// The Save window's state: the name being typed, and why the last attempt failed, if it did.
#[derive(Debug, Default)]
struct SaveDialog {
    name: String,
    error: Option<String>,
}

/// What the toolbar asks for about the saved examples, done once the toolbar is drawn.
enum ShelfAction {
    /// Load the saved example of this name into the editor.
    Load(String),
    /// Ask whether to delete the saved example of this name.
    AskDelete(String),
    /// Open the Save window.
    OpenSave,
}

impl Default for LabApp {
    fn default() -> Self {
        LabApp {
            lab: Lab::default(),
            wire_notes: false,
            hide_comments: false,
            shor_n: SHOR_DEFAULT_N,
            shor_a: SHOR_DEFAULT_A,
            shor_shown: false,
            shor_reveal: false,
            library_view: None,
            shelf: Shelf::open(),
            saved_name: None,
            save_dialog: None,
            delete_asked: None,
            shelf_notice: None,
            calculator: CalculatorState::default(),
            chip_design: ChipDesignState::default(),
        }
    }
}

impl LabApp {
    /// The app as it opens: [`LabApp::default`], and a GPU looked for in the background, so the
    /// GPU engine is offered once one is found. (`default` alone does not look, for tests.)
    pub fn new() -> Self {
        let mut app = LabApp::default();
        app.lab.find_gpu();
        app
    }
}

impl eframe::App for LabApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.lab.busy() {
            self.lab.poll();
            // egui repaints on input only; ask again soon so the result appears when it is ready.
            ctx.request_repaint_after(Duration::from_secs_f64(RUN_POLL_INTERVAL_S));
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let lab = &mut self.lab;
        let library_view = &mut self.library_view;
        let (shelf, notice) = (&self.shelf, self.shelf_notice.as_deref());
        let calculator_open = &mut self.calculator.open;
        let chip = &mut self.chip_design;
        let (loaded, action) = egui::Panel::top("toolbar")
            .show(ui, |ui| {
                toolbar(ui, lab, library_view, calculator_open, chip, shelf, notice)
            })
            .inner;
        library_window(ui.ctx(), &mut self.library_view);
        if chip_design_window(ui.ctx(), &mut self.chip_design, &self.lab) {
            self.lab
                .set_device(DevicePreset::Designed(self.chip_design.settings));
        }
        // A program running on the designed chip follows the window as its settings change.
        if let DevicePreset::Designed(settings) = self.lab.device() {
            if settings != self.chip_design.settings {
                self.lab
                    .set_device(DevicePreset::Designed(self.chip_design.settings));
            }
        }
        if let Some(example) = loaded {
            self.shor_shown = example == Example::Shor15;
            self.saved_name = None;
            self.shelf_notice = None;
        }
        if loaded == Some(Example::Shor15) {
            (self.shor_n, self.shor_a, self.shor_reveal) = (SHOR_DEFAULT_N, SHOR_DEFAULT_A, true);
        }
        self.shelf_action(action);
        self.save_window(ui.ctx());
        self.delete_window(ui.ctx());
        // The calculator writes its circuit into the editor and runs it at once, on the
        // trajectory engine: some of its circuits pass the exact engine's 12 qubits.
        if let Some(program) = calculator_window(ui.ctx(), &mut self.calculator, &self.lab) {
            self.lab.set_source(program);
            self.lab.set_engine(EngineChoice::Trajectories);
            self.lab.set_shots(CALCULATOR_SHOTS);
            self.lab.run();
            self.shor_shown = false;
            self.saved_name = None;
        }
        let lab = &mut self.lab;
        let shor_shown = self.shor_shown;
        let (shor_n, shor_a, shor_reveal) =
            (&mut self.shor_n, &mut self.shor_a, &mut self.shor_reveal);
        let hide_comments = &mut self.hide_comments;
        egui::Panel::left("editor")
            .default_size(EDITOR_WIDTH_PX)
            .resizable(true)
            .show(ui, |ui| editor(ui, lab, hide_comments));
        let wire_notes = &mut self.wire_notes;
        egui::CentralPanel::default().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Circuit").strong());
                if lab.fit().is_some() {
                    let mut show = lab.show_fitted();
                    ui.checkbox(&mut show, "as fitted to the chip")
                        .on_hover_text(
                        "The circuit that actually runs: placed on the chip, swaps added where \
                         qubits that interact are not neighbours, every gate rewritten in rz, rx \
                         and cz.",
                    );
                    lab.set_show_fitted(show);
                }
            });
            if lab.show_fitted() {
                match lab.fit() {
                    Some(Ok(fit)) => fitted_view(ui, fit),
                    Some(Err(why)) => message(ui, why, ui.visuals().error_fg_color),
                    None => {}
                }
                ui.separator();
                egui::ScrollArea::both().id_salt("results").show(ui, |ui| {
                    experiment(ui, lab);
                    ui.separator();
                    results(ui, lab);
                });
                return;
            }
            let Some(diagram) = lab.diagram() else {
                ui.weak("Write a program to see its circuit.");
                return;
            };
            // Snapshots that belong to this diagram: one per boundary between columns.
            let snapshots = match lab.steps() {
                Some(Ok(all)) if all.len() == diagram.columns + 1 => Some(all.as_slice()),
                _ => None,
            };
            let clicked = egui::ScrollArea::both()
                .id_salt("diagram")
                .max_height(DIAGRAM_MAX_HEIGHT_PX)
                .show(ui, |ui| {
                    let notes = snapshots.filter(|_| *wire_notes);
                    paint_diagram(ui, diagram, lab.selected_step(), notes)
                })
                .inner;
            ui.separator();
            let mut select = clicked.map(Some);
            let mut write_shor = None;
            // Both ways: a wide table (Shor's five columns) scrolls instead of losing its right edge.
            egui::ScrollArea::both().id_salt("results").show(ui, |ui| {
                step_controls(ui, lab, diagram, wire_notes, &mut select);
                if let Some(step) = lab.selected_step() {
                    step_panel(ui, lab, diagram, snapshots, step);
                }
                ui.separator();
                experiment(ui, lab);
                ui.separator();
                results(ui, lab);
                if shor_shown {
                    ui.separator();
                    let report = match lab.result() {
                        Some(Ok(report)) => Some(report),
                        _ => None,
                    };
                    write_shor = shor_panel(ui, report, shor_n, shor_a, shor_reveal);
                }
            });
            if let Some(step) = select {
                lab.select_step(step);
            }
            // Shor's circuit for a chosen N measures its counting qubit every round, which only the
            // trajectory engine runs at this size; a few dozen shots are plenty to factor N.
            if let Some(text) = write_shor {
                lab.set_source(text);
                lab.set_engine(EngineChoice::Trajectories);
                lab.set_shots(SHOR_RUN_SHOTS);
            }
        });
    }
}

/// The saved examples' part of the window: loading one, and the Save and Delete windows. Saving
/// and deleting each ask first (deleting cannot be undone, and saving over an example replaces
/// it), so the toolbar only opens their windows.
impl LabApp {
    /// Does what the toolbar asked for about the saved examples.
    fn shelf_action(&mut self, action: Option<ShelfAction>) {
        match action {
            None => {}
            Some(ShelfAction::Load(name)) => match self.shelf.load(&name) {
                Ok(text) => {
                    self.lab.set_source(text);
                    self.shor_shown = false;
                    self.saved_name = Some(name);
                    self.shelf_notice = None;
                }
                Err(message) => {
                    // Gone since the menu was read, perhaps: read the folder again.
                    self.shelf.refresh();
                    self.shelf_notice = Some(message);
                }
            },
            Some(ShelfAction::AskDelete(name)) => {
                self.delete_asked = Some(name);
                self.save_dialog = None;
            }
            Some(ShelfAction::OpenSave) => {
                self.save_dialog = Some(SaveDialog {
                    name: self.saved_name.clone().unwrap_or_default(),
                    error: None,
                });
                self.delete_asked = None;
            }
        }
    }

    /// The Save window: a name, checked as it is typed ([`check_name`]), and Save, which says
    /// "Replace" when an example of that name is already saved. The program saved is the editor's
    /// text, comments and all, as it is when Save is pressed.
    fn save_window(&mut self, ctx: &egui::Context) {
        let Some(dialog) = &mut self.save_dialog else {
            return;
        };
        let mut open = true;
        let mut save = false;
        let mut cancel = false;
        // Owned, as the text field below borrows the name to edit it.
        let checked = check_name(&dialog.name).map(str::to_string);
        let replaces = checked
            .as_ref()
            .ok()
            .and_then(|name| self.shelf.find(name))
            .map(|old| old.name.clone());
        egui::Window::new("Save as an example")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Name");
                    let field = ui.text_edit_singleline(&mut dialog.name);
                    if field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        save = checked.is_ok();
                    }
                });
                match (&checked, &replaces) {
                    (Err(problem), _) if !dialog.name.trim().is_empty() => {
                        ui.colored_label(ui.visuals().warn_fg_color, problem);
                    }
                    (Ok(_), Some(old)) => {
                        ui.colored_label(
                            ui.visuals().warn_fg_color,
                            format!("“{old}” is already saved: saving replaces it."),
                        );
                    }
                    _ => {}
                }
                ui.weak(
                    "Saves the program in the editor, comments and all. Lines starting with ## \
                     describe it in the Experiment panel.",
                );
                if let Some(dir) = self.shelf.dir() {
                    ui.weak(format!("Kept in {}", dir.display()));
                }
                if let Some(error) = &dialog.error {
                    ui.colored_label(ui.visuals().error_fg_color, error);
                }
                ui.horizontal(|ui| {
                    let label = if replaces.is_some() {
                        "Replace"
                    } else {
                        "Save"
                    };
                    if ui
                        .add_enabled(checked.is_ok(), egui::Button::new(label))
                        .clicked()
                    {
                        save = true;
                    }
                    if ui.button("Cancel").clicked() {
                        cancel = true;
                    }
                });
            });
        if save {
            match self.shelf.save(&dialog.name, self.lab.source()) {
                Ok(name) => {
                    self.saved_name = Some(name);
                    self.shelf_notice = None;
                    self.save_dialog = None;
                }
                Err(error) => dialog.error = Some(error),
            }
        } else if cancel || !open {
            self.save_dialog = None;
        }
    }

    /// The Delete window: asks before removing a saved example's file, which cannot be undone.
    /// The program in the editor is left as it is, so a deleted example can still be saved again.
    fn delete_window(&mut self, ctx: &egui::Context) {
        let Some(name) = self.delete_asked.clone() else {
            return;
        };
        let mut open = true;
        let mut delete = false;
        let mut cancel = false;
        let path = self.shelf.find(&name).map(|example| example.path.clone());
        egui::Window::new("Delete a saved example")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(format!("Delete the saved example “{name}”?"));
                if let Some(path) = &path {
                    ui.weak(format!("Its file is removed: {}", path.display()));
                }
                ui.weak("This cannot be undone. The program in the editor stays as it is.");
                ui.horizontal(|ui| {
                    let button = egui::Button::new(
                        egui::RichText::new("Delete").color(ui.visuals().error_fg_color),
                    );
                    if ui.add(button).clicked() {
                        delete = true;
                    }
                    if ui.button("Cancel").clicked() {
                        cancel = true;
                    }
                });
            });
        if delete {
            self.shelf_notice = self.shelf.delete(&name).err();
            if self.saved_name.as_deref() == Some(name.as_str()) {
                self.saved_name = None;
            }
            self.delete_asked = None;
        } else if cancel || !open {
            self.delete_asked = None;
        }
    }
}

/// The row of controls: examples (built in, then saved, each with Delete), Save, the library,
/// device, engine, shots, and Run, and under them `notice`, if any. Returns the built-in example
/// loaded, if one was, and what was asked of the saved examples, if anything; a library module
/// chosen goes into `library_view`.
fn toolbar(
    ui: &mut egui::Ui,
    lab: &mut Lab,
    library_view: &mut Option<&'static str>,
    calculator_open: &mut bool,
    chip: &mut ChipDesignState,
    shelf: &Shelf,
    notice: Option<&str>,
) -> (Option<Example>, Option<ShelfAction>) {
    let mut chosen = None;
    let mut action = None;
    ui.horizontal(|ui| {
        egui::ComboBox::from_id_salt("example")
            .selected_text("Load an example")
            .show_ui(ui, |ui| {
                for example in Example::ALL {
                    if ui.selectable_label(false, example.name()).clicked() {
                        chosen = Some(example);
                    }
                }
                if !shelf.examples().is_empty() {
                    ui.separator();
                    ui.weak("Saved");
                }
                for saved in shelf.examples() {
                    ui.horizontal(|ui| {
                        if ui.selectable_label(false, &saved.name).clicked() {
                            action = Some(ShelfAction::Load(saved.name.clone()));
                        }
                        if ui
                            .small_button("Delete")
                            .on_hover_text("Asks first, then removes this example's file.")
                            .clicked()
                        {
                            action = Some(ShelfAction::AskDelete(saved.name.clone()));
                        }
                    });
                }
            })
            .response
            .on_hover_text("Replaces the program in the editor.");
        let save = ui
            .add_enabled(shelf.dir().is_some(), egui::Button::new("Save…"))
            .on_hover_text("Saves the program in the editor as an example of your own.")
            .on_disabled_hover_text("No folder to save in: the system gives no home folder.");
        if save.clicked() {
            action = Some(ShelfAction::OpenSave);
        }
        let library_hint = line_job(
            ui,
            &spans(
                "The gates a program can take with `use module.gate`, with their derivations. \
                 Opens the module read only; the program is left as it is.",
            ),
            egui::TextStyle::Body.resolve(ui.style()).size,
            ui.visuals().text_color(),
        );
        egui::ComboBox::from_id_salt("library")
            .selected_text("Library")
            .show_ui(ui, |ui| {
                for (module, _) in library::MODULES {
                    if ui.selectable_label(false, module).clicked() {
                        *library_view = Some(module);
                    }
                }
            })
            .response
            .on_hover_text(library_hint);
        if ui
            .selectable_label(*calculator_open, "Calculator")
            .on_hover_text(
                "Type a sum such as 13 × 7; the lab writes a circuit that works it out, runs it, \
                 and reads the answer back.",
            )
            .clicked()
        {
            *calculator_open = !*calculator_open;
        }
        if ui
            .selectable_label(chip.open, "Chip design")
            .on_hover_text(
                "Design a chip: choose its shape and figures, see each qubit's frequency and each 
                 coupler's ZZ, how close the plan comes to a collision, and how often a chip made 
                 a little off still works. Then run programs on it.",
            )
            .clicked()
        {
            chip.open = !chip.open;
        }
        if let Some(example) = chosen {
            lab.set_source(example.source().to_string());
        }
        let mut device = lab.device();
        egui::ComboBox::from_id_salt("device")
            .selected_text(device.name())
            .show_ui(ui, |ui| {
                for preset in DevicePreset::ALL {
                    ui.selectable_value(&mut device, preset, preset.name())
                        .on_hover_text(preset.description());
                }
                let designed = DevicePreset::Designed(chip.settings);
                ui.selectable_value(&mut device, designed, designed.name())
                    .on_hover_text(designed.description());
            });
        lab.set_device(device);
        let mut engine = lab.engine();
        egui::ComboBox::from_id_salt("engine")
            .selected_text(engine.name())
            .show_ui(ui, |ui| {
                for choice in EngineChoice::ALL {
                    let hover = match (choice, lab.gpu_name()) {
                        (EngineChoice::Gpu, None) => continue,
                        (EngineChoice::Gpu, Some(name)) => {
                            format!("{} On this machine: {name}.", choice.description())
                        }
                        _ => choice.description().to_string(),
                    };
                    ui.selectable_value(&mut engine, choice, choice.name())
                        .on_hover_text(hover);
                }
            });
        lab.set_engine(engine);
        if engine.takes_shots() {
            let mut shots = lab.shots();
            ui.add(
                egui::Slider::new(&mut shots, 1..=MAX_SHOTS)
                    .logarithmic(true)
                    .text("shots"),
            );
            lab.set_shots(shots);
        }
        ui.separator();
        if ui
            .add_enabled(lab.can_run(), egui::Button::new("▶ Run"))
            .clicked()
        {
            lab.run();
        }
        if lab.running() {
            ui.add(egui::Spinner::new());
        }
    });
    for message in [notice, shelf.error()].into_iter().flatten() {
        ui.colored_label(ui.visuals().warn_fg_color, message);
    }
    (chosen, action)
}

/// The program editor and, under it, whether the program compiles. With `hide_comments`, it shows
/// the program without its comments ([`without_comments`]), read only: an edit there could not be
/// put back between comments it cannot see.
fn editor(ui: &mut egui::Ui, lab: &mut Lab, hide_comments: &mut bool) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("Program").strong());
        ui.checkbox(hide_comments, "Hide comments")
            .on_hover_text("Show the code alone. Read only until unticked.");
    });
    let mut text = lab.source().to_string();
    let stripped = without_comments(&text);
    egui::ScrollArea::vertical()
        .id_salt("editor")
        .max_height(ui.available_height() - 3.0 * WIRE_SPACING_PX)
        .show(ui, |ui| {
            // A `&str` is a text buffer egui can show but not change.
            let buffer: &mut dyn egui::TextBuffer = if *hide_comments {
                &mut stripped.as_str()
            } else {
                &mut text
            };
            ui.add(
                egui::TextEdit::multiline(buffer)
                    .code_editor()
                    .desired_rows(EDITOR_ROWS)
                    .desired_width(f32::INFINITY),
            );
        });
    lab.set_source(text);
    match lab.error() {
        Some(error) => {
            message(ui, &error.to_string(), ui.visuals().error_fg_color);
            if lab.diagram().is_some() {
                ui.weak("The circuit shows the last version that compiled.");
            }
        }
        None => {
            ui.weak("Compiles.");
        }
    }
}

/// The row that picks a step: ◀ ▶, which column, and the wire notes' switch. A new selection goes
/// into `select` (`Some(None)` to clear it), applied once the diagram is no longer borrowed.
fn step_controls(
    ui: &mut egui::Ui,
    lab: &Lab,
    diagram: &Diagram,
    wire_notes: &mut bool,
    select: &mut Option<Option<usize>>,
) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("Steps").strong());
        let columns = diagram.columns;
        let current = lab.selected_step();
        let back = current.map_or(columns > 0, |s| s > 0);
        if ui.add_enabled(back, egui::Button::new("◀")).clicked() {
            *select = Some(Some(current.map_or(columns.saturating_sub(1), |s| s - 1)));
        }
        let forward = current.map_or(columns > 0, |s| s + 1 < columns);
        if ui.add_enabled(forward, egui::Button::new("▶")).clicked() {
            *select = Some(Some(current.map_or(0, |s| s + 1)));
        }
        match current {
            Some(step) => {
                ui.label(format!(
                    "column {} of {columns}: {}",
                    step + 1,
                    step_description(diagram, step)
                ));
                if ui
                    .small_button("✕")
                    .on_hover_text("Clear the selection")
                    .clicked()
                {
                    *select = Some(None);
                }
            }
            None => {
                ui.weak("Click a column of the circuit to see the state before and after it.");
            }
        }
        ui.checkbox(wire_notes, "P(1) on the wires")
            .on_hover_text("Write each qubit's probability of reading 1 between the columns.");
        if lab.working_out_steps() {
            ui.add(egui::Spinner::new());
        }
    });
}

/// The state before and after the selected step, side by side, with what changed highlighted.
fn step_panel(
    ui: &mut egui::Ui,
    lab: &Lab,
    diagram: &Diagram,
    snapshots: Option<&[Snapshot]>,
    step: usize,
) {
    let all = match (snapshots, lab.steps()) {
        (Some(all), _) => all,
        (None, Some(Err(message))) => {
            ui.weak(message);
            return;
        }
        (None, _) => {
            ui.weak("Working out the states…");
            return;
        }
    };
    let (before, after) = (&all[step], &all[step + 1]);
    ui.weak(format!(
        "The register as the exact engine sees it, averaged over measurement outcomes, on the {}.",
        lab.device().name().to_lowercase()
    ));
    ui.columns(2, |columns| {
        snapshot_view(&mut columns[0], "Before", diagram, before, None);
        snapshot_view(&mut columns[1], "After", diagram, after, Some(before));
    });
}

/// `value`, highlighted when it differs from `previous` by more than `CHANGE_TOLERANCE`.
fn number(ui: &egui::Ui, text: String, value: f64, previous: Option<f64>) -> egui::RichText {
    let changed = previous.is_some_and(|p| (value - p).abs() > CHANGE_TOLERANCE);
    let text = egui::RichText::new(text).monospace();
    if changed {
        text.strong().color(ui.visuals().warn_fg_color)
    } else {
        text
    }
}

/// One snapshot: each qubit alone, the classical bits, and the basis states. With `previous`,
/// what differs from it is highlighted.
fn snapshot_view(
    ui: &mut egui::Ui,
    title: &str,
    diagram: &Diagram,
    snapshot: &Snapshot,
    previous: Option<&Snapshot>,
) {
    ui.label(egui::RichText::new(title).strong());
    egui::Grid::new(("qubits", title))
        .num_columns(4)
        .striped(true)
        .show(ui, |ui| {
            ui.weak("qubit");
            ui.weak("P(1)")
                .on_hover_text("The probability of reading 1.");
            ui.weak("⟨X⟩ ⟨Y⟩ ⟨Z⟩").on_hover_text(
                "The Bloch vector. A phase change (Z, S, T) turns ⟨X⟩ and ⟨Y⟩ \
                 and leaves P(1) alone.",
            );
            ui.weak("purity").on_hover_text(
                "1 for a qubit in a pure state of its own; below 1 when it is entangled with \
                 others, or has decohered.",
            );
            ui.end_row();
            for (q, view) in snapshot.qubits.iter().enumerate() {
                let old = previous.map(|p| p.qubits[q]);
                ui.monospace(&diagram.wires[q]);
                ui.add(
                    egui::ProgressBar::new(view.p_one as f32)
                        .desired_width(STEP_BAR_WIDTH_PX)
                        .text(number(
                            ui,
                            format!("{:.3}", view.p_one),
                            view.p_one,
                            old.map(|o| o.p_one),
                        )),
                );
                ui.horizontal(|ui| {
                    for (axis, value) in view.bloch.iter().enumerate() {
                        let before = old.map(|o| o.bloch[axis]);
                        ui.label(number(ui, format!("{value:+.2}"), *value, before));
                    }
                });
                ui.label(number(
                    ui,
                    format!("{:.2}", view.purity),
                    view.purity,
                    old.map(|o| o.purity),
                ));
                ui.end_row();
            }
        });
    if !snapshot.bits.is_empty() {
        egui::Grid::new(("bits", title))
            .num_columns(2)
            .show(ui, |ui| {
                ui.weak("bit");
                ui.weak("P(1)");
                ui.end_row();
                for (b, &p) in snapshot.bits.iter().enumerate() {
                    ui.monospace(&diagram.wires[diagram.num_qubits + b]);
                    let before = previous.map(|o| o.bits[b]);
                    ui.label(number(ui, format!("{p:.3}"), p, before));
                    ui.end_row();
                }
            });
    }
    let pure = snapshot.basis.iter().all(|row| row.phase.is_some());
    ui.weak(if pure {
        "Basis states (qubits left to right in declared order), with the phase of each amplitude:"
            .to_string()
    } else {
        format!(
            "Basis states. The register is mixed (purity {:.2}), so it has no single set of \
             amplitudes; these are probabilities.",
            snapshot.purity
        )
    });
    egui::Grid::new(("basis", title))
        .num_columns(3)
        .show(ui, |ui| {
            for row in &snapshot.basis {
                let old = previous.and_then(|p| p.basis.iter().find(|r| r.bits == row.bits));
                ui.monospace(format!("|{}⟩", row.bits));
                ui.label(number(
                    ui,
                    format!("{:.3}", row.probability),
                    row.probability,
                    previous.map(|_| old.map_or(0.0, |o| o.probability)),
                ));
                match row.phase {
                    Some(phase) => {
                        let old_phase = old.and_then(|o| o.phase);
                        ui.label(number(
                            ui,
                            angle_label(phase),
                            phase,
                            previous.and(old_phase),
                        ));
                    }
                    None => {
                        ui.label("");
                    }
                }
                ui.end_row();
            }
        });
    if snapshot.hidden > 0 {
        ui.weak(format!(
            "and {} less likely basis state(s)",
            snapshot.hidden
        ));
    }
}

/// The library module `view` names, in a window of its own, read only: the text the language
/// compiles for `use`, comments and derivations included. Closing the window clears `view`.
fn library_window(ctx: &egui::Context, view: &mut Option<&'static str>) {
    let Some(module) = *view else {
        return;
    };
    let Some(text) = library::source(module) else {
        *view = None;
        return;
    };
    let mut open = true;
    egui::Window::new(format!("Library: {module}"))
        .open(&mut open)
        .default_size([EDITOR_WIDTH_PX, LIBRARY_WINDOW_HEIGHT_PX])
        .show(ctx, |ui| {
            let hint = format!(
                "Take a gate with `use {module}.name`. Read only: this is part of the language."
            );
            weak_message(ui, &hint);
            egui::ScrollArea::both().show(ui, |ui| {
                ui.add(egui::Label::new(egui::RichText::new(text).monospace()).extend());
            });
        });
    if !open {
        *view = None;
    }
}

/// The Calculator window (`crate::calculator`): a sum typed in, the circuit written for it
/// (returned, for the caller to load and run), what that circuit costs, and the answer read back
/// from the run beside the one worked out classically.
fn calculator_window(
    ctx: &egui::Context,
    state: &mut CalculatorState,
    lab: &Lab,
) -> Option<String> {
    let mut write = None;
    let mut open = state.open;
    egui::Window::new("Calculator")
        .open(&mut open)
        .resizable(false)
        .default_width(EDITOR_WIDTH_PX)
        .show(ctx, |ui| {
            weak_message(
                ui,
                "Type a sum such as `13 × 7`, `200 / 9`, `3 − 5` or `5 < 12`. The lab writes a \
                 circuit for it from the language's library, puts it in the editor, and runs it.",
            );
            let compute = ui
                .horizontal(|ui| {
                    let field = ui.add(
                        egui::TextEdit::singleline(&mut state.text)
                            .hint_text("13 × 7")
                            .desired_width(EDITOR_WIDTH_PX / 2.0),
                    );
                    let entered =
                        field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    let clicked = ui
                        .add_enabled(!lab.running(), egui::Button::new("Compute"))
                        .clicked();
                    (entered || clicked) && !lab.running()
                })
                .inner;
            if compute {
                match parse(&state.text) {
                    Ok(calculation) => {
                        let program = calculation.program();
                        write = Some(program.clone());
                        state.current = Some((calculation, program));
                        state.error = None;
                    }
                    Err(why) => state.error = Some(why),
                }
            }
            if let Some(why) = &state.error {
                message(ui, why, ui.visuals().warn_fg_color);
            }
            let Some((calculation, program)) = &state.current else {
                return;
            };
            if lab.source() != program {
                weak_message(
                    ui,
                    "The editor holds another program now; compute again to see this sum.",
                );
                return;
            }
            ui.add_space(SECTION_GAP_PX);
            let expected = calculation.expected();
            ui.label(format!(
                "Worked out classically: {}",
                calculation.says(expected)
            ));
            if let Ok(cost) = calculation.cost() {
                let clean = (1.0 - SC_TWO_QUBIT_INFIDELITY).powi(cost.two_qubit_gates as i32);
                ui.label(format!(
                    "The circuit: {} qubits, {} instructions, {} of them two-qubit gates.",
                    cost.qubits, cost.instructions, cost.two_qubit_gates
                ));
                weak_message(
                    ui,
                    &format!(
                        "On the chip each two-qubit gate fails {:.0}% of the time, so {clean:.2} \
                         of runs get through all {} without one failing.",
                        SC_TWO_QUBIT_INFIDELITY * 100.0,
                        cost.two_qubit_gates
                    ),
                );
            }
            ui.add_space(SECTION_GAP_PX);
            if lab.running() {
                ui.horizontal(|ui| {
                    ui.add(egui::Spinner::new());
                    ui.weak("Running the circuit…");
                });
                return;
            }
            let Some(Ok(report)) = lab.result() else {
                ui.weak("Press Run to work it out.");
                return;
            };
            let answers = calculation.answers(&report.outcomes, &report.bit_names);
            let Some(&(said, _)) = answers.first() else {
                ui.weak("Press Run to work it out.");
                return;
            };
            let colour = if said == expected {
                ui.visuals().strong_text_color()
            } else {
                ui.visuals().warn_fg_color
            };
            ui.label(
                egui::RichText::new(format!("The circuit says: {}", calculation.says(said)))
                    .size(ABOUT_FONT_PX)
                    .strong()
                    .color(colour),
            );
            let right: f64 = answers
                .iter()
                .filter(|(answer, _)| *answer == expected)
                .map(|(_, p)| p)
                .sum();
            ui.label(format!(
                "The right answer in {:.0}% of the shots ({}).",
                right * 100.0,
                report.title
            ));
            if answers.len() > 1 {
                egui::Grid::new("calculator_answers")
                    .num_columns(2)
                    .striped(true)
                    .show(ui, |ui| {
                        ui.weak("answer read");
                        ui.weak("share of shots");
                        ui.end_row();
                        for (answer, p) in answers.iter().take(CALCULATOR_ANSWER_ROWS) {
                            ui.monospace(answer.to_string());
                            ui.monospace(format!("{p:.2}"));
                            ui.end_row();
                        }
                    });
                if answers.len() > CALCULATOR_ANSWER_ROWS {
                    ui.weak(format!(
                        "and {} other answers, less often",
                        answers.len() - CALCULATOR_ANSWER_ROWS
                    ));
                }
            }
        });
    state.open = open;
    write
}

/// Shor's algorithm (`crate::shor`): a button that writes the circuit for the chosen `N` and `a`
/// (returned, for the caller to load), and the classical half on the last run's outcomes, each
/// outcome read as the counting register, turned into a period by continued fractions and the
/// period into factors. Drawn only while the Shor example, or a circuit this panel wrote, is in
/// the editor; open when the Shor example was just loaded.
fn shor_panel(
    ui: &mut egui::Ui,
    report: Option<&Report>,
    n: &mut u64,
    a: &mut u64,
    reveal: &mut bool,
) -> Option<String> {
    let mut write = None;
    let header = egui::CollapsingHeader::new("Shor's algorithm: from the outcomes to the factors")
        .id_salt("shor");
    let header = if *reveal {
        *reveal = false;
        header.open(Some(true))
    } else {
        header
    };
    header.show(ui, |ui| {
        ui.weak(
            "Reads every measured bit as the counting register (bit b worth 2^b), finds the \
             period r of a^x mod N from each outcome m by continued fractions of m/2^t, and \
             splits N with gcd(a^(r/2) ± 1, N).",
        );
        ui.horizontal(|ui| {
            ui.label("N");
            ui.add(egui::DragValue::new(n).range(3..=u32::MAX as u64));
            ui.label("a");
            ui.add(egui::DragValue::new(a).range(2..=u32::MAX as u64));
        });
        if let Err(message) = check_inputs(*n, *a) {
            ui.colored_label(ui.visuals().warn_fg_color, message);
            return;
        }
        let writable = bits(*n) <= SHOR_MAX_WORK_BITS;
        let button = ui
            .add_enabled(
                writable,
                egui::Button::new(format!("Write Shor's circuit for N = {n}, a = {a}")),
            )
            .on_hover_text(format!(
                "Replaces the program in the editor with phase estimation of multiplication by a \
                 mod N, built from adders, on {} qubits, and selects the trajectory engine with \
                 {SHOR_RUN_SHOTS} shots.",
                2 * bits(*n) + 3
            ));
        if !writable {
            ui.weak(format!(
                "The lab writes Shor's circuit for N below {}: larger ones are too big to write \
                 out.",
                1u64 << SHOR_MAX_WORK_BITS
            ));
        }
        if button.clicked() {
            write = program(*n, *a).ok();
        }
        let Some(report) = report else {
            ui.weak("Run a program to read its outcomes here.");
            return;
        };
        let t = report.outcomes.num_bits;
        let readings = readings(&report.outcomes, *n, *a);
        // The answer first, above the table, so it shows however narrow the panel is.
        let pairs = factorisations(&readings);
        if pairs.is_empty() {
            ui.weak(format!("No outcome of this run factors {n}."));
        } else {
            let splits: Vec<String> = pairs.iter().map(|(p, q)| format!("{p} × {q}")).collect();
            ui.label(
                egui::RichText::new(format!("{n} = {}", splits.join(" = ")))
                    .strong()
                    .color(ui.visuals().warn_fg_color),
            );
        }
        egui::Grid::new("shor_readings")
            .num_columns(5)
            .striped(true)
            .show(ui, |ui| {
                for heading in ["m", "probability", "m / 2^t", "period r", "factors"] {
                    ui.weak(heading);
                }
                ui.end_row();
                for reading in &readings {
                    ui.monospace(reading.outcome.to_string());
                    ui.monospace(format!("{:.4}", reading.probability));
                    match reading.period {
                        Some(((s, d), r)) => {
                            ui.monospace(format!("{}/{} ≈ {s}/{d}", reading.outcome, 1u64 << t));
                            ui.monospace(r.to_string());
                        }
                        None => {
                            ui.monospace(format!("{}/{}", reading.outcome, 1u64 << t));
                            ui.weak("none");
                        }
                    }
                    match reading.factors {
                        Some((p, q)) => ui.label(
                            egui::RichText::new(format!("{p} × {q}"))
                                .strong()
                                .color(ui.visuals().warn_fg_color),
                        ),
                        None => ui.weak("—"),
                    };
                    ui.end_row();
                }
            });
        let found: f64 = readings
            .iter()
            .filter(|r| r.factors.is_some())
            .map(|r| r.probability)
            .sum();
        ui.label(format!(
            "One run of the circuit factors {n} with probability {found:.3}; repeating it until \
             one does takes 1/{found:.3} ≈ {:.1} runs on average.",
            if found > 0.0 {
                1.0 / found
            } else {
                f64::INFINITY
            }
        ));
    });
    write
}

/// The experiment the program runs: what it is about (its [`about`] lines, `##`), with its
/// opening comment (how it works) folded underneath; and, after a run, each outcome read as one
/// whole number per bit register. A program without `##` lines shows its opening comment instead,
/// and says how to give it a short description.
fn experiment(ui: &mut egui::Ui, lab: &Lab) {
    egui::CollapsingHeader::new(egui::RichText::new("Experiment").strong())
        .default_open(true)
        .show(ui, |ui| {
            let source = lab.source();
            match (about(source), opening_comment(source)) {
                (Some(summary), details) => {
                    description(ui, &summary);
                    if let Some(details) = details {
                        egui::CollapsingHeader::new("How it works")
                            .id_salt("experiment_details")
                            .default_open(false)
                            .show(ui, |ui| {
                                formatted(ui, &details);
                            });
                    }
                }
                (None, Some(details)) => {
                    formatted(ui, &details);
                    weak_message(
                        ui,
                        "Lines starting with `##` give a short description here.",
                    );
                }
                (None, None) => {
                    weak_message(
                        ui,
                        "Lines starting with `##` describe the program here; a `#` comment at its \
                         top explains how it works.",
                    );
                }
            }
            let Some(Ok(report)) = lab.result() else {
                return;
            };
            if report.rows.is_empty() || report.bit_names.is_empty() {
                return;
            }
            ui.add_space(SECTION_GAP_PX);
            ui.label(egui::RichText::new("Outcomes as numbers").strong());
            ui.weak("Each bit register read as a whole number: its bit [k] is worth 2^k.");
            egui::Grid::new("numbers")
                .num_columns(2)
                .striped(true)
                .show(ui, |ui| {
                    for row in &report.rows {
                        // One part per register, in the order declared, each in its colour.
                        let mut job = egui::text::LayoutJob::default();
                        let font = egui::TextStyle::Monospace.resolve(ui.style());
                        for (index, part) in row.numbers.split(", ").enumerate() {
                            if index > 0 {
                                job.append(", ", 0.0, plain(ui, &font));
                            }
                            job.append(part, 0.0, coloured(&font, register_colour(index)));
                        }
                        ui.label(job);
                        ui.label(probability_text(row));
                        ui.end_row();
                    }
                });
        });
}

/// The colour of the `index`-th bit register declared ([`REGISTER_COLORS_RGB`], round again
/// after the last).
fn register_colour(index: usize) -> egui::Color32 {
    let [r, g, b] = REGISTER_COLORS_RGB[index % REGISTER_COLORS_RGB.len()];
    egui::Color32::from_rgb(r, g, b)
}

/// Text in `font`, in `colour`.
fn coloured(font: &egui::FontId, colour: egui::Color32) -> egui::TextFormat {
    egui::TextFormat::simple(font.clone(), colour)
}

/// Text in `font`, in the theme's ordinary colour.
fn plain(ui: &egui::Ui, font: &egui::FontId) -> egui::TextFormat {
    coloured(font, ui.visuals().text_color())
}

/// `pieces` as text to lay out, in the window's font at `size`: code in the monospace font on a
/// shaded ground, italics slanted, and bold in the theme's strongest colour, since egui's fonts
/// have no bold face. Text that already has a colour of its own (an error) keeps it.
fn line_job(
    ui: &egui::Ui,
    pieces: &[Span],
    size: f32,
    colour: egui::Color32,
) -> egui::text::LayoutJob {
    let visuals = ui.visuals();
    let mut job = egui::text::LayoutJob::default();
    for piece in pieces {
        let family = if piece.code {
            egui::FontFamily::Monospace
        } else {
            egui::FontFamily::Proportional
        };
        let strong = piece.bold && colour == visuals.text_color();
        let colour = if strong {
            visuals.strong_text_color()
        } else {
            colour
        };
        let mut format = coloured(&egui::FontId::new(size, family), colour);
        format.italics = piece.italic;
        if piece.code {
            format.background = visuals.code_bg_color;
        }
        job.append(&piece.text, 0.0, format);
    }
    job
}

/// A one-paragraph message in `colour`, its marks (backticks, say) shown as what they stand for.
fn message(ui: &mut egui::Ui, text: &str, colour: egui::Color32) {
    let size = egui::TextStyle::Body.resolve(ui.style()).size;
    ui.label(line_job(ui, &spans(text), size, colour));
}

/// [`message`] in the colour of side remarks.
fn weak_message(ui: &mut egui::Ui, text: &str) {
    message(ui, text, ui.visuals().weak_text_color());
}

/// A program's description ([`about`]), in larger text. Its lines are short and each says one
/// thing, so each keeps a line of its own.
fn description(ui: &mut egui::Ui, text: &str) {
    for line in text.lines() {
        if line.is_empty() {
            ui.add_space(SECTION_GAP_PX);
        } else {
            let job = line_job(ui, &spans(line), ABOUT_FONT_PX, ui.visuals().text_color());
            ui.label(job);
        }
    }
}

/// A longer comment, as paragraphs, lists and set-apart lines ([`blocks`]).
fn formatted(ui: &mut egui::Ui, text: &str) {
    let size = egui::TextStyle::Body.resolve(ui.style()).size;
    let colour = ui.visuals().text_color();
    for (index, block) in blocks(text).iter().enumerate() {
        // Items stay close together, and to the sentence that introduces them.
        if index > 0 && !matches!(block, Block::Item { .. }) {
            ui.add_space(SECTION_GAP_PX);
        }
        match block {
            Block::Paragraph(text) => {
                ui.label(line_job(ui, text, size, colour));
            }
            Block::Item { marker, text } => {
                ui.horizontal_top(|ui| {
                    ui.label(marker);
                    ui.add(egui::Label::new(line_job(ui, text, size, colour)).wrap());
                });
            }
            Block::Verbatim(text) => {
                egui::Frame::new()
                    .fill(ui.visuals().code_bg_color)
                    .inner_margin(BOX_PADDING_PX)
                    .corner_radius(BOX_ROUNDING_PX)
                    .show(ui, |ui| {
                        // Not wrapped: a broken line would lose the columns it is set apart for.
                        ui.add(egui::Label::new(egui::RichText::new(text).monospace()).extend());
                    });
            }
        }
    }
}

/// `texts`, one per bit, each in its register's colour (`owners`, from `register_of_each_bit`),
/// with `separator` between them.
fn bits_job(
    ui: &egui::Ui,
    texts: &[&str],
    owners: &[usize],
    separator: &str,
) -> egui::text::LayoutJob {
    let font = egui::TextStyle::Monospace.resolve(ui.style());
    let mut job = egui::text::LayoutJob::default();
    for (place, text) in texts.iter().enumerate() {
        if place > 0 {
            job.append(separator, 0.0, plain(ui, &font));
        }
        let colour = register_colour(owners.get(place).copied().unwrap_or(0));
        job.append(text, 0.0, coloured(&font, colour));
    }
    job
}

/// The last run's outcomes, as bars.
fn results(ui: &mut egui::Ui, lab: &Lab) {
    ui.label(egui::RichText::new("Outcomes").strong());
    if lab.running() {
        ui.weak("Running…");
    }
    match lab.result() {
        None => {
            ui.weak("Press Run.");
        }
        Some(Err(message)) => {
            self::message(ui, message, ui.visuals().error_fg_color);
        }
        Some(Ok(report)) => report_rows(ui, report),
    }
}

fn report_rows(ui: &mut egui::Ui, report: &Report) {
    ui.label(&report.title);
    ui.weak(&report.summary);
    if report.bit_names.is_empty() {
        ui.weak("The program measures nothing.");
        return;
    }
    // Each register's bits in one colour, here, in every row, and on the diagram's bit wires.
    let owners = register_of_each_bit(&report.bit_names);
    ui.horizontal_wrapped(|ui| {
        ui.weak("Bits, left to right:");
        let names: Vec<&str> = report.bit_names.iter().map(String::as_str).collect();
        ui.label(bits_job(ui, &names, &owners, " "));
    });
    egui::Grid::new("outcomes")
        .num_columns(2)
        .striped(true)
        .show(ui, |ui| {
            for row in &report.rows {
                let bits: Vec<String> = row.bits.chars().map(String::from).collect();
                let bits: Vec<&str> = bits.iter().map(String::as_str).collect();
                ui.label(bits_job(ui, &bits, &owners, ""));
                ui.add(
                    egui::ProgressBar::new(row.probability as f32)
                        .desired_width(BAR_WIDTH_PX)
                        .text(probability_text(row)),
                );
                ui.end_row();
            }
        });
    if report.hidden > 0 {
        ui.weak(format!(
            "and {} less likely outcome(s) not shown",
            report.hidden
        ));
    }
}

/// The fitted circuit, the chip with where each program qubit started and ended, and what the
/// fitting cost.
fn fitted_view(ui: &mut egui::Ui, fit: &Fit) {
    egui::ScrollArea::both()
        .id_salt("fitted")
        .max_height(DIAGRAM_MAX_HEIGHT_PX)
        .show(ui, |ui| paint_diagram(ui, &fit.diagram, None, None));
    ui.separator();
    ui.label(egui::RichText::new("The chip").strong());
    ui.weak("Each qubit with the program qubit it holds at the start (above) and the end (below).");
    egui::ScrollArea::horizontal()
        .id_salt("chip")
        .show(ui, |ui| chip_map(ui, fit));
    ui.label(fit.summary());
}

/// Where a layout's qubits are drawn: each position scaled by `spacing`, shifted so the drawing
/// starts half a spacing in from the top left; and the size the drawing needs.
fn chip_points(layout: &Layout, spacing: f32) -> (Vec<egui::Vec2>, egui::Vec2) {
    let positions = layout.positions();
    let lowest = |axis: usize| {
        positions
            .iter()
            .map(|p| p[axis])
            .fold(f64::INFINITY, f64::min)
    };
    let highest = |axis: usize| {
        positions
            .iter()
            .map(|p| p[axis])
            .fold(f64::NEG_INFINITY, f64::max)
    };
    let (x0, y0) = (lowest(0), lowest(1));
    let points = positions
        .iter()
        .map(|p| {
            egui::vec2(
                ((p[0] - x0) as f32 + 0.5) * spacing,
                ((p[1] - y0) as f32 + 0.5) * spacing,
            )
        })
        .collect();
    let size = egui::vec2(
        ((highest(0) - x0) as f32 + 1.0) * spacing,
        ((highest(1) - y0) as f32 + 1.0) * spacing,
    );
    (points, size)
}

/// The line from the edge of the circle of radius `r` at `a` to the edge of the one at `b`.
fn between(a: egui::Pos2, b: egui::Pos2, r: f32) -> [egui::Pos2; 2] {
    let along = (b - a).normalized() * r;
    [a + along, b - along]
}

/// The chip a program was fitted to: each physical qubit where it sits, its couplers, and the
/// program qubit it holds at the start (above) and at the end (below, faint).
fn chip_map(ui: &mut egui::Ui, fit: &Fit) {
    let m = fit.layout.num_qubits();
    let (points, size) = chip_points(&fit.layout, CHIP_QUBIT_SPACING_PX);
    let (response, painter) = ui.allocate_painter(size, egui::Sense::hover());
    let visuals = ui.visuals();
    let (ink, weak) = (visuals.text_color(), visuals.weak_text_color());
    let stroke = egui::Stroke::new(LINE_WIDTH_PX, ink);
    let font = egui::FontId::proportional(FONT_PX);
    let small = egui::FontId::proportional(WIRE_NOTE_FONT_PX);
    let centre = |p: usize| response.rect.min + points[p];
    // The program qubit each physical qubit holds, at the start and at the end.
    let mut start = vec![None; m];
    let mut end = vec![None; m];
    for (i, name) in fit.qubit_names.iter().enumerate() {
        start[fit.transpiled.start[i]] = Some(name.as_str());
        end[fit.transpiled.end[i]] = Some(name.as_str());
    }
    for &(a, b) in fit.layout.couplers() {
        painter.line_segment(between(centre(a), centre(b), CHIP_QUBIT_RADIUS_PX), stroke);
    }
    let offset = egui::vec2(0.0, CHIP_QUBIT_RADIUS_PX + WIRE_NOTE_FONT_PX * 0.8);
    for p in 0..m {
        let c = centre(p);
        painter.circle_stroke(c, CHIP_QUBIT_RADIUS_PX, stroke);
        painter.text(
            c,
            egui::Align2::CENTER_CENTER,
            format!("Q{p}"),
            font.clone(),
            ink,
        );
        let name = |n: Option<&str>| n.unwrap_or("spare").to_string();
        painter.text(
            c - offset,
            egui::Align2::CENTER_CENTER,
            name(start[p]),
            small.clone(),
            ink,
        );
        painter.text(
            c + offset,
            egui::Align2::CENTER_CENTER,
            name(end[p]),
            small.clone(),
            weak,
        );
    }
}

/// A shape's name in the design window.
fn shape_label(shape: Shape) -> &'static str {
    match shape {
        Shape::Line => "Line",
        Shape::Ring => "Ring",
        Shape::Grid => "Grid",
        Shape::HeavyHex => "Heavy hexagon",
    }
}

/// A slider over a value held in hertz, shown in `unit` hertz (1e6 for MHz) with `decimals`
/// places, across `range_hz`.
fn hz_slider(
    ui: &mut egui::Ui,
    value_hz: &mut f64,
    range_hz: [f64; 2],
    unit: f64,
    decimals: usize,
    text: &str,
) {
    let mut shown = *value_hz / unit;
    ui.add(
        egui::Slider::new(&mut shown, range_hz[0] / unit..=range_hz[1] / unit)
            .fixed_decimals(decimals)
            .text(text),
    );
    *value_hz = shown * unit;
}

/// Which levels meet, in words.
fn levels_text(levels: Levels) -> &'static str {
    match levels {
        Levels::OneExcitation => "|10⟩ meets |01⟩",
        Levels::SecondOfFirst => "|11⟩ meets |20⟩",
        Levels::SecondOfSecond => "|11⟩ meets |02⟩",
    }
}

/// The Chip design window. Returns whether programs should now run on the chip it shows.
fn chip_design_window(ctx: &egui::Context, state: &mut ChipDesignState, lab: &Lab) -> bool {
    let mut open = state.open;
    let mut run_here = false;
    let program_qubits = lab.diagram().map_or(0, |d| d.num_qubits);
    egui::Window::new("Chip design")
        .open(&mut open)
        .default_width(2.0 * EDITOR_WIDTH_PX)
        .show(ctx, |ui| {
            weak_message(
                ui,
                "Choose a shape and the chip's figures. Each qubit gets a frequency so that no \
                 two that interact have levels that line up (a *collision*), with every \
                 coupler's always-on `ZZ` shift within the budget.",
            );
            let s = &mut state.settings;
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("chip shape")
                    .selected_text(shape_label(s.shape))
                    .show_ui(ui, |ui| {
                        for shape in Shape::ALL {
                            ui.selectable_value(&mut s.shape, shape, shape_label(shape));
                        }
                    });
                ui.add(egui::Slider::new(&mut s.qubits, 1..=CHIP_DESIGN_MAX_QUBITS).text("qubits"));
            });
            ui.horizontal(|ui| {
                hz_slider(ui, &mut s.band_hz[0], CHIP_DESIGN_BAND_RANGE_HZ, 1e9, 2, "GHz to");
                hz_slider(ui, &mut s.band_hz[1], CHIP_DESIGN_BAND_RANGE_HZ, 1e9, 2, "GHz band");
            });
            // A band must have room: its top above its bottom.
            if s.band_hz[1] <= s.band_hz[0] {
                s.band_hz[1] = (s.band_hz[0] + 1e8).min(CHIP_DESIGN_BAND_RANGE_HZ[1]);
                s.band_hz[0] = s.band_hz[0].min(s.band_hz[1] - 1e8);
            }
            ui.horizontal(|ui| {
                hz_slider(
                    ui,
                    &mut s.anharmonicity_hz,
                    CHIP_DESIGN_ANHARMONICITY_RANGE_HZ,
                    1e6,
                    0,
                    "MHz anharmonicity",
                );
                hz_slider(
                    ui,
                    &mut s.exchange_hz,
                    CHIP_DESIGN_EXCHANGE_RANGE_HZ,
                    1e6,
                    2,
                    "MHz coupling g",
                );
            });
            ui.horizontal(|ui| {
                hz_slider(
                    ui,
                    &mut s.zz_budget_hz,
                    CHIP_DESIGN_ZZ_BUDGET_RANGE_HZ,
                    1e3,
                    0,
                    "kHz ZZ budget",
                );
                hz_slider(
                    ui,
                    &mut s.scatter_hz,
                    CHIP_DESIGN_SCATTER_RANGE_HZ,
                    1e6,
                    0,
                    "MHz made off",
                );
            });
            let settings = *s;
            // Work the design out again only when the settings or the program's size change.
            let stale = !matches!(&state.view, Some((was, n, _)) if *was == settings && *n == program_qubits);
            if stale {
                let view = design_view(&settings, program_qubits).map_err(|e| e.to_string());
                state.view = Some((settings, program_qubits, view));
                state.made = None;
            }
            let Some((_, _, view)) = &state.view else {
                return;
            };
            let view = match view {
                Ok(view) => view,
                Err(why) => {
                    message(ui, why, ui.visuals().warn_fg_color);
                    return;
                }
            };
            ui.separator();
            let plan = &view.design.plan;
            let layout = &view.design.layout;
            let colours = plan.colours.iter().max().map_or(0, |c| c + 1);
            ui.label(format!(
                "{} qubits and {} couplers; {colours} frequencies.",
                layout.num_qubits(),
                layout.couplers().len()
            ));
            if program_qubits > settings.qubits {
                weak_message(
                    ui,
                    &format!("The program has {program_qubits} qubits, so the chip is that large."),
                );
            }
            let between_pair = plan
                .check
                .tightest
                .map_or(String::new(), |(a, b)| format!(", between Q{a} and Q{b}"));
            ui.label(format!(
                "Margin: {:.0} MHz before the nearest collision{between_pair}. Worst ZZ: {:.0} kHz.",
                plan.check.margin_hz / 1e6,
                plan.check.worst_zz_hz / 1e3
            ));
            ui.label(format!(
                "Yield: {:.0}% of chips made with each frequency {:.0} MHz off (a Gaussian's \
                 spread) have no collision.",
                100.0 * view.yield_fraction,
                settings.scatter_hz / 1e6
            ));
            ui.horizontal(|ui| {
                if ui
                    .button("Make a chip")
                    .on_hover_text(
                        "Draw one chip as made: each frequency off its plan by a Gaussian draw \
                         of the spread above. Collisions are marked in red.",
                    )
                    .clicked()
                {
                    state.made = Some(state.next_seed);
                    state.next_seed += 1;
                }
                if state.made.is_some() && ui.button("Back to the plan").clicked() {
                    state.made = None;
                }
            });
            let made = state
                .made
                .and_then(|seed| made_chip(view, settings.scatter_hz, seed).ok());
            if let Some((_, check)) = &made {
                let what = if check.collisions.is_empty() {
                    "no collision: it works.".to_string()
                } else {
                    check
                        .collisions
                        .iter()
                        .map(|c| match *c {
                            Collision::Coupled { a, b, levels, .. } => {
                                format!("Q{a} and Q{b} ({})", levels_text(levels))
                            }
                            Collision::ThroughNeighbours { a, b, .. } => {
                                format!("Q{a} and Q{b} through their neighbour")
                            }
                        })
                        .collect::<Vec<_>>()
                        .join("; ")
                };
                ui.label(format!(
                    "Chip number {} as made: {what}",
                    state.made.unwrap_or(0) + 1
                ));
            }
            egui::ScrollArea::both()
                .id_salt("chip design")
                .max_height(DIAGRAM_MAX_HEIGHT_PX)
                .show(ui, |ui| match &made {
                    Some((frequencies, check)) => {
                        paint_design(ui, layout, frequencies, check, settings.band_hz)
                    }
                    None => paint_design(
                        ui,
                        layout,
                        &plan.frequencies_hz,
                        &plan.check,
                        settings.band_hz,
                    ),
                });
            weak_message(
                ui,
                "Each qubit is shaded from blue (the bottom of the band) to orange (the top), \
                 with its frequency in GHz under it; each coupler is labelled with its ZZ in kHz. \
                 The pair whose gap sets the margin is in yellow; collisions are in red.",
            );
            ui.separator();
            if lab.device() == DevicePreset::Designed(settings) {
                ui.label("Programs run on this chip, fitted to it as they are typed.");
            } else if ui
                .button("Run programs on this chip")
                .on_hover_text(DevicePreset::Designed(settings).description())
                .clicked()
            {
                run_here = true;
            }
        });
    state.open = open;
    run_here
}

/// A chip's design: qubits where they sit, shaded by frequency with the frequency under each;
/// couplers labelled with their `ZZ`; the tightest pair in the warning colour, and every
/// collision in the error colour.
fn paint_design(
    ui: &mut egui::Ui,
    layout: &Layout,
    frequencies_hz: &[f64],
    check: &Check,
    band_hz: [f64; 2],
) {
    let r = CHIP_DESIGN_QUBIT_RADIUS_PX;
    let (points, size) = chip_points(layout, CHIP_DESIGN_SPACING_PX);
    let (response, painter) = ui.allocate_painter(size, egui::Sense::hover());
    let visuals = ui.visuals();
    let (ink, warn, error) = (
        visuals.text_color(),
        visuals.warn_fg_color,
        visuals.error_fg_color,
    );
    let background = visuals.window_fill();
    let font = egui::FontId::proportional(FONT_PX);
    let small = egui::FontId::proportional(WIRE_NOTE_FONT_PX);
    let centre = |q: usize| response.rect.min + points[q];
    let pair = |a: usize, b: usize| (a.min(b), a.max(b));
    let tightest = check.tightest.map(|(a, b)| pair(a, b));
    let mut collided_couplers = Vec::new();
    // Qubits that collide through a neighbour, and a tightest pair that is not coupled: a dashed
    // line between them, under everything else.
    for collision in &check.collisions {
        match *collision {
            Collision::Coupled { a, b, .. } => collided_couplers.push(pair(a, b)),
            Collision::ThroughNeighbours { a, b, .. } => {
                painter.extend(egui::Shape::dashed_line(
                    &between(centre(a), centre(b), r),
                    egui::Stroke::new(3.0 * LINE_WIDTH_PX, error),
                    BARRIER_DASH_PX,
                    BARRIER_GAP_PX,
                ));
            }
        }
    }
    if let Some((a, b)) = tightest {
        if !layout.coupled(a, b) && check.collisions.is_empty() {
            painter.extend(egui::Shape::dashed_line(
                &between(centre(a), centre(b), r),
                egui::Stroke::new(2.0 * LINE_WIDTH_PX, warn),
                BARRIER_DASH_PX,
                BARRIER_GAP_PX,
            ));
        }
    }
    for (&(a, b), zz) in layout.couplers().iter().zip(&check.zz_hz) {
        let stroke = if collided_couplers.contains(&pair(a, b)) {
            egui::Stroke::new(3.0 * LINE_WIDTH_PX, error)
        } else if tightest == Some(pair(a, b)) && check.collisions.is_empty() {
            egui::Stroke::new(3.0 * LINE_WIDTH_PX, warn)
        } else {
            egui::Stroke::new(LINE_WIDTH_PX, ink)
        };
        let ends = between(centre(a), centre(b), r);
        painter.line_segment(ends, stroke);
        // Its ZZ in kHz, on a patch of background so the line does not run through it.
        let label = zz.map_or("✗".to_string(), |zz| format!("{:.0}", zz / 1e3));
        let galley = painter.layout_no_wrap(label, small.clone(), stroke.color);
        let middle = ends[0] + (ends[1] - ends[0]) / 2.0;
        let rect = egui::Rect::from_center_size(middle, galley.size() + egui::vec2(4.0, 2.0));
        painter.rect_filled(rect, 2.0, background);
        painter.galley(rect.center() - galley.size() / 2.0, galley, stroke.color);
    }
    let (low, high) = (
        egui::Color32::from_rgb(70, 130, 230),
        egui::Color32::from_rgb(240, 150, 50),
    );
    for (q, &f) in frequencies_hz.iter().enumerate() {
        let c = centre(q);
        let t = shade(f, band_hz);
        let fill = egui::Color32::from_rgb(
            (low.r() as f32 + (high.r() as f32 - low.r() as f32) * t) as u8,
            (low.g() as f32 + (high.g() as f32 - low.g() as f32) * t) as u8,
            (low.b() as f32 + (high.b() as f32 - low.b() as f32) * t) as u8,
        );
        painter.circle(c, r, fill, egui::Stroke::new(LINE_WIDTH_PX, ink));
        painter.text(
            c,
            egui::Align2::CENTER_CENTER,
            format!("Q{q}"),
            font.clone(),
            egui::Color32::BLACK,
        );
        painter.text(
            c + egui::vec2(0.0, r + WIRE_NOTE_FONT_PX * 0.8),
            egui::Align2::CENTER_CENTER,
            format!("{:.3}", f / 1e9),
            small.clone(),
            ink,
        );
    }
}

/// The width a box with `label` needs.
fn label_width(ui: &egui::Ui, label: &str) -> f32 {
    let font = egui::FontId::proportional(FONT_PX);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font, egui::Color32::WHITE);
    galley.size().x + 2.0 * BOX_PADDING_PX
}

/// The width a custom gate's box needs: its name in the middle, with room on both sides for the
/// parameter names written at its left edge, so a name never runs into the label on the same
/// wire.
fn custom_width(ui: &egui::Ui, label: &str, wires: &[(usize, String)]) -> f32 {
    let font = egui::FontId::proportional(WIRE_NOTE_FONT_PX);
    let widest = wires
        .iter()
        .map(|(_, name)| {
            ui.painter()
                .layout_no_wrap(name.clone(), font.clone(), egui::Color32::WHITE)
                .size()
                .x
        })
        .fold(0.0f32, f32::max);
    label_width(ui, label) + 2.0 * (widest + BOX_PADDING_PX)
}

/// The width a glyph needs.
fn glyph_width(ui: &egui::Ui, item: &Item) -> f32 {
    let mark_width = |mark: &Mark| match mark {
        Mark::Labelled(label) => label_width(ui, label),
        _ => 2.0 * TARGET_RADIUS_PX,
    };
    match &item.glyph {
        Glyph::Box { label, .. } => label_width(ui, label),
        Glyph::Pair { first, second } => mark_width(&first.1).max(mark_width(&second.1)),
        Glyph::Measure { .. } => label_width(ui, "M"),
        Glyph::Barrier { .. } => 0.0,
        Glyph::Custom { label, wires } => custom_width(ui, label, wires),
    }
}

/// Paint `diagram`, shading the `selected` column and, with `notes` (one snapshot per boundary),
/// writing each qubit's P(1) on its wire between the columns. Returns the column clicked, if any.
fn paint_diagram(
    ui: &mut egui::Ui,
    diagram: &Diagram,
    selected: Option<usize>,
    notes: Option<&[Snapshot]>,
) -> Option<usize> {
    let mut widths = vec![0.0f32; diagram.columns];
    for item in &diagram.items {
        widths[item.column] = widths[item.column].max(glyph_width(ui, item));
    }
    let note_font = egui::FontId::proportional(WIRE_NOTE_FONT_PX);
    // With notes, the gap between columns widens to hold one, so a note never covers a gate.
    let gap = match notes {
        Some(_) => {
            let galley = ui.painter().layout_no_wrap(
                "0.00".to_string(),
                note_font.clone(),
                egui::Color32::WHITE,
            );
            COLUMN_GAP_PX.max(galley.size().x + BOX_PADDING_PX)
        }
        None => COLUMN_GAP_PX,
    };
    let (centres, width) = column_centres(&widths, LABEL_WIDTH_PX, COLUMN_MIN_PX, gap);
    let edges = column_edges(&widths, LABEL_WIDTH_PX, COLUMN_MIN_PX, gap);
    let height = diagram.wires.len() as f32 * WIRE_SPACING_PX;
    let (response, painter) = ui.allocate_painter(egui::vec2(width, height), egui::Sense::click());
    let origin = response.rect.min;
    let clicked = response
        .clicked()
        .then(|| response.interact_pointer_pos())
        .flatten()
        .and_then(|pos| column_at(pos.x - origin.x, &edges));
    if let Some(column) = selected.filter(|&c| c + 1 < edges.len()) {
        let shade = ui
            .visuals()
            .selection
            .bg_fill
            .gamma_multiply(SELECTION_OPACITY);
        let rect = egui::Rect::from_min_max(
            egui::pos2(origin.x + edges[column], origin.y),
            egui::pos2(origin.x + edges[column + 1], origin.y + height),
        );
        painter.rect_filled(rect, BOX_ROUNDING_PX, shade);
    }
    let visuals = ui.visuals();
    let ink = visuals.text_color();
    let faint = visuals.weak_text_color();
    let fill = visuals.extreme_bg_color;
    let line = egui::Stroke::new(LINE_WIDTH_PX, ink);
    let classical = egui::Stroke::new(LINE_WIDTH_PX, faint);
    let font = egui::FontId::proportional(FONT_PX);
    let y = |wire: usize| origin.y + (wire as f32 + 0.5) * WIRE_SPACING_PX;
    let x = |column: usize| origin.x + centres[column];
    let is_bit = |wire: usize| wire >= diagram.num_qubits;
    let double_vertical = |px: f32, from: f32, to: f32| {
        for dx in [-CLASSICAL_HALF_GAP_PX, CLASSICAL_HALF_GAP_PX] {
            painter.line_segment(
                [egui::pos2(px + dx, from), egui::pos2(px + dx, to)],
                classical,
            );
        }
    };

    // The wires and their labels; a bit's label in its register's colour, as in the outcomes.
    let owners = register_of_each_bit(&diagram.wires[diagram.num_qubits..]);
    for (wire, name) in diagram.wires.iter().enumerate() {
        let (start, end) = (origin.x + LABEL_WIDTH_PX, origin.x + width);
        let colour = match wire.checked_sub(diagram.num_qubits) {
            Some(bit) => register_colour(owners[bit]),
            None => ink,
        };
        painter.text(
            egui::pos2(start - BOX_PADDING_PX, y(wire)),
            egui::Align2::RIGHT_CENTER,
            name,
            font.clone(),
            colour,
        );
        if is_bit(wire) {
            for dy in [-CLASSICAL_HALF_GAP_PX, CLASSICAL_HALF_GAP_PX] {
                painter.line_segment(
                    [
                        egui::pos2(start, y(wire) + dy),
                        egui::pos2(end, y(wire) + dy),
                    ],
                    classical,
                );
            }
        } else {
            painter.line_segment([egui::pos2(start, y(wire)), egui::pos2(end, y(wire))], line);
        }
    }

    // Joining lines first, so the boxes drawn after cover them.
    for item in &diagram.items {
        let px = x(item.column);
        let anchor = item.glyph.wires()[0];
        for &(bit, _) in &item.condition {
            double_vertical(px, y(bit), y(anchor));
        }
        match &item.glyph {
            Glyph::Pair { first, second } => {
                painter.line_segment(
                    [egui::pos2(px, y(first.0)), egui::pos2(px, y(second.0))],
                    line,
                );
            }
            Glyph::Measure { qubit, bit } => double_vertical(px, y(*qubit), y(*bit)),
            Glyph::Barrier { wires } => {
                let top = wires.iter().copied().min().unwrap_or(0);
                let bottom = wires.iter().copied().max().unwrap_or(0);
                let half = WIRE_SPACING_PX / 2.0;
                painter.extend(egui::Shape::dashed_line(
                    &[
                        egui::pos2(px, y(top) - half),
                        egui::pos2(px, y(bottom) + half),
                    ],
                    classical,
                    BARRIER_DASH_PX,
                    BARRIER_GAP_PX,
                ));
            }
            Glyph::Box { .. } | Glyph::Custom { .. } => {}
        }
    }

    // The glyphs.
    let boxed = |px: f32, wire: usize, label: &str| {
        let rect = egui::Rect::from_center_size(
            egui::pos2(px, y(wire)),
            egui::vec2(label_width(ui, label), BOX_HEIGHT_PX),
        );
        painter.rect(rect, BOX_ROUNDING_PX, fill, line, egui::StrokeKind::Inside);
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            label,
            font.clone(),
            ink,
        );
    };
    for item in &diagram.items {
        let px = x(item.column);
        for &(bit, value) in &item.condition {
            let centre = egui::pos2(px, y(bit));
            if value {
                painter.circle_filled(centre, DOT_RADIUS_PX, faint);
            } else {
                painter.circle(centre, DOT_RADIUS_PX, fill, classical);
            }
        }
        match &item.glyph {
            Glyph::Box { wire, label } => boxed(px, *wire, label),
            Glyph::Pair { first, second } => {
                for (wire, mark) in [first, second] {
                    let centre = egui::pos2(px, y(*wire));
                    match mark {
                        Mark::Dot => {
                            painter.circle_filled(centre, DOT_RADIUS_PX, ink);
                        }
                        Mark::Target => {
                            let r = TARGET_RADIUS_PX;
                            painter.circle(centre, r, fill, line);
                            painter.line_segment(
                                [centre - egui::vec2(r, 0.0), centre + egui::vec2(r, 0.0)],
                                line,
                            );
                            painter.line_segment(
                                [centre - egui::vec2(0.0, r), centre + egui::vec2(0.0, r)],
                                line,
                            );
                        }
                        Mark::Cross => {
                            let r = CROSS_HALF_PX;
                            painter.line_segment(
                                [centre - egui::vec2(r, r), centre + egui::vec2(r, r)],
                                line,
                            );
                            painter.line_segment(
                                [centre + egui::vec2(-r, r), centre + egui::vec2(r, -r)],
                                line,
                            );
                        }
                        Mark::Labelled(label) => boxed(px, *wire, label),
                    }
                }
            }
            Glyph::Measure { qubit, bit } => {
                boxed(px, *qubit, "M");
                painter.circle_filled(egui::pos2(px, y(*bit)), DOT_RADIUS_PX, faint);
            }
            Glyph::Barrier { .. } => {}
            Glyph::Custom { label, wires } => {
                let top = wires.iter().map(|&(w, _)| w).min().unwrap_or(0);
                let bottom = wires.iter().map(|&(w, _)| w).max().unwrap_or(0);
                let half = custom_width(ui, label, wires) / 2.0;
                let rect = egui::Rect::from_min_max(
                    egui::pos2(px - half, y(top) - BOX_HEIGHT_PX / 2.0),
                    egui::pos2(px + half, y(bottom) + BOX_HEIGHT_PX / 2.0),
                );
                painter.rect(rect, BOX_ROUNDING_PX, fill, line, egui::StrokeKind::Inside);
                painter.text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    label,
                    font.clone(),
                    ink,
                );
                for (wire, name) in wires {
                    painter.text(
                        egui::pos2(rect.left() + BOX_PADDING_PX, y(*wire)),
                        egui::Align2::LEFT_CENTER,
                        name,
                        note_font.clone(),
                        faint,
                    );
                }
            }
        }
    }

    // Each qubit's P(1) at each boundary, on its wire, over an opaque patch so the wire passes
    // behind the number.
    if let Some(snapshots) = notes {
        for (k, snapshot) in snapshots.iter().enumerate().take(edges.len()) {
            // The first boundary is the labels' edge; centre its note in the gap after it instead.
            let px = origin.x + edges[k] + if k == 0 { gap / 2.0 } else { -gap / 2.0 };
            for (q, view) in snapshot.qubits.iter().enumerate() {
                let galley =
                    painter.layout_no_wrap(format!("{:.2}", view.p_one), note_font.clone(), ink);
                let rect = egui::Rect::from_center_size(egui::pos2(px, y(q)), galley.size());
                painter.rect_filled(rect, 0.0, fill);
                painter.galley(rect.min, galley, ink);
            }
        }
    }
    clicked
}

#[cfg(test)]
#[path = "../tst/app_tests.rs"]
mod tests;
