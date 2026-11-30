//! A flow field to one target cell (step 7 of the port plan). Plain Rust, no Bevy systems: `swarm.rs` builds one
//! field per house target and steers the Spinners with it.
//!
//! The distance is a Dijkstra search out from the target over the free cells: 8 neighbours, 1 straight, √2
//! diagonal, no diagonal step past a blocked corner. A cell next to a blocked cell (or the map border) costs
//! `CLEARANCE_COST` more to enter, so lanes run through the middle of gaps. The direction of a cell is the downhill
//! slope of the distance, and a direction at a point is blended from the four nearest cell centres.

use std::cmp::Ordering;
use std::collections::BinaryHeap;

use bevy::math::{IVec2, Vec2};

/// Extra cost to enter a free cell that touches a blocked cell or the map border.
pub const CLEARANCE_COST: f32 = 0.5;
/// For the slope, a blocked side is this much above the cell and the other side (`FlowField::fall`), so the slope
/// next to a wall leans away from it.
const WALL_LIFT: f32 = 1.0;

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

/// Which cells block. Cells outside `size` block.
pub struct Blocked {
    size: IVec2,
    cells: Vec<bool>,
}

impl Blocked {
    pub fn new(size: IVec2, mut blocked: impl FnMut(IVec2) -> bool) -> Self {
        let mut cells = Vec::with_capacity((size.x * size.y).max(0) as usize);
        for y in 0..size.y {
            for x in 0..size.x {
                cells.push(blocked(IVec2::new(x, y)));
            }
        }
        Self { size, cells }
    }

    fn index(&self, cell: IVec2) -> Option<usize> {
        let inside = cell.x >= 0 && cell.y >= 0 && cell.x < self.size.x && cell.y < self.size.y;
        inside.then(|| (cell.y * self.size.x + cell.x) as usize)
    }

    pub fn get(&self, cell: IVec2) -> bool {
        self.index(cell).is_none_or(|i| self.cells[i])
    }

    fn touches_wall(&self, cell: IVec2) -> bool {
        NEIGHBOURS.iter().any(|n| self.get(cell + *n))
    }
}

/// The distance and the direction of each cell, to one target cell.
pub struct FlowField {
    size: IVec2,
    /// `None` for a blocked cell or a cell that cannot reach the target.
    distance: Vec<Option<f32>>,
    /// Unit vector downhill; `None` where the distance is `None` or the slope is flat (the target cell).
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

impl FlowField {
    /// The field to `target`. A blocked target gives a field with no values.
    pub fn build(blocked: &Blocked, target: IVec2) -> Self {
        let size = blocked.size;
        let count = blocked.cells.len();
        let cell_of = |i: usize| IVec2::new(i as i32 % size.x, i as i32 / size.x);
        let mut distance: Vec<Option<f32>> = vec![None; count];
        let mut heap = BinaryHeap::new();
        if let Some(start) = blocked.index(target).filter(|_| !blocked.get(target)) {
            distance[start] = Some(0.0);
            heap.push(Open {
                cost: 0.0,
                index: start,
            });
        }
        while let Some(Open { cost, index }) = heap.pop() {
            if distance[index].is_some_and(|d| cost > d) {
                continue;
            }
            let cell = cell_of(index);
            for step in NEIGHBOURS {
                let next = cell + step;
                if blocked.get(next) {
                    continue;
                }
                let diagonal = step.x != 0 && step.y != 0;
                if diagonal
                    && (blocked.get(cell + IVec2::new(step.x, 0))
                        || blocked.get(cell + IVec2::new(0, step.y)))
                {
                    continue;
                }
                let mut next_cost = cost
                    + if diagonal {
                        std::f32::consts::SQRT_2
                    } else {
                        1.0
                    };
                if blocked.touches_wall(next) {
                    next_cost += CLEARANCE_COST;
                }
                let Some(next_index) = blocked.index(next) else {
                    continue;
                };
                if distance[next_index].is_none_or(|d| next_cost < d) {
                    distance[next_index] = Some(next_cost);
                    heap.push(Open {
                        cost: next_cost,
                        index: next_index,
                    });
                }
            }
        }
        let mut field = Self {
            size,
            distance,
            direction: vec![None; count],
        };
        field.direction = (0..count).map(|i| field.slope(cell_of(i))).collect();
        field
    }

    pub fn distance(&self, cell: IVec2) -> Option<f32> {
        self.index(cell).and_then(|i| self.distance[i])
    }

