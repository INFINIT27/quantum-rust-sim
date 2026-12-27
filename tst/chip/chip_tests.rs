use super::*;
use crate::engine::{Engine, Exact};
use crate::noise::{no_error_probability, NoiseModel, Relaxation};
use crate::transpile::transpile;

/// A chip's figures, all stated here but its couplers' exchange rate and its ZZ budget: −330 MHz
/// anharmonicity, a band of 4.8 to 5.3 GHz, `T1` 100 µs and `T2` 80 µs at 50 mK, readout errors
/// of 2% and 4%, free turns about Z, turns about X of 30 ns and 0.05%, `CZ` of 200 ns and 0.8%.
pub(crate) fn spec(exchange_hz: f64, zz_budget_hz: f64) -> ChipSpec {
    let relaxation = Relaxation::new(100e-6, 80e-6, 0.01).unwrap();
    ChipSpec {
        band_hz: [4.8e9, 5.3e9],
        anharmonicity_hz: -330e6,
        exchange_hz,
        zz_budget_hz,
        temperature_k: 0.05,
        t1_s: 100e-6,
        t2_s: 80e-6,
        readout: ReadoutError::new(0.02, 0.04).unwrap(),
        reset_error: 0.01,
        gates: HashMap::from([
            (
                GateKind::Rz,
                GateSpec {
                    seconds: 0.0,
                    infidelity: 0.0,
                },
            ),
            (
                GateKind::Rx,
                GateSpec::from_published(30e-9, 5e-4, &[relaxation]).unwrap(),
            ),
            (
                GateKind::Cz,
                GateSpec::from_published(200e-9, 8e-3, &[relaxation, relaxation]).unwrap(),
            ),
        ]),
        measure_seconds: 1e-6,
        reset_seconds: 500e-9,
    }
}

/// Weak couplers, 1.8 MHz, and 60 kHz of ZZ allowed: the always-on coupling of fixed couplers is
/// then about 40 to 60 kHz.
fn weak() -> ChipSpec {
    spec(1.8e6, 60e3)
}

/// Six qubits that interact all to all: a number written in, the Fourier transform, two
/// Hadamards that undo each other, and the inverse transform. Ideally it reads 13 back.
const ROUND_TRIP: &str = "
use fourier.qft, fourier.iqft
qubit q[6]
bit m[6]
q[0].x
q[2].x
q[3].x
q.qft
q.h
q.h
q.iqft
q => m
";

/// A program's chance of the right answer on `device` after fitting, with the chip's own ZZ or
/// with it taken away, and the predicted chance of no error; and the swaps fitting took.
fn run(program: &crate::circuit::Circuit, device: &Device, right: u64) -> (f64, f64, f64, usize) {
    let fitted = transpile(program, device).unwrap();
    let on = |device: Device| {
        let model = NoiseModel::for_device(device)
            .unwrap()
            .compile(&fitted.circuit)
            .unwrap();
        (
            Exact.outcomes(&model).unwrap().probability(right),
            no_error_probability(&model),
        )
    };
    let (with_zz, predicted) = on(device.clone());
    let mut quiet = device.clone();
    for link in &mut quiet.links {
        link.zz_rad_per_s = 0.0;
    }
    (with_zz, on(quiet).0, predicted, fitted.swaps)
}

#[test]
fn every_shape_is_designed_without_collision_and_runs_only_its_native_gates() {
    for shape in Shape::ALL {
        for n in [4, 9, 16] {
            let d = design(Layout::for_qubits(shape, n).unwrap(), &weak()).unwrap();
            assert!(d.plan.check.collisions.is_empty(), "{shape:?} {n}");
            assert!(d.plan.check.worst_zz_hz <= 60e3);
            assert_eq!(d.device.links.len(), d.layout.couplers().len());
            assert_eq!(d.device.qubits.len(), d.layout.num_qubits());
        }
    }
    let typical = typical_transmon().unwrap();
    assert_eq!(typical.gates[&GateKind::Rz].seconds, 0.0);
    assert!(typical.gates.contains_key(&GateKind::Rx) && typical.gates.contains_key(&GateKind::Cz));
}

#[test]
fn a_grid_fits_a_program_with_fewer_swaps_but_loses_its_margin_as_it_grows() {
    // Small: the grid of 2 × 3 needs the fewest swaps for six qubits that all interact, and
    // reads the right answer most often.
    let program = crate::lang::compile(ROUND_TRIP).unwrap().circuit;
    let on = |shape| {
        let d = design(Layout::for_qubits(shape, 6).unwrap(), &weak()).unwrap();
        run(&program, &d.device, 0b001101)
    };
    let (line, grid) = (on(Shape::Line), on(Shape::Grid));
    assert!(grid.3 < line.3, "swaps: grid {} line {}", grid.3, line.3);
    assert!(
        grid.0 > line.0 + 0.05,
        "right answer: grid {} line {}",
        grid.0,
        line.0
    );
    // Large: a grid's qubits have four neighbours, each needing its own frequency near theirs, so
    // its frequencies crowd together and a chip made with 20 MHz of scatter seldom works; the
    // heavy hexagon, at most three, keeps the margin of a line.
    let made = |shape| {
        let d = design(Layout::for_qubits(shape, 16).unwrap(), &weak()).unwrap();
        let y =
            fabrication_yield(&d.layout, &weak(), &d.plan.frequencies_hz, 20e6, 2000, 5).unwrap();
        (d.plan.check.margin_hz, y)
    };
    let (grid, hex, line) = (made(Shape::Grid), made(Shape::HeavyHex), made(Shape::Line));
    assert!(
        hex.0 > grid.0,
        "margin: heavy-hex {} grid {}",
        hex.0,
        grid.0
    );
    assert!(
        hex.1 > grid.1 + 0.2,
        "yield: heavy-hex {} grid {}",
        hex.1,
        grid.1
    );
    assert!(
        (hex.1 - line.1).abs() < 0.1,
        "yield: heavy-hex {} line {}",
        hex.1,
        line.1
    );
}

#[test]
fn a_chips_always_on_zz_lowers_the_success_of_every_shape() {
    // Without ZZ, every error is one the prediction counts, and some leave the answer alone: the
    // right answer comes up more often than predicted. The chip's own ZZ, always on between
    // neighbours, turns idle qubits' phases and lowers the right answer on every shape. (How far
    // below the prediction it then goes depends on how long each qubit idles, so on the exact
    // circuit the fitting makes; it is not asserted.)
    let program = crate::lang::compile(ROUND_TRIP).unwrap().circuit;
    for shape in Shape::ALL {
        let d = design(Layout::for_qubits(shape, 6).unwrap(), &weak()).unwrap();
        let (with_zz, without_zz, predicted, _) = run(&program, &d.device, 0b001101);
        assert!(
            without_zz > predicted,
            "{shape:?}: {without_zz} {predicted}"
        );
        assert!(with_zz < without_zz, "{shape:?}: {with_zz} {without_zz}");
    }
}
