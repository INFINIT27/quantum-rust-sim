use std::f64::consts::PI;

use super::*;
use crate::chip::Shape;
use crate::linalg::eigen_symmetric;
use crate::physics::excited_population;

/// The chip of `chip_tests.rs` with 2.5 MHz couplers and 100 kHz of ZZ allowed.
fn spec() -> ChipSpec {
    crate::chip::tests::spec(2.5e6, 100e3)
}

#[test]
fn coupled_qubits_collide_where_a_gap_closes_against_the_coupling() {
    let pair = Layout::line(2).unwrap();
    let s = spec();
    // A collision is a gap below g/0.1 = 25 MHz.
    let collides = |fa: f64, fb: f64| check(&pair, &s, &[fa, fb]).unwrap().collisions;
    for (fa, levels) in [
        (5.01e9, Levels::OneExcitation),  // Δ = 10 MHz
        (5.32e9, Levels::SecondOfFirst),  // Δ + α = −10 MHz: |11⟩ meets |20⟩
        (4.68e9, Levels::SecondOfSecond), // Δ − α = −10 MHz: |11⟩ meets |02⟩
    ] {
        let found = collides(fa, 5.0e9);
        assert_eq!(found.len(), 1, "{fa}");
        assert!(matches!(found[0], Collision::Coupled { levels: l, .. } if l == levels));
    }
    // 100 MHz apart: no collision, the ZZ of the physics layer, and a margin of 100 − 25 MHz (the
    // other gaps, |100 ∓ 330| MHz, are farther).
    let c = check(&pair, &s, &[5.1e9, 5.0e9]).unwrap();
    assert!(c.collisions.is_empty());
    let zz = zz_shift_hz(2.5e6, 5.1e9, 5.0e9, -330e6, -330e6).unwrap();
    assert_eq!(c.zz_hz, vec![Some(zz)]);
    assert_eq!(c.worst_zz_hz, zz.abs());
    assert!((c.margin_hz - 75e6).abs() < 1.0);
    assert_eq!(c.tightest, Some((0, 1)));
    // On a line of three whose ends are 30 MHz apart and each 150 MHz from the middle, the ends'
    // gap (30 MHz against a coupling through the middle of a few hundredths of a megahertz) is
    // the tightest, not either coupler's.
    let line = Layout::line(3).unwrap();
    let c = check(&line, &s, &[5.0e9, 5.165e9, 5.03e9]).unwrap();
    assert!(c.collisions.is_empty());
    assert_eq!(c.tightest, Some((0, 2)));
}

#[test]
fn qubits_sharing_a_neighbour_couple_through_it_as_eliminating_the_middle_gives() {
    // One excitation among a − m − b: H = [[fa, g, 0], [g, fm, g], [0, g, fb]], in MHz. Its two
    // levels near fa and fb, found exactly by Jacobi's method, split by √(δ² + 4J²), with δ their
    // detuning after each is pushed by g²/(f − fm). The ends are close enough to collide through
    // the middle, so `check` reports the J it worked out.
    let g = 2.5;
    let line = Layout::line(3).unwrap();
    for (fa, fb, fm) in [
        (5000.0, 5000.0, 5100.0),
        (5000.0, 5000.4, 4880.0),
        (5000.0, 4999.7, 5090.0),
    ] {
        let c = check(&line, &spec(), &[fa * 1e6, fm * 1e6, fb * 1e6]).unwrap();
        let [Collision::ThroughNeighbours {
            a: 0,
            b: 2,
            coupling_hz,
            ..
        }] = c.collisions[..]
        else {
            panic!("{:?}", c.collisions)
        };
        let j = coupling_hz / 1e6;
        let h = vec![vec![fa, g, 0.0], vec![g, fm, g], vec![0.0, g, fb]];
        let mut levels = eigen_symmetric(&h).unwrap().values;
        levels.sort_by(|x, y| (x - fa).abs().total_cmp(&(y - fa).abs()));
        let split = (levels[0] - levels[1]).abs();
        let delta = (fa + g * g / (fa - fm)) - (fb + g * g / (fb - fm));
        let predicted = (delta * delta + 4.0 * j * j).sqrt();
        // Fourth-order terms are (g/gap)² ≈ 1e-3 of these.
        assert!(
            (split - predicted).abs() < 2e-3 * predicted,
            "{split} {predicted}"
        );
    }
}

