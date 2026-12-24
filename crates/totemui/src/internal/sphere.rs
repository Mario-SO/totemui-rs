//! Places on Earth, and where they land on a plot of whole pixels.

use std::f64::consts::PI;
use std::sync::LazyLock;

use crate::countries::{COUNTRIES, Country};
use crate::internal::position::Pixel;
use crate::internal::trace::round;
use crate::internal::world::RUNS;
use crate::types::{LatLon, Point};

/// How a [`Globe`](crate::Globe) shows the world.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GlobeProjection {
    /// As a ball, seen from far away.
    #[default]
    Globe,
    /// As a map with straight meridians and parallels.
    Flat,
}

/// A plot, and the place in the middle of it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct View {
    pub(crate) projection: GlobeProjection,
    pub(crate) width: i32,
    pub(crate) height: i32,
    pub(crate) center: LatLon,
}

/// The flat map leaves out the poles, which it would stretch the most.
const NORTH: f64 = 84.0;
pub(crate) const FLAT_SPAN: f64 = 140.0;

const COLUMNS: usize = 360;
const ROWS: usize = 180;

/// A code for every degree: 0 is water, 1 is land outside the list, n + 2 is `COUNTRIES[n]`.
static WORLD: LazyLock<Vec<u8>> = LazyLock::new(|| {
    let digit = |byte: u8| {
        u32::from(match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            _ => 63,
        })
    };
    let mut world = Vec::with_capacity(COLUMNS * ROWS);
    for &[a, b, c] in RUNS.as_bytes().as_chunks::<3>().0 {
        let run = digit(a) << 12 | digit(b) << 6 | digit(c);
        world.extend(std::iter::repeat_n(
            (run >> 10) as u8,
            (run & 1023) as usize,
        ));
    }
    world
});

fn code_at(LatLon { lat, lon }: LatLon) -> u8 {
    let row = (90.0 - lat).floor().clamp(0.0, (ROWS - 1) as f64) as usize;
    let column = (lon + 180.0).floor().rem_euclid(COLUMNS as f64) as usize;
    WORLD[row * COLUMNS + column]
}

pub(crate) fn country_at(place: LatLon) -> Option<&'static Country> {
    COUNTRIES.get(usize::from(code_at(place)).checked_sub(2)?)
}

/// Longitude from -180 up to 180. It rounds as the original does, because cells of a flat map lie
/// right on the borders between degrees.
pub(crate) fn wrap(lon: f64) -> f64 {
    ((lon + 180.0) % 360.0 + 360.0) % 360.0 - 180.0
}

/// The globe leaves a small margin inside its square, as the outer ring of a scope does.
pub(crate) fn globe_radius(width: i32) -> i32 {
    width * 57 / 128
}

impl View {
    /// Where a place lands, or nothing when it is out of sight.
    pub(crate) fn project(&self, LatLon { lat, lon }: LatLon) -> Option<Pixel> {
        let (width, height) = (f64::from(self.width), f64::from(self.height));
        if self.projection == GlobeProjection::Flat {
            let x = round((wrap(lon - self.center.lon) + 180.0) / 360.0 * width);
            let y = round((NORTH - lat) / FLAT_SPAN * height);
            let x = x.min(self.width - 1);
            return (0..self.height).contains(&y).then_some(Pixel { x, y });
        }
        let radius = f64::from(globe_radius(self.width));
        let (sin, cos) = self.center.lat.to_radians().sin_cos();
        let (sin_lat, cos_lat) = lat.to_radians().sin_cos();
        let (sin_lon, cos_lon) = (lon - self.center.lon).to_radians().sin_cos();
        if sin * sin_lat + cos * cos_lat * cos_lon <= 0.02 {
            return None;
        }
        let x = round(width / 2.0 + radius * cos_lat * sin_lon);
        let y = round(width / 2.0 - radius * (cos * sin_lat - sin * cos_lat * cos_lon));
        (y < self.height).then_some(Pixel { x, y })
    }

