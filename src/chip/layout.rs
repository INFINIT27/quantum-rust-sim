//! Where the qubits sit and which of them are wired together.
//!
//! A chip's qubits are fixed in place, and a coupler (a capacitor between two qubits) is what
//! lets two of them interact. So a layout is a graph, qubits and couplers, with a place on the
//! chip for each qubit, for drawing. The shapes here:
//!
//! - **Line:** `0 − 1 − … − (n−1)`. Every qubit has at most two neighbours.
//! - **Ring:** a line whose ends are joined, so no qubit is at an end.
//! - **Grid:** rows and columns, each qubit joined to the ones beside it, up to four.
//! - **Heavy hexagon:** horizontal chains of qubits, joined by single *bridge* qubits between
//!   neighbouring chains, every fourth column, the columns shifted by two from one gap to the
//!   next. Each closed loop is a hexagon with a qubit on each corner and one on each side (twelve
//!   qubits: five along each chain and the two bridges). No qubit has more than three neighbours.
//!
//! What the number of neighbours costs and buys: more neighbours mean shorter paths between qubits
//! (fewer swaps when a program is fitted), but more pairs whose frequencies must be kept apart
//! (see `plan.rs`), in the same band of frequencies. The heavy hexagon gives up some connection to
//! keep that number at three.

use crate::error::Error;

/// A chip's shape, for building a layout of a given size.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Shape {
    /// A line.
    Line,
    /// A ring.
    Ring,
    /// A grid of rows and columns.
    Grid,
    /// The heavy hexagon.
    HeavyHex,
}

impl Shape {
    /// Every shape, in order of how many neighbours a qubit can have, then the heavy hexagon.
    pub const ALL: [Shape; 4] = [Shape::Line, Shape::Ring, Shape::Grid, Shape::HeavyHex];

    /// Its name: `line`, `ring`, `grid` or `heavy-hex`.
    pub fn name(self) -> &'static str {
        match self {
            Shape::Line => "line",
            Shape::Ring => "ring",
            Shape::Grid => "grid",
            Shape::HeavyHex => "heavy-hex",
        }
    }

    /// The shape of that name, if there is one.
    pub fn from_name(name: &str) -> Option<Shape> {
        Shape::ALL.into_iter().find(|s| s.name() == name)
    }
}

/// Qubits, the couplers between them, and where each sits.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    shape: Shape,
    couplers: Vec<(usize, usize)>,
    positions: Vec<[f64; 2]>,
}

impl Layout {
    /// A line of `n` qubits. Errors if `n` is 0.
    pub fn line(n: usize) -> Result<Layout, Error> {
        at_least("qubits", n, 1)?;
        Ok(Layout {
            shape: Shape::Line,
            couplers: (1..n).map(|q| (q - 1, q)).collect(),
            positions: (0..n).map(|q| [q as f64, 0.0]).collect(),
        })
    }

    /// A ring of `n` qubits, one apart around a circle. Errors if `n` is below 3.
    pub fn ring(n: usize) -> Result<Layout, Error> {
        at_least("qubits", n, 3)?;
        // A circle of circumference n puts neighbours one apart (along the arc).
        let radius = n as f64 / std::f64::consts::TAU;
        Ok(Layout {
            shape: Shape::Ring,
            couplers: (0..n).map(|q| (q, (q + 1) % n)).collect(),
            positions: (0..n)
                .map(|q| {
                    let angle = std::f64::consts::TAU * q as f64 / n as f64;
                    [radius * angle.cos(), radius * angle.sin()]
                })
                .collect(),
        })
    }

    /// A grid of `rows × cols` qubits, numbered row by row. Errors if either is 0.
    pub fn grid(rows: usize, cols: usize) -> Result<Layout, Error> {
        at_least("rows", rows, 1)?;
        at_least("cols", cols, 1)?;
        let at = |r: usize, c: usize| r * cols + c;
        let mut couplers = Vec::new();
        for r in 0..rows {
            for c in 0..cols {
                if c + 1 < cols {
                    couplers.push((at(r, c), at(r, c + 1)));
                }
                if r + 1 < rows {
                    couplers.push((at(r, c), at(r + 1, c)));
                }
            }
        }
        Ok(Layout {
            shape: Shape::Grid,
            couplers,
            positions: (0..rows * cols)
                .map(|q| [(q % cols) as f64, (q / cols) as f64])
                .collect(),
        })
    }

