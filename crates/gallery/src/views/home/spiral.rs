//! The curls the position pad draws while nobody holds it.

use totemui::Point;

use crate::views::consoles::motion::round;

/// How long it takes from one corner of the path to the next, in milliseconds.
const INTERVAL: f64 = 200.0;

pub struct Spiral {
    /// Out along the recorded movement, and back along its mirror image.
    path: Vec<Point>,
    elapsed: f64,
    /// How long a point stays.
    lasts: f64,
    recorded: Vec<(Point, f64)>,
}

impl Spiral {
    /// Start where the movement `seed` ends.
    pub fn new(seed: &[Point]) -> Self {
        // Round the far corner, then trace the same curls on the way back.
        let mut path = seed.to_vec();
        path.push(Point::new(50.0, 41.0));
        let back: Vec<Point> = path.iter().map(|at| Point::new(-at.x, -at.y)).collect();
        path.extend(back);
        let time = |index: usize| index as f64 * INTERVAL;
        let lasts = time(seed.len().saturating_sub(1));
        Self {
            path,
            elapsed: lasts,
            lasts,
            recorded: seed
                .iter()
                .enumerate()
                .map(|(index, at)| (*at, time(index)))
                .collect(),
        }
    }

    fn at(&self, ms: f64) -> Point {
        let phase = ms / INTERVAL;
        let corner = phase.floor();
        let part = phase - corner;
        let corner = corner as usize;
        let a = self.path[corner % self.path.len()];
        let b = self.path[(corner + 1) % self.path.len()];
        let between = |a: f64, b: f64| round(a + (b - a) * part);
        Point::new(between(a.x, b.x), between(a.y, b.y))
    }

    /// Let time pass. Returns the trail once its tip has moved.
    ///
    /// Only the tip is new. A recorded point stays where it is until it is too old.
    pub fn advance(&mut self, ms: f64) -> Option<Vec<Point>> {
        self.elapsed += ms;
        let tip = self.at(self.elapsed);
        if self.recorded.last().is_some_and(|(last, _)| *last == tip) {
            return None;
        }
        let oldest = self.elapsed - self.lasts;
        self.recorded.retain(|(_, time)| *time >= oldest);
        self.recorded.push((tip, self.elapsed));
        Some(self.recorded.iter().map(|(at, _)| *at).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seed() -> Vec<Point> {
        [(-40.0, -20.0), (0.0, 0.0), (20.0, 10.0), (39.0, 41.0)]
            .map(Point::from)
            .into()
    }

    #[test]
    fn leaves_the_trail_in_place_as_the_tip_moves() {
        let mut spiral = Spiral::new(&seed());
        let trail = spiral.advance(100.0).unwrap();
        assert_eq!(trail[..3], seed()[1..]);
        assert_eq!(trail[3], Point::new(45.0, 41.0));
        assert_eq!(spiral.advance(0.0), None);
    }

    #[test]
    fn comes_back_to_where_it_began() {
        let mut spiral = Spiral::new(&seed());
        let lap = spiral.path.len() as f64 * INTERVAL;
        assert_eq!(spiral.at(300.0), spiral.at(300.0 + lap));
        for _ in 0..500 {
            spiral.advance(1000.0 / 15.0);
        }
        let inside = |at: &Point| at.x.abs() <= 50.0 && at.y.abs() <= 50.0;
        assert!(spiral.recorded.iter().all(|(at, _)| inside(at)));
        assert!(spiral.recorded.len() <= 11);
    }
}
