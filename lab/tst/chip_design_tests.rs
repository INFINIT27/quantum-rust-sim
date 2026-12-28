//! Tests for `chip_design.rs`. Each test states its settings in full rather than relying on
//! `ChipSettings::default`, whose figures may change.

use quantum_sim::chip::constants::TYPICAL_TEMPERATURE_K;
use quantum_sim::chip::Collision;

use super::*;

/// A grid asked for 6 qubits, with 1.8 MHz couplers, −330 MHz anharmonicity, a 4.8–5.3 GHz band,
/// 60 kHz of ZZ allowed and 20 MHz of scatter.
fn grid() -> ChipSettings {
    ChipSettings {
        shape: Shape::Grid,
        qubits: 6,
        band_hz: [4.8e9, 5.3e9],
        anharmonicity_hz: -330e6,
        exchange_hz: 1.8e6,
        zz_budget_hz: 60e3,
        scatter_hz: 20e6,
    }
}

#[test]
fn the_chip_is_large_enough_for_the_program_and_for_what_was_asked() {
    let settings = grid();
    // Six asked for: a 2 × 3 grid, unless the program needs more.
    assert_eq!(settings.layout(4).unwrap().num_qubits(), 6);
    assert_eq!(settings.layout(9).unwrap().num_qubits(), 9);
    // The settings replace the typical figures; the rest stay.
    let spec = settings.spec().unwrap();
    assert_eq!(spec.exchange_hz, 1.8e6);
    assert_eq!(spec.zz_budget_hz, 60e3);
    assert_eq!(spec.band_hz, [4.8e9, 5.3e9]);
    assert_eq!(spec.temperature_k, TYPICAL_TEMPERATURE_K);
}

#[test]
fn the_design_window_shows_the_plan_the_library_makes_and_its_yield() {
    let settings = grid();
    let view = design_view(&settings, 4).unwrap();
    let direct = design(settings.layout(4).unwrap(), &settings.spec().unwrap()).unwrap();
    assert_eq!(view.design, direct);
    assert!(view.design.plan.check.collisions.is_empty());
    // A chip made exactly to plan always works; scattered, a share fails.
    let exact = ChipSettings {
        scatter_hz: 0.0,
        ..settings
    };
    assert_eq!(design_view(&exact, 4).unwrap().yield_fraction, 1.0);
    let rough = ChipSettings {
        scatter_hz: 60e6,
        ..settings
    };
    let y = design_view(&rough, 4).unwrap().yield_fraction;
    assert!(y > 0.0 && y < view.yield_fraction, "{y}");
}

#[test]
fn a_budget_below_the_least_zz_any_neighbours_can_have_has_no_plan() {
    // ZZ is never below 4g²/|α| = 4·(1.8 MHz)²/330 MHz = 39 kHz, so 30 kHz cannot be met.
    let tight = ChipSettings {
        zz_budget_hz: 30e3,
        ..grid()
    };
    assert!(matches!(
        design_view(&tight, 4),
        Err(Error::NoFrequencyPlan { .. })
    ));
}

#[test]
fn a_chip_as_made_collides_where_its_check_says_and_nowhere_else() {
    let settings = grid();
    let view = design_view(&settings, 6).unwrap();
    // Made exactly: the plan, with its check.
    let (frequencies, as_made) = made_chip(&view, 0.0, 1).unwrap();
    assert_eq!(frequencies, view.design.plan.frequencies_hz);
    assert_eq!(as_made, view.design.plan.check);
    // Made far off, some chips collide; each collision names a pair whose gap is truly closed:
    // the coupled pair's levels, or two qubits sharing a neighbour, less than g/0.1 apart.
    let mut collided = 0;
    for seed in 0..200 {
        let (f, c) = made_chip(&view, 60e6, seed).unwrap();
        for collision in &c.collisions {
            collided += 1;
            match *collision {
                Collision::Coupled { a, b, gap_hz, .. } => {
                    assert!(view.design.layout.coupled(a, b));
                    assert!(gap_hz < 1.8e6 / 0.1);
                }
                Collision::ThroughNeighbours {
                    a,
                    b,
                    coupling_hz,
                    gap_hz,
                } => {
                    assert!(!view.design.layout.coupled(a, b));
                    assert!((gap_hz - (f[a] - f[b]).abs()).abs() < 1e-3);
                    assert!(gap_hz < coupling_hz / 0.1);
                }
            }
        }
    }
    assert!(collided > 0);
}

#[test]
fn a_qubit_is_shaded_by_where_its_frequency_lies_in_the_band() {
    let band = [4.8e9, 5.3e9];
    assert_eq!(shade(4.8e9, band), 0.0);
    assert_eq!(shade(5.3e9, band), 1.0);
    assert!((shade(5.05e9, band) - 0.5).abs() < 1e-6);
    // A chip as made can land outside the band: clamped, not wrapped.
    assert_eq!(shade(4.7e9, band), 0.0);
    assert_eq!(shade(5.4e9, band), 1.0);
    assert_eq!(shade(5e9, [5e9, 5e9]), 0.5);
}
