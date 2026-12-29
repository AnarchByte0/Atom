//! O(1) spatial hash grid for proximity lookup on large SFU servers (500+ players).
//! Coordinates are stored in millimeters (matching Atom's integer spatial ABI).

use rustc_hash::FxHashMap;

/// Chunk-aligned cell size: 16 blocks = 16,000 mm.
pub const DEFAULT_CELL_SIZE_MM: i32 = 16_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PeerPos {
    cell: (i32, i32, i32),
    x_mm: i32,
    y_mm: i32,
    z_mm: i32,
}

/// 3D spatial hash grid mapping player `sender_id`s into chunk-sized cells.
#[derive(Debug)]
pub struct SpatialHashGrid {
    cell_size_mm: i32,
    cells: FxHashMap<(i32, i32, i32), Vec<u16>>,
    positions: FxHashMap<u16, PeerPos>,
}

impl Default for SpatialHashGrid {
    fn default() -> Self {
        Self::new(DEFAULT_CELL_SIZE_MM)
    }
}

impl SpatialHashGrid {
    pub fn new(cell_size_mm: i32) -> Self {
        Self {
            cell_size_mm: cell_size_mm.max(1),
            cells: FxHashMap::default(),
            positions: FxHashMap::default(),
        }
    }

    #[inline]
    fn cell_of(&self, x_mm: i32, y_mm: i32, z_mm: i32) -> (i32, i32, i32) {
        (
            x_mm.div_euclid(self.cell_size_mm),
            y_mm.div_euclid(self.cell_size_mm),
            z_mm.div_euclid(self.cell_size_mm),
        )
    }

    /// Inserts or updates a peer's 3D position in millimeters, moving cells only when needed.
    pub fn update(&mut self, id: u16, x_mm: i32, y_mm: i32, z_mm: i32) {
        let new_cell = self.cell_of(x_mm, y_mm, z_mm);
        if let Some(prev) = self.positions.get_mut(&id) {
            if prev.cell != new_cell {
                let old_cell = prev.cell;
                if let Some(bucket) = self.cells.get_mut(&old_cell) {
                    if let Some(pos) = bucket.iter().position(|&p| p == id) {
                        bucket.swap_remove(pos);
                    }
                    if bucket.is_empty() {
                        self.cells.remove(&old_cell);
                    }
                }
                self.cells.entry(new_cell).or_default().push(id);
                prev.cell = new_cell;
            }
            prev.x_mm = x_mm;
            prev.y_mm = y_mm;
            prev.z_mm = z_mm;
            return;
        }
        self.cells.entry(new_cell).or_default().push(id);
        self.positions.insert(
            id,
            PeerPos {
                cell: new_cell,
                x_mm,
                y_mm,
                z_mm,
            },
        );
    }

    /// Removes a peer from the grid and prunes empty cells.
    pub fn remove(&mut self, id: u16) {
        let Some(prev) = self.positions.remove(&id) else {
            return;
        };
        if let Some(bucket) = self.cells.get_mut(&prev.cell) {
            if let Some(pos) = bucket.iter().position(|&p| p == id) {
                bucket.swap_remove(pos);
            }
            if bucket.is_empty() {
                self.cells.remove(&prev.cell);
            }
        }
    }

    /// Returns all peer IDs within `radius_mm` (Euclidean 3D distance) of `(x_mm, y_mm, z_mm)`.
    pub fn query_radius(&self, x_mm: i32, y_mm: i32, z_mm: i32, radius_mm: i32, out: &mut Vec<u16>) {
        out.clear();
        if radius_mm < 0 || self.positions.is_empty() {
            return;
        }
        let r_sq = (radius_mm as i64) * (radius_mm as i64);
        let min_cx = (x_mm.saturating_sub(radius_mm)).div_euclid(self.cell_size_mm);
        let max_cx = (x_mm.saturating_add(radius_mm)).div_euclid(self.cell_size_mm);
        let min_cy = (y_mm.saturating_sub(radius_mm)).div_euclid(self.cell_size_mm);
        let max_cy = (y_mm.saturating_add(radius_mm)).div_euclid(self.cell_size_mm);
        let min_cz = (z_mm.saturating_sub(radius_mm)).div_euclid(self.cell_size_mm);
        let max_cz = (z_mm.saturating_add(radius_mm)).div_euclid(self.cell_size_mm);

        for cx in min_cx..=max_cx {
            for cy in min_cy..=max_cy {
                for cz in min_cz..=max_cz {
                    let Some(bucket) = self.cells.get(&(cx, cy, cz)) else {
                        continue;
                    };
                    for &id in bucket {
                        if let Some(p) = self.positions.get(&id) {
                            let dx = p.x_mm as i64 - x_mm as i64;
                            let dy = p.y_mm as i64 - y_mm as i64;
                            let dz = p.z_mm as i64 - z_mm as i64;
                            if dx * dx + dy * dy + dz * dz <= r_sq {
                                out.push(id);
                            }
                        }
                    }
                }
            }
        }
    }

    /// Number of tracked peers.
    pub fn len(&self) -> usize {
        self.positions.len()
    }

    pub fn is_empty(&self) -> bool {
        self.positions.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spatial_grid_transitions_queries_and_removes() {
        let mut grid = SpatialHashGrid::default();
        grid.update(1, 0, 64_000, 0);
        grid.update(2, 10_000, 64_000, 0);
        grid.update(3, 80_000, 64_000, 0);
        assert_eq!(grid.len(), 3);

        let mut out = Vec::new();
        grid.query_radius(0, 64_000, 0, 15_000, &mut out);
        out.sort_unstable();
        assert_eq!(out, vec![1, 2]);

        // Move peer 3 across cells into range of peer 1
        grid.update(3, -5_000, 64_000, 0);
        grid.query_radius(0, 64_000, 0, 15_000, &mut out);
        out.sort_unstable();
        assert_eq!(out, vec![1, 2, 3]);

        // Remove peer 2
        grid.remove(2);
        assert_eq!(grid.len(), 2);
        grid.query_radius(0, 64_000, 0, 15_000, &mut out);
        out.sort_unstable();
        assert_eq!(out, vec![1, 3]);
    }
}
