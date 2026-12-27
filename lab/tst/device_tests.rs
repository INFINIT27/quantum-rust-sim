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