    pub fn direction(&self, cell: IVec2) -> Option<Vec2> {
        self.index(cell).and_then(|i| self.direction[i])
    }

    fn index(&self, cell: IVec2) -> Option<usize> {
        let inside = cell.x >= 0 && cell.y >= 0 && cell.x < self.size.x && cell.y < self.size.y;
        inside.then(|| (cell.y * self.size.x + cell.x) as usize)
    }

    /// The fall from the cell at `cell - step` to the cell at `cell + step`, for the slope along one axis. A side
    /// without a distance (blocked, unreachable or outside) is `WALL_LIFT` above the higher of `here` and the other
    /// side, so the slope leans away from it and never into it. Both sides without a distance: no fall.
    fn fall(&self, cell: IVec2, step: IVec2, here: f32) -> f32 {
        match (self.distance(cell - step), self.distance(cell + step)) {
            (Some(back), Some(ahead)) => back - ahead,
            (None, Some(ahead)) => here.max(ahead) + WALL_LIFT - ahead,
            (Some(back), None) => back - (here.max(back) + WALL_LIFT),
            (None, None) => 0.0,
        }
    }

    /// Downhill unit vector of `cell` from central differences. Where the slope is flat (a ridge between two equal
    /// ways round an obstacle), the direction to the lowest neighbour.
    fn slope(&self, cell: IVec2) -> Option<Vec2> {
        let here = self.distance(cell)?;
        if here == 0.0 {
            return None;
        }
        let slope = Vec2::new(
            self.fall(cell, IVec2::X, here),
            self.fall(cell, IVec2::Y, here),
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

    /// The direction at `at`, in cells (cell (x, y) has its centre at (x + 0.5, y + 0.5)): the directions of the four
    /// nearest cell centres, weighted by nearness. Cells without a direction are left out. `None` when none of the
    /// four has one.
    pub fn sample(&self, at: Vec2) -> Option<Vec2> {
        let p = at - Vec2::splat(0.5);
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
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open(size: IVec2) -> Blocked {
        Blocked::new(size, |_| false)
    }

    fn rounded(value: Option<f32>) -> Option<f32> {
        value.map(|v| (v * 1000.0).round() / 1000.0)
    }

    #[test]
    fn distances_count_straight_and_diagonal_steps_plus_the_clearance_cost_at_the_border() {
        let field = FlowField::build(&open(IVec2::new(7, 5)), IVec2::new(3, 2));
        let r2 = std::f32::consts::SQRT_2;
        // Cells in columns 1 to 5 and rows 1 to 3 do not touch the border; the others do.
        assert_eq!(field.distance(IVec2::new(3, 2)), Some(0.0));
        assert_eq!(field.distance(IVec2::new(4, 2)), Some(1.0));
        assert_eq!(field.distance(IVec2::new(4, 3)), Some(r2));
        // One diagonal and one straight step.
        assert_eq!(
            rounded(field.distance(IVec2::new(1, 1))),
            rounded(Some(1.0 + r2))
        );
        // Two straight steps, the last onto a border cell.
        assert_eq!(field.distance(IVec2::new(3, 0)), Some(2.0 + CLEARANCE_COST));
        assert_eq!(field.distance(IVec2::new(6, 2)), Some(3.0 + CLEARANCE_COST));
    }

    #[test]
    fn no_diagonal_step_past_a_blocked_corner_and_a_wall_is_walked_around() {
        // 5 x 5, a wall at x = 2 from y = 0 to y = 3; the target is at (0, 0). The way from (4, 0) goes over the top
        // of the wall at y = 4.
        let blocked = Blocked::new(IVec2::new(5, 5), |c| c.x == 2 && c.y <= 3);
        let field = FlowField::build(&blocked, IVec2::new(0, 0));
        assert_eq!(field.distance(IVec2::new(2, 1)), None, "a blocked cell");
        // (1, 3) to (2, 4) is a diagonal past the wall top (2, 3): not allowed. So (2, 4) is reached from (1, 4).
        let at_1_4 = field.distance(IVec2::new(1, 4)).unwrap();
        let at_2_4 = field.distance(IVec2::new(2, 4)).unwrap();
        assert_eq!(at_2_4, at_1_4 + 1.0 + CLEARANCE_COST);
        // The far side is reachable, and further than the near side.
        assert!(field.distance(IVec2::new(4, 0)).unwrap() > at_2_4);
    }

    #[test]
    fn a_closed_pocket_has_no_distance_and_no_direction() {
        // A ring of blocked cells round (5, 5) in a 9 x 9 grid.
        let blocked = Blocked::new(IVec2::new(9, 9), |c| {
            (c.x - 5).abs().max((c.y - 5).abs()) == 1
        });
        let field = FlowField::build(&blocked, IVec2::new(0, 0));
        assert_eq!(field.distance(IVec2::new(5, 5)), None);
        assert_eq!(field.direction(IVec2::new(5, 5)), None);
        assert_eq!(field.sample(Vec2::new(5.5, 5.5)), None);
        assert!(field.distance(IVec2::new(8, 8)).is_some());
    }

    #[test]
    fn a_blocked_target_gives_no_values() {
        let blocked = Blocked::new(IVec2::new(4, 4), |c| c == IVec2::new(1, 1));
        let field = FlowField::build(&blocked, IVec2::new(1, 1));
        assert!((0..4).all(|x| (0..4).all(|y| field.distance(IVec2::new(x, y)).is_none())));
    }

    #[test]
    fn the_direction_points_downhill_towards_the_target_in_each_direction() {
        let field = FlowField::build(&open(IVec2::new(11, 11)), IVec2::new(5, 5));
        for (cell, expected) in [
            (IVec2::new(8, 5), Vec2::NEG_X),
            (IVec2::new(2, 5), Vec2::X),
            (IVec2::new(5, 8), Vec2::NEG_Y),
            (IVec2::new(5, 2), Vec2::Y),
        ] {
            let direction = field.direction(cell).unwrap();
            assert!(direction.distance(expected) < 1e-5, "{cell}: {direction}");
        }
        let diagonal = field.direction(IVec2::new(7, 7)).unwrap();
        assert!(
            diagonal.distance(Vec2::new(-1.0, -1.0).normalize()) < 1e-5,
            "{diagonal}"
        );
        assert_eq!(
            field.direction(IVec2::new(5, 5)),
            None,
            "the target cell is flat"
        );
        // A target in a corner: the border lifts one side, but the target cell still has no direction.
        let corner = FlowField::build(&open(IVec2::new(6, 6)), IVec2::ZERO);
        assert_eq!(corner.direction(IVec2::ZERO), None);
        assert!(
            corner
                .direction(IVec2::new(1, 0))
                .unwrap()
                .distance(Vec2::NEG_X)
                < 0.5
        );
    }

    #[test]
    fn next_to_a_wall_the_direction_leans_away_from_it() {
        // A wall along y = 3 (x 0 to 9) in a 12 x 8 grid, the target at (10, 1) past its end. The cells at y = 2 run
        // along the wall; their slope leans down, away from it.
        let blocked = Blocked::new(IVec2::new(12, 8), |c| c.y == 3 && c.x <= 9);
        let field = FlowField::build(&blocked, IVec2::new(10, 1));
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
        let blocked = Blocked::new(IVec2::new(10, 4), |c| c.y == 0 || c.y == 3);
        let field = FlowField::build(&blocked, IVec2::new(9, 1));
        let low = field.direction(IVec2::new(4, 1)).unwrap();
        let high = field.direction(IVec2::new(4, 2)).unwrap();
        assert!(
            low.x > 0.9 && low.y > 0.2,
            "row 1 leans up, away from y = 0: {low}"
        );
        assert!(
            high.x > 0.8 && high.y < -0.3,
            "row 2 leans down, away from y = 3: {high}"
        );
    }

    #[test]
    fn a_sample_blends_the_four_nearest_centres_and_skips_cells_without_a_direction() {
        let field = FlowField::build(&open(IVec2::new(11, 11)), IVec2::new(5, 5));
        // At a cell centre the sample is that cell's direction.
        let centre = field.sample(Vec2::new(8.5, 5.5)).unwrap();
        assert!(centre.distance(Vec2::NEG_X) < 1e-5);
        // Halfway between (8, 5) and (8, 6), the blend of the two.
        let between = field.sample(Vec2::new(8.5, 6.0)).unwrap();
        let expected = (field.direction(IVec2::new(8, 5)).unwrap()
            + field.direction(IVec2::new(8, 6)).unwrap())
        .normalize();
        assert!(between.distance(expected) < 1e-5, "{between} vs {expected}");
        // Next to the target cell, which has no direction, the others still give one.
        let near = field.sample(Vec2::new(6.0, 5.5)).unwrap();
        assert!(near.distance(Vec2::NEG_X) < 1e-5, "{near}");
    }
}
