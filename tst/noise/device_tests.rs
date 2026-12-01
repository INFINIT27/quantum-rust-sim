//! Tests for `device.rs`.

use std::collections::HashMap;

use super::*;
use crate::noise::Channel;
use crate::support::{apply_operators, outer, random_amplitudes, rng};

fn device() -> Device {
    let qubit = |t1: f64, t2: f64| QubitSpec {
        relaxation: Relaxation::new(t1, t2, 0.01).unwrap(),
        readout: ReadoutError::new(0.01, 0.03).unwrap(),
        reset_error: 0.002,
    };
    Device {
        qubits: vec![qubit(100e-6, 80e-6), qubit(90e-6, 150e-6)],
        gates: HashMap::from([
            (
                GateKind::X,
                GateSpec {
                    seconds: 35e-9,
                    infidelity: 5e-4,
                },
            ),
            (
                GateKind::Cnot,
                GateSpec {
                    seconds: 300e-9,
                    infidelity: 8e-3,
                },
            ),
        ]),
        links: vec![Link {
            a: 0,
            b: 1,
            zz_rad_per_s: 2.0 * std::f64::consts::PI * 40e3,
        }],
        measure_seconds: 1e-6,
        reset_seconds: 400e-9,
    }
}

#[test]
fn a_plausible_device_passes_its_checks() {
    assert_eq!(device().check(), Ok(()));
}

#[test]
fn implausible_numbers_are_rejected() {
    let mut d = device();
    d.qubits[0].reset_error = 1.5;
    assert!(d.check().is_err());

    let mut d = device();
    d.gates.get_mut(&GateKind::X).unwrap().seconds = -1.0;
    assert!(d.check().is_err());

    let mut d = device();
    d.gates.get_mut(&GateKind::Cnot).unwrap().infidelity = 0.8; // > 1 − 1/4
    assert!(d.check().is_err());

    let mut d = device();
    d.links[0].b = 7;
    assert!(matches!(d.check(), Err(Error::QubitOutOfRange { .. })));

    let mut d = device();
    d.links[0].b = 0;
    assert_eq!(d.check(), Err(Error::RepeatedQubit(0)));
}

#[test]
fn links_are_found_in_either_order() {
    let d = device();
    assert!(d.link(0, 1).is_some() && d.link(1, 0).is_some());
    assert!(d.link(0, 0).is_none());
}

#[test]
fn the_converted_noise_has_the_infidelity_asked_for_on_every_state() {
    // The derivation says ⟨ψ|E(ψ)|ψ⟩ = 1 − infidelity for every pure state, not just on average.
    let mut random = rng(5);
    for (infidelity, n) in [(1e-3, 1), (0.3, 1), (8e-3, 2), (0.5, 2)] {
        let p = depolarizing_for_infidelity(infidelity, n);
        let operators = Channel::depolarizing(n, p).unwrap().operators();
        for _ in 0..5 {
            let psi = random_amplitudes(&mut random, n);
            let out = apply_operators(&operators, &outer(&psi));
            let fidelity: f64 = (0..psi.len())
                .flat_map(|r| (0..psi.len()).map(move |c| (r, c)))
                .map(|(r, c)| (psi[r].conj() * out.at(r, c) * psi[c]).re)
                .sum();
            assert!((1.0 - fidelity - infidelity).abs() < 1e-14);
        }
    }
}
