//! Flow fields: the distance from every cell of a grid to one target cell, and the downhill direction at any point
//! (`dev-docs/extensions/flow-fields.md`, adr-x66). Plain Rust, no systems: the game builds a field when its
//! blocked cells change and reads it each frame. `steering.rs` has the parts a game adds on top for a swarm.
//!
//! - The distance is a Dijkstra search out from the target over the free cells: 8 neighbours, 1 straight and √2
//!   diagonal, no diagonal step past a blocked corner. A free cell that touches a blocked cell or the grid border
//!   costs `FlowTuning::clearance_cost` more to enter, so the shortest ways run through the middle of gaps.
//! - The direction of a cell is the downhill slope from central differences. A blocked side counts as
//!   `FlowTuning::wall_lift` above the higher of the cell and the side opposite, so next to a wall the slope leans
//!   away from it and never into it. A flat slope (a ridge between two equal ways) points to the lowest neighbour.
//! - A direction at a world point is blended from the four nearest cell centres.

use std::cmp::Ordering;
use std::collections::BinaryHeap;

use bevy::math::{IVec2, Vec2};

use crate::cell_area::CellGrid;

/// The game's values for building a field.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlowTuning {
    /// Extra cost to enter a free cell that touches a blocked cell or the grid border. 0 gives plain shortest ways.
    pub clearance_cost: f32,
    /// How far a blocked side counts above the cell, for the slope. Larger leans away from walls more.
    pub wall_lift: f32,
}

/// Feet exactly on a cell line are looked up this share of a cell to each side (`FlowField::distance_at`).
const NUDGE: f32 = 1.0 / 64.0;

const NEIGHBOURS: [IVec2; 8] = [
    IVec2::new(1, 0),
    IVec2::new(-1, 0),
    IVec2::new(0, 1),
    IVec2::new(0, -1),
    IVec2::new(1, 1),
    IVec2::new(-1, 1),
    IVec2::new(1, -1),
    IVec2::new(-1, -1),
];

/// The distance and the direction of each cell of a grid, to one target cell. Cell (0, 0) has its bottom left
/// corner at `origin`, as in `CellArea`.
#[derive(Clone, Debug)]
pub struct FlowField {
    origin: Vec2,
    cell_size: f32,
    size: IVec2,
    /// `None` for a blocked cell or a cell that cannot reach the target.
    distance: Vec<Option<f32>>,
    /// Unit vector downhill; `None` where the distance is `None`, and at the target.
    direction: Vec<Option<Vec2>>,
}

#[derive(PartialEq)]
struct Open {
    cost: f32,
    index: usize,
}

impl Eq for Open {}

impl Ord for Open {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .cost
            .total_cmp(&self.cost)
            .then(other.index.cmp(&self.index))
    }
}

impl PartialOrd for Open {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// True when `cell` blocks: filled in `grid`, or outside it.
fn blocks(grid: &CellGrid, cell: IVec2) -> bool {
    let inside = cell.cmpge(IVec2::ZERO).all() && cell.cmplt(grid.size()).all();
    !inside || grid.get(cell)
}

impl FlowField {
    /// The field to `target` over `blocked` (filled cells block, and so does everything outside the grid). A
    /// blocked target gives a field with no values.
    pub fn build(
        blocked: &CellGrid,
        target: IVec2,
        origin: Vec2,
        cell_size: f32,
        tuning: FlowTuning,
    ) -> Self {
        let size = blocked.size();
        let count = (size.x * size.y).max(0) as usize;
        let mut field = Self {
            origin,
            cell_size,
            size,
            distance: vec![None; count],
            direction: vec![None; count],
        };
        let cell_of = |i: usize| IVec2::new(i as i32 % size.x, i as i32 / size.x);
        let touches_wall = |cell: IVec2| NEIGHBOURS.iter().any(|n| blocks(blocked, cell + *n));
        let mut heap = BinaryHeap::new();
        if let Some(start) = field.index(target).filter(|_| !blocks(blocked, target)) {
            field.distance[start] = Some(0.0);
            heap.push(Open {
                cost: 0.0,
                index: start,
            });
        }
        while let Some(Open { cost, index }) = heap.pop() {
            if field.distance[index].is_some_and(|d| cost > d) {
                continue;
            }
            let cell = cell_of(index);
            for step in NEIGHBOURS {
                let next = cell + step;
                if blocks(blocked, next) {
                    continue;
                }
                let diagonal = step.x != 0 && step.y != 0;
                if diagonal
                    && (blocks(blocked, cell + IVec2::new(step.x, 0))
                        || blocks(blocked, cell + IVec2::new(0, step.y)))
                {
                    continue;
                }
                let mut next_cost = cost
                    + if diagonal {
                        std::f32::consts::SQRT_2
                    } else {
                        1.0
                    };
                if touches_wall(next) {
                    next_cost += tuning.clearance_cost;
                }
                let Some(next_index) = field.index(next) else {
                    continue;
                };
                if field.distance[next_index].is_none_or(|d| next_cost < d) {
                    field.distance[next_index] = Some(next_cost);
                    heap.push(Open {
                        cost: next_cost,
                        index: next_index,
                    });
                }
            }
        }
        field.direction = (0..count)
            .map(|i| field.slope(cell_of(i), tuning.wall_lift))
            .collect();
        field
    }

