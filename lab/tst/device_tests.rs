//! Tests for `device.rs`.

use super::*;

#[test]
fn the_ideal_preset_has_no_device_and_no_noise() {
    assert_eq!(DevicePreset::Ideal.device(3).unwrap(), None);
    assert_eq!(
        DevicePreset::Ideal.noise_model(3).unwrap(),
        NoiseModel::none()
    );
}

#[test]
fn the_chip_is_a_valid_device_linking_every_pair_and_coupling_only_neighbours() {
    let device = DevicePreset::Superconducting.device(4).unwrap().unwrap();
    device.check().unwrap();
    assert_eq!(device.qubits.len(), 4);
    assert_eq!(device.links.len(), 6, "every pair of four qubits");
    for link in &device.links {
        let neighbours = link.b == link.a + 1;
        assert_eq!(link.zz_rad_per_s != 0.0, neighbours, "{link:?}");
    }
    for kind in GateKind::ALL {
        assert!(device.gates.contains_key(&kind), "{kind:?} has no duration");
    }
    assert!(DevicePreset::Superconducting.noise_model(4).is_ok());
}

#[test]
fn every_preset_is_named_and_described() {
    for preset in DevicePreset::ALL {
        assert!(!preset.name().is_empty() && !preset.description().is_empty());
    }
}

#[test]
fn the_chip_in_a_line_links_only_neighbours_and_runs_only_its_three_gates() {
    let device = DevicePreset::Line.device(5).unwrap().unwrap();
    device.check().unwrap();
    assert_eq!(device.links.len(), 4, "0−1, 1−2, 2−3, 3−4");
    assert!(device
        .links
        .iter()
        .all(|l| l.b == l.a + 1 && l.zz_rad_per_s != 0.0));
    let mut kinds: Vec<GateKind> = device.gates.keys().copied().collect();
    kinds.sort();
    assert_eq!(kinds, [GateKind::Rx, GateKind::Rz, GateKind::Cz]);
    assert_eq!(device.gates[&GateKind::Rz].seconds, 0.0);
    assert!(DevicePreset::Line.fits() && !DevicePreset::Superconducting.fits());
}

#[test]
fn the_designed_chip_is_the_design_windows_chip_large_enough_for_the_program() {
    // A grid asked for 4 qubits, with every figure stated: for a program of 5 it is the
    // smallest grid of at least 5, 2 × 3; its couplers are the grid's, each with the ZZ its plan
    // gives (in radians per second, 2π times hertz); it runs only rz, rx and cz.
    let settings = crate::chip_design::ChipSettings {
        shape: quantum_sim::chip::Shape::Grid,
        qubits: 4,
        band_hz: [4.8e9, 5.3e9],
        anharmonicity_hz: -330e6,
        exchange_hz: 1.8e6,
        zz_budget_hz: 60e3,
        scatter_hz: 20e6,
    };
    let preset = DevicePreset::Designed(settings);
    assert!(preset.fits());
    let layout = preset.layout(5).unwrap().unwrap();
    assert_eq!(layout.num_qubits(), 6);
    let device = preset.device(5).unwrap().unwrap();
    device.check().unwrap();
    assert_eq!(device.qubits.len(), 6);
    let view = crate::chip_design::design_view(&settings, 5).unwrap();
    assert_eq!(device.links.len(), layout.couplers().len());
    for (link, (&(a, b), zz)) in device
        .links
        .iter()
        .zip(layout.couplers().iter().zip(&view.design.plan.check.zz_hz))
    {
        assert_eq!((link.a, link.b), (a, b));
        let expected = 2.0 * std::f64::consts::PI * zz.unwrap();
        assert!((link.zz_rad_per_s - expected).abs() < 1e-9 * expected.abs());
    }
    let mut kinds: Vec<GateKind> = device.gates.keys().copied().collect();
    kinds.sort();
    assert_eq!(kinds, [GateKind::Rx, GateKind::Rz, GateKind::Cz]);
    // The presets with nothing to choose have no layout but the line.
    assert!(DevicePreset::Superconducting.layout(3).unwrap().is_none());
    assert_eq!(
        DevicePreset::Line
            .layout(3)
            .unwrap()
            .unwrap()
            .couplers()
            .len(),
        2
    );
}
