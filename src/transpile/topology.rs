//! The shape of a chip: which qubits are wired to which, and how far apart any two are.
//!
//! On a superconducting chip, a two-qubit gate needs a physical coupling between its two qubits,
//! a capacitor or a coupler on the die. Each qubit has only a few neighbours, so the chip is a
//! graph: qubits are its nodes and couplings its edges (a [`crate::noise::Link`] in a device).
//! Common shapes are a line, a ring, and a grid (each inside qubit with four neighbours).
//!
//! # Distance on the graph
//!
//! Two qubits `d` edges apart need `d − 1` swaps before a gate can join them (`route.rs`), so the
//! back-end needs every distance. Breadth-first search finds them from one qubit: visit its
//! neighbours (distance 1), then their unvisited neighbours (distance 2), and so on. A qubit is
//! first reached along a shortest path, since every path of length `d` passes through a qubit at
//! distance `d − 1`, which was visited in the round before. Recording who reached each qubit
//! (its parent) gives a shortest path back. Running it from every qubit costs `n·(n + edges)`.
//!
//! Neighbours are visited in increasing order, so the paths found never depend on the order the
//! links were listed in.

use std::collections::VecDeque;

use crate::error::Error;

/// The edges of a line `0 − 1 − … − (n−1)`.
pub fn line(n: usize) -> Vec<(usize, usize)> {
    (1..n).map(|q| (q - 1, q)).collect()
}

/// The edges of a ring: a line with its two ends joined (for `n ≥ 3`).
pub fn ring(n: usize) -> Vec<(usize, usize)> {
    let mut edges = line(n);
    if n >= 3 {
        edges.push((n - 1, 0));
    }
    edges
}

/// The edges of a grid of `rows × cols` qubits, numbered row by row: qubit `r·cols + c` joined to
/// its right and lower neighbours.
pub fn grid(rows: usize, cols: usize) -> Vec<(usize, usize)> {
    let mut edges = Vec::new();
    for r in 0..rows {
        for c in 0..cols {
            let q = r * cols + c;
            if c + 1 < cols {
                edges.push((q, q + 1));
            }
            if r + 1 < rows {
                edges.push((q, q + cols));
            }
        }
    }
    edges
}

/// A chip's graph, with the distance and a shortest path between every pair of qubits.
#[derive(Clone, Debug, PartialEq)]
pub struct Topology {
    /// Each qubit's neighbours, in increasing order.
    neighbours: Vec<Vec<usize>>,
    /// `distance[a][b]`: the fewest edges from `a` to `b`; `usize::MAX` if none joins them.
    distance: Vec<Vec<usize>>,
    /// `parent[a][b]`: the qubit before `b` on a shortest path from `a`.
    parent: Vec<Vec<usize>>,
}

impl Topology {
    /// The graph of `num_qubits` qubits joined by `edges` (each in either order). Errors if an
    /// edge names a qubit that does not exist or joins a qubit to itself.
    pub fn new(num_qubits: usize, edges: &[(usize, usize)]) -> Result<Topology, Error> {
        let mut neighbours = vec![Vec::new(); num_qubits];
        for &(a, b) in edges {
            for q in [a, b] {
                if q >= num_qubits {
                    return Err(Error::QubitOutOfRange {
                        qubit: q,
                        num_qubits,
                    });
                }
            }
            if a == b {
                return Err(Error::RepeatedQubit(a));
            }
            neighbours[a].push(b);
            neighbours[b].push(a);
        }
        for list in &mut neighbours {
            list.sort_unstable();
            list.dedup();
        }
        let (mut distance, mut parent) = (Vec::new(), Vec::new());
        for start in 0..num_qubits {
            let (d, p) = breadth_first(&neighbours, start);
            distance.push(d);
            parent.push(p);
        }
        Ok(Topology {
            neighbours,
            distance,
            parent,
        })
    }

    /// How many qubits.
    pub fn num_qubits(&self) -> usize {
        self.neighbours.len()
    }

    /// `q`'s neighbours, in increasing order.
    pub fn neighbours(&self, q: usize) -> &[usize] {
        &self.neighbours[q]
    }

    /// The fewest edges from `a` to `b`, or `None` if no path joins them.
    pub fn distance(&self, a: usize, b: usize) -> Option<usize> {
        Some(self.distance[a][b]).filter(|&d| d != usize::MAX)
    }

    /// A shortest path from `a` to `b`, both included. Errors if none joins them.
    pub fn path(&self, a: usize, b: usize) -> Result<Vec<usize>, Error> {
        if self.distance(a, b).is_none() {
            return Err(Error::NotConnected(a, b));
        }
        let mut path = vec![b];
        while *path.last().unwrap() != a {
            path.push(self.parent[a][*path.last().unwrap()]);
        }
        path.reverse();
        Ok(path)
    }
}

/// Distances and parents from `start`, by breadth-first search. See the module documentation.
fn breadth_first(neighbours: &[Vec<usize>], start: usize) -> (Vec<usize>, Vec<usize>) {
    let n = neighbours.len();
    let (mut distance, mut parent) = (vec![usize::MAX; n], vec![start; n]);
    distance[start] = 0;
    let mut queue = VecDeque::from([start]);
    while let Some(q) = queue.pop_front() {
        for &next in &neighbours[q] {
            if distance[next] == usize::MAX {
                distance[next] = distance[q] + 1;
                parent[next] = q;
                queue.push_back(next);
            }
        }
    }
    (distance, parent)
}

#[cfg(test)]
#[path = "../../tst/transpile/topology_tests.rs"]
mod tests;