    /// The place under a point, with positive `y` down, and how near it is: from 0 at the rim of
    /// the globe to 1 at its center.
    pub(crate) fn unproject(&self, Point { x, y }: Point) -> Option<(LatLon, f64)> {
        let (width, height) = (f64::from(self.width), f64::from(self.height));
        if self.projection == GlobeProjection::Flat {
            let lat = NORTH - y / height * FLAT_SPAN;
            let lon = wrap(x / width * 360.0 - 180.0 + self.center.lon);
            return Some((LatLon { lat, lon }, 1.0));
        }
        let radius = f64::from(globe_radius(self.width));
        let (x, y) = ((x - width / 2.0) / radius, (width / 2.0 - y) / radius);
        let flat = x * x + y * y;
        if flat >= 1.0 {
            return None;
        }
        let depth = (1.0 - flat).sqrt();
        let (sin, cos) = self.center.lat.to_radians().sin_cos();
        let lat = (y * cos + depth * sin).clamp(-1.0, 1.0).asin().to_degrees();
        let lon = x.atan2(depth * cos - y * sin).to_degrees();
        let lon = wrap(self.center.lon + lon);
        Some((LatLon { lat, lon }, depth))
    }

    /// Visit the cells of land that show, by their column and row.
    pub(crate) fn land(
        &self,
        cell: i32,
        region: Option<&Country>,
        mut visit: impl FnMut(i32, i32, Ink),
    ) {
        let half = f64::from(cell) / 2.0;
        let columns = (self.width + cell - 1) / cell;
        let rows = (self.height + cell - 1) / cell;
        for row in 0..rows {
            for column in 0..columns {
                let x = f64::from(column * cell) + half;
                let y = f64::from(row * cell) + half;
                let Some((place, depth)) = self.unproject(Point { x, y }) else {
                    continue;
                };
                if code_at(place) == 0 {
                    continue;
                }
                let lit = region.is_some() && country_at(place) == region;
                let ink = if lit {
                    Ink::Region
                } else if depth < 0.38 {
                    Ink::Rim
                } else {
                    Ink::Land
                };
                visit(column, row, ink);
            }
        }
    }

    /// The shortest way from one place to another, as pixels, broken where it leaves the plot.
    pub(crate) fn route(&self, from: LatLon, to: LatLon) -> Vec<Vec<Pixel>> {
        let vector = |LatLon { lat, lon }: LatLon| {
            let (sin, cos) = lat.to_radians().sin_cos();
            let lon = lon.to_radians();
            [cos * lon.cos(), cos * lon.sin(), sin]
        };
        let (a, b) = (vector(from), vector(to));
        let cosine: f64 = a.iter().zip(b).map(|(a, b)| a * b).sum();
        let angle = cosine.clamp(-1.0, 1.0).acos();
        // Every route between opposite ends of the globe is equally short, so none is drawn.
        if angle < 1e-6 || PI - angle < 1e-6 {
            return Vec::new();
        }
        let count = (angle.to_degrees() / 3.0).ceil().max(2.0) as i32;
        let mut pieces = vec![Vec::<Pixel>::new()];
        for step in 0..=count {
            let along = f64::from(step) / f64::from(count);
            let (p, q) = (((1.0 - along) * angle).sin(), (along * angle).sin());
            let [x, y, z] = std::array::from_fn(|axis| a[axis] * p + b[axis] * q);
            let place = LatLon {
                lat: z.atan2(x.hypot(y)).to_degrees(),
                lon: y.atan2(x).to_degrees(),
            };
            let Some(pixel) = self.project(place) else {
                pieces.push(Vec::new());
                continue;
            };
            // A jump across half the flat map is its edge.
            let last = pieces.last().and_then(|piece| piece.last());
            if last.is_some_and(|last| 2 * (pixel.x - last.x).abs() > self.width) {
                pieces.push(Vec::new());
            }
            if let Some(piece) = pieces.last_mut() {
                piece.push(pixel);
            }
        }
        pieces.retain(|piece| piece.len() > 1);
        pieces
    }
}

/// How a cell of land is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ink {
    /// Solid.
    Land,
    /// Every other cell, where the globe curves away.
    Rim,
    /// In the color of the lit country.
    Region,
}

/// How far apart two places are, in degrees on the map.
pub(crate) fn distance(a: LatLon, b: LatLon) -> f64 {
    (b.lat - a.lat).hypot(wrap(b.lon - a.lon))
}

/// The length of a step of [`ease`], in milliseconds.
const STEP: f64 = 1000.0 / 15.0;

