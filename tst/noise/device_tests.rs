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

/// Two qubits as a fridge would hold them: 5.00 and 5.15 GHz, −300 MHz anharmonic, at 50 and
/// 80 mK, with `T1`, `T2`, readout and reset as measured.
fn physics() -> Vec<QubitPhysics> {
    let qubit = |frequency_hz: f64, temperature_k: f64| QubitPhysics {
        frequency_hz,
        anharmonicity_hz: -300e6,
        temperature_k,
        t1_s: 100e-6,
        t2_s: 80e-6,
        readout: ReadoutError::new(0.01, 0.03).unwrap(),
        reset_error: 0.002,
    };
    vec![qubit(5.00e9, 0.050), qubit(5.15e9, 0.080)]
}

#[test]
fn a_device_from_physics_takes_its_population_from_temperature_and_its_coupling_from_the_levels() {
    let gates = HashMap::from([(
        GateKind::Cnot,
        GateSpec {
            seconds: 300e-9,
            infidelity: 8e-3,
        },
    )]);
    let coupling = Coupling {
        a: 0,
        b: 1,
        exchange_hz: 5e6,
    };
    let d = Device::from_physics(&physics(), &[coupling], gates, 1e-6, 2e-6).unwrap();
    // The populations are the canonical ones, warmer qubit more excited.
    for (spec, q) in d.qubits.iter().zip(physics()) {
        let p = crate::physics::excited_population(q.frequency_hz, q.temperature_k).unwrap();
        assert_eq!(spec.relaxation.excited_population(), p);
        assert_eq!(
            (spec.relaxation.t1_s(), spec.relaxation.t2_s()),
            (q.t1_s, q.t2_s)
        );
        assert_eq!((spec.readout, spec.reset_error), (q.readout, q.reset_error));
    }
    assert!(
        d.qubits[1].relaxation.excited_population() > d.qubits[0].relaxation.excited_population()
    );
    // ζ/2π = 2g²(α_A + α_B)/((Δ + α_A)(Δ − α_B)) with Δ = −150 MHz:
    // 2·(5 MHz)²·(−600 MHz)/((−450 MHz)·(150 MHz)) = 4/9 MHz, turned to radians per second.
    let zeta = d.link(0, 1).unwrap().zz_rad_per_s;
    let expected = 2.0 * std::f64::consts::PI * 4e6 / 9.0;
    assert!(
        (zeta - expected).abs() < 1e-9 * expected,
        "{zeta} against {expected}"
    );
    assert_eq!((d.measure_seconds, d.reset_seconds), (1e-6, 2e-6));
}

#[test]
fn a_device_from_physics_refuses_what_either_law_or_the_check_refuses() {
    let none = HashMap::new;
    let link = |a, b, exchange_hz| Coupling { a, b, exchange_hz };
    assert!(Device::from_physics(&physics(), &[link(0, 1, 5e6)], none(), 0.0, 0.0).is_ok());
    // A coupling to a qubit that does not exist, or to itself.
    assert!(matches!(
        Device::from_physics(&physics(), &[link(0, 2, 5e6)], none(), 0.0, 0.0),
        Err(Error::QubitOutOfRange { qubit: 2, .. })
    ));
    assert!(Device::from_physics(&physics(), &[link(1, 1, 5e6)], none(), 0.0, 0.0).is_err());
    // A coupling too strong for the 150 MHz detuning.
    assert!(Device::from_physics(&physics(), &[link(0, 1, 40e6)], none(), 0.0, 0.0).is_err());
    // A negative temperature, and T2 beyond 2·T1.
    let mut cold = physics();
    cold[0].temperature_k = -1.0;
    assert!(Device::from_physics(&cold, &[], none(), 0.0, 0.0).is_err());
    let mut slow = physics();
    slow[1].t2_s = 300e-6;
    assert!(Device::from_physics(&slow, &[], none(), 0.0, 0.0).is_err());
}

/// The noise a compiled program puts after its one gate, composed into one channel on the gate's
/// qubits: the depolarizing step, then each qubit's relaxation, lifted to the pair when there are
/// two (the first listed qubit the more significant factor).
fn noise_after_the_gate(device: Device, circuit: &crate::circuit::Circuit) -> Channel {
    let gate_qubits = match &circuit.instructions()[0] {
        crate::circuit::Instruction::Gate { qubits, .. } => qubits.clone(),
        _ => unreachable!("the circuit is one gate"),
    };
    let program = crate::noise::NoiseModel::for_device(device)
        .unwrap()
        .compile(circuit)
        .unwrap();
    let identity =
        Channel::unitary(crate::linalg::Matrix::identity(1 << gate_qubits.len())).unwrap();
    program.ops.iter().fold(identity, |total, op| match op {
        crate::noise::Op::Noise { channel, qubits } => {
            let lifted = if qubits.len() == gate_qubits.len() {
                channel.clone()
            } else {
                let i = crate::linalg::Matrix::identity(2);
                let first = qubits[0] == gate_qubits[0];
                Channel::kraus(
                    channel
                        .operators()
                        .iter()
                        .map(|k| if first { k.kron(&i) } else { i.kron(k) })
                        .collect(),
                )
                .unwrap()
            };
            total.then(&lifted).unwrap()
        }
        _ => total,
    })
}