    /// The grid size in cells.
    pub fn size(&self) -> IVec2 {
        self.size
    }

    /// The cell that holds the world point `at`.
    pub fn cell_at(&self, at: Vec2) -> IVec2 {
        ((at - self.origin) / self.cell_size).floor().as_ivec2()
    }

    /// The world position of the centre of `cell`.
    pub fn cell_centre(&self, cell: IVec2) -> Vec2 {
        self.origin + (cell.as_vec2() + 0.5) * self.cell_size
    }

    /// The distance of `cell` to the target, in steps (plus the clearance costs). `None` when blocked, outside the
    /// grid or cut off from the target.
    pub fn distance(&self, cell: IVec2) -> Option<f32> {
        self.index(cell).and_then(|i| self.distance[i])
    }

    /// The downhill unit vector of `cell`. `None` where the distance is `None`, and at the target.
    pub fn direction(&self, cell: IVec2) -> Option<Vec2> {
        self.index(cell).and_then(|i| self.direction[i])
    }

    /// The distance at the world point `at`. Feet pushed against a wall or the grid border stand exactly on a cell
    /// line, which belongs to the blocked cell (or is outside); then the best free cell a hair's width away counts.
    pub fn distance_at(&self, at: Vec2) -> Option<f32> {
        self.distance(self.cell_at(at)).or_else(|| {
            NEIGHBOURS
                .iter()
                .filter_map(|n| {
                    self.distance(self.cell_at(at + n.as_vec2() * NUDGE * self.cell_size))
                })
                .min_by(f32::total_cmp)
        })
    }

    /// The direction at the world point `at`: the directions of the four nearest cell centres, weighted by nearness.
    /// Cells without a direction are left out. `None` when none of the four has one.
    pub fn sample(&self, at: Vec2) -> Option<Vec2> {
        let p = (at - self.origin) / self.cell_size - Vec2::splat(0.5);
        let base = p.floor();
        let t = p - base;
        let base = base.as_ivec2();
        let mut sum = Vec2::ZERO;
        let mut weight = 0.0;
        for (dx, dy, w) in [
            (0, 0, (1.0 - t.x) * (1.0 - t.y)),
            (1, 0, t.x * (1.0 - t.y)),
            (0, 1, (1.0 - t.x) * t.y),
            (1, 1, t.x * t.y),
        ] {
            if let Some(direction) = self.direction(base + IVec2::new(dx, dy)) {
                sum += direction * w;
                weight += w;
            }
        }
        if weight <= 0.0 {
            return None;
        }
        sum.try_normalize()
    }

    fn index(&self, cell: IVec2) -> Option<usize> {
        let inside = cell.cmpge(IVec2::ZERO).all() && cell.cmplt(self.size).all();
        inside.then(|| (cell.y * self.size.x + cell.x) as usize)
    }

    /// The fall along one axis, from `cell - step` to `cell + step` (module docs).
    fn fall(&self, cell: IVec2, step: IVec2, here: f32, lift: f32) -> f32 {
        match (self.distance(cell - step), self.distance(cell + step)) {
            (Some(back), Some(ahead)) => back - ahead,
            (None, Some(ahead)) => here.max(ahead) + lift - ahead,
            (Some(back), None) => back - (here.max(back) + lift),
            (None, None) => 0.0,
        }
    }