/// Where a turn is after some milliseconds: about a third of the way there with every fifteenth of
/// a second, and all the way once it is close.
pub(crate) fn ease(from: LatLon, to: LatLon, ms: f64) -> LatLon {
    if distance(from, to) < 1.0 {
        return to;
    }
    let share = 1.0 - 0.68_f64.powf(ms / STEP);
    LatLon {
        lat: from.lat + (to.lat - from.lat) * share,
        lon: wrap(from.lon + wrap(to.lon - from.lon) * share),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn globe(width: i32, height: i32, lat: f64, lon: f64) -> View {
        View {
            projection: GlobeProjection::Globe,
            width,
            height,
            center: LatLon { lat, lon },
        }
    }

    fn flat(width: i32, height: i32, lon: f64) -> View {
        View {
            projection: GlobeProjection::Flat,
            ..globe(width, height, 0.0, lon)
        }
    }

    fn country(id: &str) -> Option<&'static Country> {
        COUNTRIES.iter().find(|country| country.id == id)
    }

    #[test]
    fn the_world_has_a_code_for_every_degree_and_a_cell_for_every_country() {
        assert_eq!(WORLD.len(), COLUMNS * ROWS);
        for index in 0..COUNTRIES.len() {
            assert!(WORLD.contains(&(index as u8 + 2)), "{index}");
        }
    }

    /// Land, rim and region cells, as the original counts them for the same views.
    #[test]
    fn draws_as_many_cells_as_the_original() {
        let count = |view: View, cell, region: Option<&str>| {
            let mut count = [0; 3];
            view.land(cell, region.and_then(country), |_, _, ink| {
                count[ink as usize] += 1;
            });
            count
        };
        assert_eq!(count(globe(184, 184, 20.0, 0.0), 3, None), [857, 142, 0]);
        let egypt = globe(256, 256, 26.2 * 0.6, 29.4);
        assert_eq!(count(egypt, 3, Some("EGY")), [1825, 178, 33]);
        assert_eq!(count(globe(200, 80, 0.0, 10.0), 3, None), [481, 83, 0]);
        assert_eq!(count(flat(360, 140, 0.0), 4, Some("BRA")), [922, 0, 44]);
        assert_eq!(count(flat(256, 100, 120.0), 3, None), [888, 0, 0]);
    }

    #[test]
    fn places_land_on_pixels_and_come_back() {
        let view = globe(256, 256, 20.0, 0.0);
        let at = |lat, lon| view.project(LatLon { lat, lon });
        assert_eq!(at(20.0, 0.0), Some(Pixel { x: 128, y: 128 }));
        assert_eq!(at(40.4, -3.7), Some(Pixel { x: 122, y: 88 }));
        assert_eq!(at(-20.0, 180.0), None);
        let (place, depth) = view.unproject(Point::new(178.0, 108.0)).unwrap();
        assert!((place.lat - 27.795_208).abs() < 1e-5);
        assert!((place.lon - 29.722_659).abs() < 1e-5);
        assert!((depth - 0.881_393).abs() < 1e-5);
        assert_eq!(country_at(place).unwrap().id, "EGY");
        assert!(view.unproject(Point::new(2.0, 2.0)).is_none());
        // A horizon cuts off what is below it.
        let horizon = globe(200, 80, 0.0, 10.0);
        assert!(horizon.project(LatLon::new(-20.0, 10.0)).is_none());
    }

    #[test]
    fn a_route_over_the_edge_of_the_map_comes_back_on_the_other_side() {
        let view = flat(360, 140, 0.0);
        let pieces = view.route(LatLon::new(35.0, 140.0), LatLon::new(37.0, -122.0));
        let ends = pieces
            .iter()
            .map(|piece| (piece[0], *piece.last().unwrap()));
        assert_eq!(
            ends.collect::<Vec<_>>(),
            [
                (Pixel { x: 320, y: 49 }, Pixel { x: 359, y: 37 }),
                (Pixel { x: 4, y: 36 }, Pixel { x: 58, y: 47 }),
            ]
        );
        assert_eq!(pieces[0].len() + pieces[1].len(), 27);
        let opposite = view.route(LatLon::new(0.0, 0.0), LatLon::new(0.0, 180.0));
        assert!(opposite.is_empty());
    }

    #[test]
    fn a_turn_takes_the_short_way_and_arrives() {
        let (from, to) = (LatLon::new(0.0, 170.0), LatLon::new(10.0, -170.0));
        let next = ease(from, to, STEP);
        assert!((next.lat - 3.2).abs() < 1e-9 && (next.lon - 176.4).abs() < 1e-9);
        // Two steps at once lead to the same place as one after the other.
        let (once, twice) = (ease(from, to, 2.0 * STEP), ease(next, to, STEP));
        assert!(distance(once, twice) < 1e-9);
        assert_eq!(ease(LatLon::new(9.5, -170.0), to, STEP), to);
    }
}