#[test]
fn relaxation_over_a_gate_has_the_infidelity_of_its_channel() {
    // The closed form (1 − e^(−t/T1))/6 + (1 − e^(−t/T2))/3 against the average fidelity of the
    // relaxation channel itself, cold and warm: the population drops out.
    for population in [0.0, 0.1, 0.4] {
        let r = Relaxation::new(80e-6, 60e-6, population).unwrap();
        for t in [0.0, 30e-9, 2e-6, 100e-6] {
            let closed = r.average_infidelity(t).unwrap();
            let from_channel = 1.0 - crate::noise::average_fidelity(&r.over(t).unwrap());
            assert!(
                (closed - from_channel).abs() < 1e-14,
                "p {population}, t {t}"
            );
        }
    }
    assert_eq!(Relaxation::none().average_infidelity(1.0).unwrap(), 0.0);
}

#[test]
fn a_published_gate_error_is_not_counted_twice() {
    // One qubit, T1 = 100 µs, T2 = 120 µs, an X of 30 ns: relaxation alone explains about
    // 1.3·10⁻⁴ of a published 5·10⁻⁴.
    let r = Relaxation::new(100e-6, 120e-6, 0.02).unwrap();
    let mut one = device();
    one.qubits.truncate(1);
    one.links.clear();
    one.gates.clear();
    one.qubits[0].relaxation = r;
    let mut x = crate::circuit::Circuit::new(1, 0);
    x.x(0).unwrap();
    let published = 5e-4;
    let converted = GateSpec::from_published(30e-9, published, &[r]).unwrap();
    let mut d = one.clone();
    d.gates.insert(GateKind::X, converted);
    let total = 1.0 - crate::noise::average_fidelity(&noise_after_the_gate(d, &x));
    assert!((total - published).abs() < 1e-12, "{total}");
    // Passed in unchanged, relaxation is counted twice: the total exceeds the published figure by
    // about relaxation's share.
    let relax_only = r.average_infidelity(30e-9).unwrap();
    let mut d = one;
    d.gates.insert(
        GateKind::X,
        GateSpec {
            seconds: 30e-9,
            infidelity: published,
        },
    );
    let doubled = 1.0 - crate::noise::average_fidelity(&noise_after_the_gate(d, &x));
    assert!((doubled - published - relax_only).abs() < 1e-6, "{doubled}");

    // Two qubits: a CNOT of 300 ns published at 8·10⁻³, each qubit relaxing on its own numbers.
    let pair = device();
    let relaxations = [pair.qubits[0].relaxation, pair.qubits[1].relaxation];
    let mut d = pair;
    d.gates.insert(
        GateKind::Cnot,
        GateSpec::from_published(300e-9, 8e-3, &relaxations).unwrap(),
    );
    let mut cnot = crate::circuit::Circuit::new(2, 0);
    cnot.cnot(0, 1).unwrap();
    let total = 1.0 - crate::noise::average_fidelity(&noise_after_the_gate(d, &cnot));
    assert!((total - 8e-3).abs() < 1e-12, "{total}");
}

#[test]
fn a_published_error_smaller_than_relaxation_alone_is_refused() {
    let r = Relaxation::new(20e-6, 15e-6, 0.0).unwrap();
    let relax_only = r.average_infidelity(100e-9).unwrap();
    assert!(GateSpec::from_published(100e-9, relax_only * 1.01, &[r]).is_ok());
    let all_relaxation = GateSpec::from_published(100e-9, relax_only, &[r]).unwrap();
    assert!(all_relaxation.infidelity.abs() < 1e-12);
    assert!(matches!(
        GateSpec::from_published(100e-9, relax_only * 0.9, &[r]),
        Err(Error::OutOfRange {
            name: "published_infidelity",
            ..
        })
    ));
    assert!(GateSpec::from_published(100e-9, 0.6, &[r]).is_err());
    assert!(GateSpec::from_published(-1.0, 0.01, &[r]).is_err());
    assert!(GateSpec::from_published(1e-7, 0.01, &[]).is_err());
}