    fn slope(&self, cell: IVec2, lift: f32) -> Option<Vec2> {
        let here = self.distance(cell)?;
        if here == 0.0 {
            return None;
        }
        let slope = Vec2::new(
            self.fall(cell, IVec2::X, here, lift),
            self.fall(cell, IVec2::Y, here, lift),
        );
        if let Some(direction) = slope.try_normalize() {
            return Some(direction);
        }
        NEIGHBOURS
            .iter()
            .filter_map(|n| self.distance(cell + *n).map(|d| (d, *n)))
            .filter(|(d, _)| *d < here)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .and_then(|(_, n)| n.as_vec2().try_normalize())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const R2: f32 = std::f32::consts::SQRT_2;

    fn grid(size: IVec2, blocked: impl Fn(IVec2) -> bool) -> CellGrid {
        let mut grid = CellGrid::new(size);
        for y in 0..size.y {
            for x in 0..size.x {
                let cell = IVec2::new(x, y);
                grid.set(cell, blocked(cell));
            }
        }
        grid
    }

    fn tuning(clearance_cost: f32, wall_lift: f32) -> FlowTuning {
        FlowTuning {
            clearance_cost,
            wall_lift,
        }
    }

    /// A field with cells of 1 at the world origin, so world points are cell coordinates.
    fn unit_field(blocked: &CellGrid, target: IVec2, tuning: FlowTuning) -> FlowField {
        FlowField::build(blocked, target, Vec2::ZERO, 1.0, tuning)
    }

    fn close(value: Option<f32>, expected: f32) -> bool {
        value.is_some_and(|v| (v - expected).abs() < 1e-5)
    }

    #[test]
    fn distances_count_straight_and_diagonal_steps_plus_the_clearance_cost_at_the_border() {
        for cost in [0.0, 0.25, 3.0] {
            let field = unit_field(
                &CellGrid::new(IVec2::new(7, 5)),
                IVec2::new(3, 2),
                tuning(cost, 1.0),
            );
            // Cells in columns 1 to 5 and rows 1 to 3 do not touch the border; the others do.
            assert_eq!(field.distance(IVec2::new(3, 2)), Some(0.0));
            assert!(close(field.distance(IVec2::new(4, 2)), 1.0), "{cost}");
            assert!(close(field.distance(IVec2::new(4, 3)), R2), "{cost}");
            assert!(close(field.distance(IVec2::new(1, 1)), 1.0 + R2), "{cost}");
            assert!(
                close(field.distance(IVec2::new(3, 0)), 2.0 + cost),
                "{cost}"
            );
            assert!(
                close(field.distance(IVec2::new(6, 2)), 3.0 + cost),
                "{cost}"
            );
        }
    }

    #[test]
    fn no_diagonal_step_past_a_blocked_corner_and_a_wall_is_walked_around() {
        // 5 x 5, a wall at x = 2 from y = 0 to y = 3; the target at (0, 0). The way to the far side goes over the
        // top of the wall at y = 4.
        let blocked = grid(IVec2::new(5, 5), |c| c.x == 2 && c.y <= 3);
        let field = unit_field(&blocked, IVec2::ZERO, tuning(0.5, 1.0));
        assert_eq!(field.distance(IVec2::new(2, 1)), None, "a blocked cell");
        // (1, 3) to (2, 4) is a diagonal past the wall top (2, 3): not allowed. So (2, 4) comes from (1, 4).
        let at_1_4 = field.distance(IVec2::new(1, 4)).unwrap();
        let at_2_4 = field.distance(IVec2::new(2, 4)).unwrap();
        assert!(close(Some(at_2_4), at_1_4 + 1.5));
        assert!(field.distance(IVec2::new(4, 0)).unwrap() > at_2_4);
    }

    #[test]
    fn a_closed_pocket_has_no_distance_and_no_direction() {
        let blocked = grid(IVec2::new(9, 9), |c| {
            (c.x - 5).abs().max((c.y - 5).abs()) == 1
        });
        let field = unit_field(&blocked, IVec2::ZERO, tuning(0.5, 1.0));
        assert_eq!(field.distance(IVec2::new(5, 5)), None);
        assert_eq!(field.direction(IVec2::new(5, 5)), None);
        assert_eq!(field.sample(Vec2::new(5.5, 5.5)), None);
        assert!(field.distance(IVec2::new(8, 8)).is_some_and(|d| d > 8.0));
    }

    #[test]
    fn a_blocked_target_gives_no_values() {
        let blocked = grid(IVec2::new(4, 4), |c| c == IVec2::new(1, 1));
        let field = unit_field(&blocked, IVec2::new(1, 1), tuning(0.5, 1.0));
        assert!((0..4).all(|x| (0..4).all(|y| field.distance(IVec2::new(x, y)).is_none())));
    }

    #[test]
    fn the_direction_points_downhill_towards_the_target_in_each_direction() {
        let field = unit_field(
            &CellGrid::new(IVec2::new(11, 11)),
            IVec2::new(5, 5),
            tuning(0.5, 1.0),
        );
        for (cell, expected) in [
            (IVec2::new(8, 5), Vec2::NEG_X),
            (IVec2::new(2, 5), Vec2::X),
            (IVec2::new(5, 8), Vec2::NEG_Y),
            (IVec2::new(5, 2), Vec2::Y),
            (IVec2::new(7, 7), Vec2::new(-1.0, -1.0).normalize()),
        ] {
            let direction = field.direction(cell).unwrap();
            assert!(direction.distance(expected) < 1e-5, "{cell}: {direction}");
        }
        assert_eq!(field.direction(IVec2::new(5, 5)), None, "the target");
        // A target in a corner: the border lifts one side, but the target still has no direction.
        let corner = unit_field(
            &CellGrid::new(IVec2::new(6, 6)),
            IVec2::ZERO,
            tuning(0.25, 1.0),
        );
        assert_eq!(corner.direction(IVec2::ZERO), None);
        let beside = corner.direction(IVec2::new(1, 0)).unwrap();
        assert!(beside.x < -0.9 && beside.y > 0.0, "{beside}");
    }

    #[test]
    fn next_to_a_wall_the_direction_leans_away_from_it() {
        // A wall along y = 3 (x 0 to 9), the target at (10, 1) past its end. The cells at y = 2 run along it.
        let blocked = grid(IVec2::new(12, 8), |c| c.y == 3 && c.x <= 9);
        let field = unit_field(&blocked, IVec2::new(10, 1), tuning(0.25, 1.0));
        let direction = field.direction(IVec2::new(4, 2)).unwrap();
        assert!(
            direction.x > 0.5,
            "along the wall, to the target: {direction}"
        );
        assert!(direction.y < 0.0, "away from the wall above: {direction}");
    }

    #[test]
    fn in_a_corridor_two_cells_wide_each_row_leans_away_from_its_own_wall() {
        // Walls at y = 0 and y = 3, the target at the right end of row 1. Both rows touch a wall, so the clearance
        // cost is the same for both; only the wall lift makes them lean.
        let blocked = grid(IVec2::new(10, 4), |c| c.y == 0 || c.y == 3);
        for lift in [1.0, 2.0] {
            let field = unit_field(&blocked, IVec2::new(9, 1), tuning(0.25, lift));
            let low = field.direction(IVec2::new(4, 1)).unwrap();
            let high = field.direction(IVec2::new(4, 2)).unwrap();
            assert!(
                low.x > 0.5 && low.y > 0.2,
                "lift {lift}: row 1 leans up: {low}"
            );
            assert!(
                high.x > 0.5 && high.y < -0.3,
                "lift {lift}: row 2 leans down: {high}"
            );
        }
    }

    #[test]
    fn a_sample_blends_the_four_nearest_centres_and_skips_cells_without_a_direction() {
        // Cells of 8 with the origin at (-40, 12).
        let origin = Vec2::new(-40.0, 12.0);
        let field = FlowField::build(
            &CellGrid::new(IVec2::new(11, 11)),
            IVec2::new(5, 5),
            origin,
            8.0,
            tuning(0.5, 1.0),
        );
        let at = |x: f32, y: f32| origin + Vec2::new(x, y) * 8.0;
        assert_eq!(field.cell_at(at(8.5, 5.5)), IVec2::new(8, 5));
        assert_eq!(field.cell_centre(IVec2::new(8, 5)), at(8.5, 5.5));
        let centre = field.sample(at(8.5, 5.5)).unwrap();
        assert!(centre.distance(Vec2::NEG_X) < 1e-5);
        let between = field.sample(at(8.5, 6.0)).unwrap();
        let expected = (field.direction(IVec2::new(8, 5)).unwrap()
            + field.direction(IVec2::new(8, 6)).unwrap())
        .normalize();
        assert!(between.distance(expected) < 1e-5, "{between} vs {expected}");
        // Next to the target, which has no direction, the others still give one.
        let near = field.sample(at(6.0, 5.5)).unwrap();
        assert!(near.distance(Vec2::NEG_X) < 1e-5, "{near}");
    }

    #[test]
    fn feet_on_the_line_of_a_wall_or_the_grid_border_read_the_free_cell_beside_it() {
        // 4 x 3 cells of 16, column 2 blocked, the target in cell (0, 0); the origin is not at zero.
        let origin = Vec2::new(-100.0, 40.0);
        let blocked = grid(IVec2::new(4, 3), |c| c.x == 2);
        let field = FlowField::build(&blocked, IVec2::ZERO, origin, 16.0, tuning(0.5, 1.0));
        let at = |x: f32, y: f32| origin + Vec2::new(x, y) * 16.0;
        // On the line between free (1, 1) and blocked (2, 1).
        assert_eq!(
            field.distance_at(at(2.0, 1.5)),
            field.distance(IVec2::new(1, 1))
        );
        // On the top border, above (1, 2).
        assert_eq!(
            field.distance_at(at(1.5, 3.0)),
            field.distance(IVec2::new(1, 2))
        );
        // On both at once: the top right corner of (1, 2).
        assert_eq!(
            field.distance_at(at(2.0, 3.0)),
            field.distance(IVec2::new(1, 2))
        );
        // Inside a free cell: that cell, not a lower neighbour.
        assert_eq!(
            field.distance_at(at(1.5, 1.5)),
            field.distance(IVec2::new(1, 1))
        );
        assert!(field.distance(IVec2::new(1, 1)).is_some());
        // Deep in the blocked column: none.
        assert_eq!(field.distance_at(at(2.5, 1.5)), None);
    }
}