#[test]
fn colouring_keeps_every_pair_that_could_collide_apart_with_the_smallest_reach() {
    for shape in Shape::ALL {
        for n in [3, 5, 9, 12, 16] {
            let layout = Layout::for_qubits(shape, n).unwrap();
            let colours = colour(&layout);
            for &(a, b) in layout.couplers() {
                assert_ne!(colours[a], colours[b], "{shape:?} {n}");
            }
            for (a, b, _) in layout.next_nearest() {
                assert_ne!(colours[a], colours[b], "{shape:?} {n}");
            }
            // A qubit and its d neighbours need d + 1 colours.
            let degree = (0..layout.num_qubits())
                .map(|q| layout.neighbours(q).len())
                .max()
                .unwrap();
            assert!(colours.iter().max().unwrap() + 1 > degree);
        }
    }
    // A line, a ring and a heavy hexagon reach at most two colours across a coupler; a ring of
    // five is a pentagon whose pairs all share a neighbour or a coupler, so it needs five colours.
    for shape in [Shape::Line, Shape::Ring, Shape::HeavyHex] {
        let layout = Layout::for_qubits(shape, 27).unwrap();
        assert!(reach(&layout, &colour(&layout)) <= 2, "{shape:?}");
    }
    let pentagon = Layout::ring(5).unwrap();
    assert_eq!(colour(&pentagon).iter().max(), Some(&4));
}

#[test]
fn a_line_of_three_is_planned_as_far_apart_as_the_zz_budget_allows() {
    // Colours 0, 1, 2 along the line, so neighbours are one step s apart. With equal α the ZZ is
    // 4g²|α|/(α² − s²) for s < |α|, which reaches the 100 kHz budget at
    // s = √(α² − 4g²|α|/B) = √(1.089e17 − 8.25e16) Hz ≈ 162.5 MHz; the grid of 5 MHz gives 160.
    // The margin is then s − 25 MHz = 135 MHz (the other gap, |α| − s − 25 = 145, is wider).
    let line = Layout::line(3).unwrap();
    let p = plan(&line, &spec()).unwrap();
    let f = &p.frequencies_hz;
    assert!(((f[1] - f[0]).abs() - 160e6).abs() < 1.0, "{f:?}");
    assert!(((f[2] - f[1]).abs() - 160e6).abs() < 1.0, "{f:?}");
    assert!((p.check.margin_hz - 135e6).abs() < 1.0);
    assert!(p.check.worst_zz_hz <= 100e3);
    assert!(f.iter().all(|f| (4.8e9..=5.3e9).contains(f)));
    // Every shape is planned with no collision, within budget and band.
    for shape in Shape::ALL {
        let layout = Layout::for_qubits(shape, 12).unwrap();
        let p = plan(&layout, &spec()).unwrap();
        assert!(p.check.collisions.is_empty());
        assert!(p.check.margin_hz > 0.0 && p.check.worst_zz_hz <= 100e3);
    }
}

#[test]
fn a_budget_no_plan_meets_is_refused_with_the_best_any_plan_reaches() {
    let mut tight = spec();
    tight.zz_budget_hz = 1e3;
    match plan(&Layout::line(3).unwrap(), &tight) {
        Err(Error::NoFrequencyPlan { smallest_zz_hz }) => {
            // The smallest ZZ comes with the closest frequencies that do not collide: 25 MHz
            // apart is the edge of a collision (a margin of zero), where 4g²|α|/(α² − s²) =
            // 76.2 kHz. Never below 4g²/|α| = 75.8 kHz, its value with no detuning at all.
            let at_25 = 4.0 * 2.5e6f64.powi(2) * 330e6 / (330e6f64.powi(2) - 25e6f64.powi(2));
            assert!(
                (smallest_zz_hz - at_25).abs() < 1.0,
                "{smallest_zz_hz} {at_25}"
            );
        }
        other => panic!("{other:?}"),
    }
}

