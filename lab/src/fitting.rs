//! A program fitted to a chip that runs only its native gates (the chip in a line, or a designed
//! chip): the circuit that actually runs, drawn, with where each qubit went and what the fitting
//! cost.
//!
//! The back-end ([`quantum_sim::transpile`]) places the program's qubits on the chip, adds swaps
//! where two that must interact are not neighbours, rewrites every gate in `rz`, `rx` and `cz`, and
//! fuses what that leaves. The lab shows the result next to the program, so the cost of wiring is
//! something to look at, not only a number: the swaps are in the circuit, and the prediction says
//! how much of the run survives them.

use lang::Compiled;
use quantum_sim::chip::Layout;
use quantum_sim::lang;
use quantum_sim::noise::no_error_probability;
use quantum_sim::transpile::{transpile, Transpiled};
use quantum_sim::{Device, NoiseModel};

use crate::device::DevicePreset;
use crate::diagram::Diagram;

/// A program fitted to a device.
#[derive(Debug, Clone, PartialEq)]
pub struct Fit {
    /// The fitted circuit, its layouts and its counts.
    pub transpiled: Transpiled,
    /// The fitted circuit, drawn; each wire is a physical qubit, named with the program qubit it
    /// starts with.
    pub diagram: Diagram,
    /// The probability that a run has no error at all, from the device's numbers
    /// ([`no_error_probability`]).
    pub predicted: f64,
    /// Each program qubit's name, by index.
    pub qubit_names: Vec<String>,
    /// The chip's layout: where each physical qubit sits and which are coupled.
    pub layout: Layout,
    /// The device the program was fitted to, which a run of the fitted circuit uses.
    pub device: Device,
}

impl Fit {
    /// The physical qubits' labels: `Q2: b` for the qubit holding `b` at the start, `Q4` for a
    /// spare one.
    pub fn wire_labels(&self) -> Vec<String> {
        let mut labels: Vec<String> = (0..self.transpiled.start.len())
            .map(|p| format!("Q{p}"))
            .collect();
        for (name, &p) in self.qubit_names.iter().zip(&self.transpiled.start) {
            labels[p] = format!("Q{p}: {name}");
        }
        labels
    }

    /// One line on what the fitting cost, for a report.
    pub fn summary(&self) -> String {
        let (b, a, swaps) = (
            self.transpiled.before,
            self.transpiled.after,
            self.transpiled.swaps,
        );
        format!(
            "Fitted to the chip: {swaps} swap(s); two-qubit gates {} → {}, one-qubit {} → {} \
             ({} of them free turns about Z), depth {} → {}. Predicted P(no error) {:.3}.",
            b.two_qubit,
            a.two_qubit,
            b.one_qubit,
            a.one_qubit,
            a.z_turns,
            b.depth,
            a.depth,
            self.predicted
        )
    }
}

/// `compiled` fitted to `device`'s chip for its qubit count, or `None` if the device runs
/// programs as written ([`DevicePreset::fits`]). Errors, as a message, if the back-end cannot fit
/// it.
pub fn fit(compiled: &Compiled, device: DevicePreset) -> Result<Option<Fit>, String> {
    if !device.fits() {
        return Ok(None);
    }
    let n = compiled.circuit.num_qubits();
    let chip = device
        .device(n)
        .map_err(|e| e.to_string())?
        .expect("a device that fits programs is a chip");
    let model = NoiseModel::for_device(chip.clone()).map_err(|e| e.to_string())?;
    let layout = device
        .layout(n)
        .map_err(|e| e.to_string())?
        .expect("a device that fits programs has a layout");
    let transpiled = transpile(&compiled.circuit, &chip).map_err(|e| e.to_string())?;
    let program = model
        .compile(&transpiled.circuit)
        .map_err(|e| e.to_string())?;
    let mut fit = Fit {
        diagram: Diagram::new(&transpiled.circuit, &[], &compiled.bit_names, &[]),
        predicted: no_error_probability(&program),
        transpiled,
        qubit_names: compiled.qubit_names.clone(),
        layout,
        device: chip,
    };
    let labels = fit.wire_labels();
    fit.diagram.wires[..labels.len()].clone_from_slice(&labels);
    Ok(Some(fit))
}

#[cfg(test)]
#[path = "../tst/fitting_tests.rs"]
mod tests;
