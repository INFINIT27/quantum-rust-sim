use super::*;

/// Whether every qubit can be reached from qubit 0 along couplers.
fn connected(layout: &Layout) -> bool {
    let n = layout.num_qubits();
    let mut seen = vec![false; n];
    let mut stack = vec![0];
    seen[0] = true;
    while let Some(q) = stack.pop() {
        for p in layout.neighbours(q) {
            if !seen[p] {
                seen[p] = true;
                stack.push(p);
            }
        }
    }
    seen.into_iter().all(|s| s)
}

/// Each qubit's number of neighbours.
fn degrees(layout: &Layout) -> Vec<usize> {
    (0..layout.num_qubits())
        .map(|q| layout.neighbours(q).len())
        .collect()
}

#[test]
fn each_shape_has_its_couplers_and_at_most_its_number_of_neighbours() {
    let line = Layout::line(6).unwrap();
    assert_eq!(line.couplers().len(), 5);
    assert_eq!(degrees(&line), [1, 2, 2, 2, 2, 1]);
    let ring = Layout::ring(6).unwrap();
    assert_eq!(ring.couplers().len(), 6);
    assert!(degrees(&ring).iter().all(|&d| d == 2));
    // A grid of r × c has r(c − 1) couplers along its rows and c(r − 1) down its columns.
    let grid = Layout::grid(3, 4).unwrap();
    assert_eq!(grid.couplers().len(), 3 * 3 + 4 * 2);
    assert_eq!(*degrees(&grid).iter().max().unwrap(), 4);
    for layout in [&line, &ring, &grid] {
        assert!(connected(layout));
    }
    // Neighbours sit one apart on the chip.
    for layout in [&line, &ring, &grid] {
        for &(a, b) in layout.couplers() {
            let [pa, pb] = [layout.positions()[a], layout.positions()[b]];
            let d = ((pa[0] - pb[0]).powi(2) + (pa[1] - pb[1]).powi(2)).sqrt();
            assert!((d - 1.0).abs() < 0.05, "{:?} {a} {b}: {d}", layout.shape());
        }
    }
}

#[test]
fn a_heavy_hexagon_is_loops_of_twelve_with_at_most_three_neighbours() {
    // Two chains of five with bridges at columns 0 and 4: one hexagon, a loop of twelve.
    let one = Layout::heavy_hex(2, 5).unwrap();
    assert_eq!(one.num_qubits(), 12);
    assert_eq!(one.couplers().len(), 12);
    assert!(degrees(&one).iter().all(|&d| d == 2));
    assert!(connected(&one));
    // Three chains of nine: bridges at 0, 4, 8 in the first gap and 2, 6 in the second, so 32
    // qubits, 3·8 + 2·5 = 34 couplers, and 34 − 32 + 1 = 3 loops (two hexagons below, one above,
    // offset by half a hexagon as a brick wall is).
    let bricks = Layout::heavy_hex(3, 9).unwrap();
    assert_eq!(bricks.num_qubits(), 32);
    assert_eq!(bricks.couplers().len(), 34);
    // Larger: connected, at most three neighbours, and every bridge (odd rows) has exactly two.
    for (chains, length) in [(3, 9), (4, 13), (5, 15)] {
        let layout = Layout::heavy_hex(chains, length).unwrap();
        assert!(connected(&layout), "{chains} × {length}");
        let d = degrees(&layout);
        assert!(d.iter().all(|&d| d <= 3));
        for (q, p) in layout.positions().iter().enumerate() {
            if p[1] as usize % 2 == 1 {
                assert_eq!(d[q], 2, "bridge {q}");
            }
        }
        // Loops of a connected graph: couplers − qubits + 1; each hexagon is one.
        let loops = layout.couplers().len() + 1 - layout.num_qubits();
        assert!(loops > 0);
    }
    // Three chains of seven: bridges at columns 0 and 4 in the first gap, 2 and 6 in the second.
    let three = Layout::heavy_hex(3, 7).unwrap();
    assert_eq!(three.num_qubits(), 3 * 7 + 2 + 2);
}

#[test]
fn the_smallest_layout_of_each_shape_has_enough_qubits() {
    for n in 1..=40 {
        for shape in Shape::ALL {
            let layout = Layout::for_qubits(shape, n).unwrap();
            assert!(layout.num_qubits() >= n, "{shape:?} {n}");
            assert_eq!(layout.shape(), shape);
            assert!(connected(&layout));
        }
        assert_eq!(Layout::for_qubits(Shape::Line, n).unwrap().num_qubits(), n);
    }
    // The squarest grid: 5 qubits on 2 × 3, 10 on 3 × 4.
    assert_eq!(Layout::for_qubits(Shape::Grid, 5).unwrap().num_qubits(), 6);
    assert_eq!(
        Layout::for_qubits(Shape::Grid, 10).unwrap().num_qubits(),
        12
    );
    assert_eq!(Shape::from_name("heavy-hex"), Some(Shape::HeavyHex));
    assert_eq!(Shape::from_name("star"), None);
}

#[test]
fn qubits_that_share_a_neighbour_are_found_with_every_neighbour_they_share() {
    let line = Layout::line(3).unwrap();
    assert_eq!(line.next_nearest(), vec![(0, 2, vec![1])]);
    // Across a square of four, two ways round.
    let square = Layout::grid(2, 2).unwrap();
    assert_eq!(
        square.next_nearest(),
        vec![(0, 3, vec![1, 2]), (1, 2, vec![0, 3])]
    );
    // In a triangle every pair is coupled, so none.
    assert!(Layout::ring(3).unwrap().next_nearest().is_empty());
}

#[test]
fn layouts_too_small_to_be_their_shape_are_refused() {
    assert!(Layout::line(0).is_err());
    assert!(Layout::ring(2).is_err());
    assert!(Layout::grid(0, 3).is_err());
    assert!(Layout::heavy_hex(3, 2).is_err());
    assert!(Layout::for_qubits(Shape::Grid, 0).is_err());
}