/// `∫ₐᵇ` of the Gaussian density of mean `mean` and spread `sd`, by Simpson's rule.
fn gaussian_mass(a: f64, b: f64, mean: f64, sd: f64) -> f64 {
    let density = |x: f64| (-(x - mean).powi(2) / (2.0 * sd * sd)).exp() / (sd * (2.0 * PI).sqrt());
    let n = 2000;
    let h = (b - a) / n as f64;
    let inner: f64 = (1..n)
        .map(|i| density(a + i as f64 * h) * if i % 2 == 1 { 4.0 } else { 2.0 })
        .sum();
    (density(a) + density(b) + inner) * h / 3.0
}

#[test]
fn the_yield_of_a_pair_is_the_gaussian_mass_outside_its_collisions() {
    // Two qubits planned 50 MHz apart, each made off by a Gaussian of 30 MHz: their detuning is
    // Gaussian with mean 50 and spread 30·√2 MHz, and the chip works unless it lands within 25 MHz
    // of 0, of 330 or of −330.
    let pair = Layout::line(2).unwrap();
    let (sigma, samples) = (30e6, 20_000);
    let y = fabrication_yield(&pair, &spec(), &[5.05e9, 5.0e9], sigma, samples, 7).unwrap();
    let sd = sigma * 2f64.sqrt();
    let lost: f64 = [0.0, 330e6, -330e6]
        .iter()
        .map(|c| gaussian_mass(c - 25e6, c + 25e6, 50e6, sd))
        .sum();
    let expected = 1.0 - lost;
    let standard_error = (expected * (1.0 - expected) / samples as f64).sqrt();
    assert!(
        (y - expected).abs() < 5.0 * standard_error,
        "{y} {expected}"
    );
    // No scatter, no loss; more scatter, less yield.
    let line = Layout::line(8).unwrap();
    let p = plan(&line, &spec()).unwrap();
    let at =
        |sigma: f64| fabrication_yield(&line, &spec(), &p.frequencies_hz, sigma, 2000, 3).unwrap();
    assert_eq!(at(0.0), 1.0);
    assert!(at(10e6) > at(30e6) && at(30e6) > at(60e6));
}

#[test]
fn a_planned_chip_is_a_device_whose_coupling_follows_from_its_frequencies() {
    let line = Layout::line(4).unwrap();
    let s = spec();
    let p = plan(&line, &s).unwrap();
    let d = device(&line, &s, &p.frequencies_hz).unwrap();
    assert_eq!(d.qubits.len(), 4);
    assert_eq!(d.links.len(), 3);
    for (link, zz) in d.links.iter().zip(&p.check.zz_hz) {
        assert!((link.zz_rad_per_s - 2.0 * PI * zz.unwrap()).abs() < 1e-9);
    }
    // Each qubit relaxes towards its own canonical population at its own frequency.
    for (q, f) in d.qubits.iter().zip(&p.frequencies_hz) {
        let expected = excited_population(*f, 0.05).unwrap();
        assert!((q.relaxation.excited_population() - expected).abs() < 1e-15);
    }
}

#[test]
fn a_chip_as_made_is_its_plan_off_by_gaussian_draws_of_the_scatter() {
    // Many chips of one qubit planned at 5 GHz and made 20 MHz off: the offsets average 0 and
    // their mean square is σ², each within five standard errors. A Gaussian's square has variance
    // 2σ⁴, so the mean square's standard error is σ²·√(2/N).
    let (sigma, n) = (20e6, 20_000);
    let offsets: Vec<f64> = (0..n)
        .map(|seed| made(&[5e9], sigma, seed).unwrap()[0] - 5e9)
        .collect();
    let mean = offsets.iter().sum::<f64>() / n as f64;
    let square = offsets.iter().map(|x| x * x).sum::<f64>() / n as f64;
    assert!(mean.abs() < 5.0 * sigma / (n as f64).sqrt(), "{mean}");
    let error = sigma * sigma * (2.0 / n as f64).sqrt();
    assert!((square - sigma * sigma).abs() < 5.0 * error, "{square}");
    // No scatter, the plan itself; the same seed, the same chip; a negative scatter refused.
    assert_eq!(made(&[5e9, 5.1e9], 0.0, 3).unwrap(), vec![5e9, 5.1e9]);
    assert_eq!(
        made(&[5e9], sigma, 9).unwrap(),
        made(&[5e9], sigma, 9).unwrap()
    );
    assert!(made(&[5e9], -1.0, 1).is_err());
}
