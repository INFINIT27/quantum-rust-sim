use super::*;

#[test]
fn breadth_first_search_finds_the_distance_on_a_line_a_ring_and_a_grid() {
    let n = 7;
    let line_chip = Topology::new(n, &line(n)).unwrap();
    let ring_chip = Topology::new(n, &ring(n)).unwrap();
    for a in 0..n {
        for b in 0..n {
            let along = a.abs_diff(b);
            assert_eq!(line_chip.distance(a, b), Some(along));
            // Round a ring either way, whichever is shorter.
            assert_eq!(ring_chip.distance(a, b), Some(along.min(n - along)));
        }
    }
    let (rows, cols) = (3, 4);
    let grid_chip = Topology::new(rows * cols, &grid(rows, cols)).unwrap();
    for a in 0..rows * cols {
        for b in 0..rows * cols {
            // Steps along rows and columns: the Manhattan distance.
            let manhattan = (a / cols).abs_diff(b / cols) + (a % cols).abs_diff(b % cols);
            assert_eq!(grid_chip.distance(a, b), Some(manhattan));
        }
    }
    assert_eq!(grid_chip.neighbours(5), &[1, 4, 6, 9]);
}

#[test]
fn a_shortest_path_is_a_chain_of_neighbours_as_long_as_the_distance() {
    let chip = Topology::new(12, &grid(3, 4)).unwrap();
    for a in 0..12 {
        for b in 0..12 {
            let path = chip.path(a, b).unwrap();
            assert_eq!(path.first(), Some(&a));
            assert_eq!(path.last(), Some(&b));
            assert_eq!(path.len() - 1, chip.distance(a, b).unwrap());
            for step in path.windows(2) {
                assert!(chip.neighbours(step[0]).contains(&step[1]));
            }
        }
    }
}

#[test]
fn qubits_with_no_path_between_them_are_not_connected() {
    // Two separate pairs: 0 − 1 and 2 − 3.
    let chip = Topology::new(4, &[(0, 1), (3, 2)]).unwrap();
    assert_eq!(chip.distance(0, 3), None);
    assert_eq!(chip.path(0, 3), Err(Error::NotConnected(0, 3)));
    assert_eq!(
        Topology::new(2, &[(0, 2)]),
        Err(Error::QubitOutOfRange {
            qubit: 2,
            num_qubits: 2
        })
    );
    assert_eq!(Topology::new(2, &[(1, 1)]), Err(Error::RepeatedQubit(1)));
}
