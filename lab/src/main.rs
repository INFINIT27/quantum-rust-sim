//! Opens the quantum lab's window. Everything else is in the library (`lib.rs`).

use quantum_lab::constants::{WINDOW_HEIGHT_PX, WINDOW_WIDTH_PX};
use quantum_lab::LabApp;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Quantum lab")
            .with_inner_size([WINDOW_WIDTH_PX, WINDOW_HEIGHT_PX]),
        ..Default::default()
    };
    eframe::run_native(
        "Quantum lab",
        options,
        Box::new(|_| Ok(Box::new(LabApp::default()))),
    )
}