    /// The heavy hexagon: `chains` chains of `length` qubits, with a bridge qubit between chains
    /// `r` and `r + 1` at every column `j` with `j ≡ 0 (mod 4)` for even `r`, `j ≡ 2` for odd
    /// (see the module documentation). Numbered chain by chain, each gap's bridges after the chain
    /// above it. Errors if either is 0, or if there are three chains or more and `length` is below
    /// 3, which would leave the gaps with odd `r` without a bridge.
    pub fn heavy_hex(chains: usize, length: usize) -> Result<Layout, Error> {
        at_least("chains", chains, 1)?;
        at_least("length", length, if chains >= 3 { 3 } else { 1 })?;
        let mut couplers = Vec::new();
        let mut positions = Vec::new();
        let mut previous: Vec<usize> = Vec::new();
        for r in 0..chains {
            let chain: Vec<usize> = (0..length).map(|j| positions.len() + j).collect();
            for (j, _) in chain.iter().enumerate() {
                positions.push([j as f64, 2.0 * r as f64]);
            }
            couplers.extend(chain.windows(2).map(|w| (w[0], w[1])));
            if r > 0 {
                // The bridges of the gap above this chain were placed just before it.
                let offset = if (r - 1) % 2 == 0 { 0 } else { 2 };
                let bridges: Vec<usize> = (offset..length).step_by(4).collect();
                let first_bridge = chain[0] - bridges.len();
                for (k, &j) in bridges.iter().enumerate() {
                    couplers.push((previous[j], first_bridge + k));
                    couplers.push((first_bridge + k, chain[j]));
                }
            }
            if r + 1 < chains {
                let offset = if r % 2 == 0 { 0 } else { 2 };
                for j in (offset..length).step_by(4) {
                    positions.push([j as f64, 2.0 * r as f64 + 1.0]);
                }
            }
            previous = chain;
        }
        Ok(Layout {
            shape: Shape::HeavyHex,
            couplers,
            positions,
        })
    }

    /// The smallest layout of `shape` with at least `n` qubits: a line or ring of `n` (a ring at
    /// least 3), the squarest grid, and the heavy hexagon of two chains or more with the fewest
    /// qubits (the squarest of those). Errors if `n` is 0.
    pub fn for_qubits(shape: Shape, n: usize) -> Result<Layout, Error> {
        at_least("qubits", n, 1)?;
        match shape {
            Shape::Line => Layout::line(n),
            Shape::Ring => Layout::ring(n.max(3)),
            Shape::Grid => {
                let cols = (1..=n).find(|c| c * c >= n).expect("n·n ≥ n");
                Layout::grid(n.div_ceil(cols), cols)
            }
            Shape::HeavyHex => {
                let count = |chains: usize, length: usize| {
                    let bridges: usize = (0..chains - 1)
                        .map(|r| {
                            let offset = if r % 2 == 0 { 0 } else { 2 };
                            (offset..length).step_by(4).count()
                        })
                        .sum();
                    chains * length + bridges
                };
                let chains_max = if n >= 2 { n.div_ceil(2).max(2) } else { 1 };
                let mut best: Option<(usize, usize, usize, usize)> = None;
                for chains in (if n >= 2 { 2 } else { 1 })..=chains_max {
                    let shortest = if chains >= 3 { 3 } else { 1 };
                    let Some(length) = (shortest..=n).find(|&l| count(chains, l) >= n) else {
                        continue;
                    };
                    let size = count(chains, length);
                    let squareness = length.abs_diff(2 * chains - 1);
                    let candidate = (size, squareness, chains, length);
                    if best.is_none_or(|b| (candidate.0, candidate.1) < (b.0, b.1)) {
                        best = Some(candidate);
                    }
                }
                let (_, _, chains, length) = best.expect("two chains of n always fit");
                Layout::heavy_hex(chains, length)
            }
        }
    }

    /// Its shape.
    pub fn shape(&self) -> Shape {
        self.shape
    }

    /// How many qubits it has.
    pub fn num_qubits(&self) -> usize {
        self.positions.len()
    }

    /// Its couplers, each a pair of qubits.
    pub fn couplers(&self) -> &[(usize, usize)] {
        &self.couplers
    }

    /// Where each qubit sits, `[x, y]`, in units of the spacing of neighbouring qubits.
    pub fn positions(&self) -> &[[f64; 2]] {
        &self.positions
    }

    /// The qubits coupled to `q`, in increasing order.
    pub fn neighbours(&self, q: usize) -> Vec<usize> {
        let mut out: Vec<usize> = self
            .couplers
            .iter()
            .filter_map(|&(a, b)| {
                if a == q {
                    Some(b)
                } else if b == q {
                    Some(a)
                } else {
                    None
                }
            })
            .collect();
        out.sort_unstable();
        out
    }

    /// Whether `a` and `b` share a coupler.
    pub fn coupled(&self, a: usize, b: usize) -> bool {
        self.couplers
            .iter()
            .any(|&(x, y)| (x, y) == (a, b) || (x, y) == (b, a))
    }

    /// Every pair of qubits that are not coupled but share a neighbour, `a < b`, with the
    /// neighbours they share (a pair across a grid's square shares two).
    pub fn next_nearest(&self) -> Vec<(usize, usize, Vec<usize>)> {
        let n = self.num_qubits();
        let neighbours: Vec<Vec<usize>> = (0..n).map(|q| self.neighbours(q)).collect();
        let mut out = Vec::new();
        for a in 0..n {
            for b in a + 1..n {
                if self.coupled(a, b) {
                    continue;
                }
                let shared: Vec<usize> = neighbours[a]
                    .iter()
                    .copied()
                    .filter(|m| neighbours[b].contains(m))
                    .collect();
                if !shared.is_empty() {
                    out.push((a, b, shared));
                }
            }
        }
        out
    }
}

/// `Ok` if `value ≥ min`, else an `OutOfRange` error naming it.
fn at_least(name: &'static str, value: usize, min: usize) -> Result<(), Error> {
    if value < min {
        return Err(Error::OutOfRange {
            name,
            value: value as f64,
            min: min as f64,
            max: f64::INFINITY,
        });
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../tst/chip/layout_tests.rs"]
mod tests;
