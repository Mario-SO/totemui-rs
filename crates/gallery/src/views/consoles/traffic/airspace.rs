//! The sector behind the second console: where its aircraft fly, and what they were cleared for.

use gpui::SharedString;
use totemui::{BlipKind, Face, Point};

use crate::views::consoles::motion::round;

/// Half the width of the sector in miles.
const EDGE: f64 = 64.0;
/// Where a direct clearance leads.
const EXIT: Point = Point::new(64.0, 40.0);

#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    pub id: &'static str,
    pub at: Point,
    /// In degrees, clockwise from north.
    pub heading: f64,
    /// In knots.
    pub speed: f64,
    /// In hundreds of feet.
    pub altitude: f64,
    pub cleared_altitude: f64,
    pub cleared_heading: f64,
    pub squawk: &'static str,
    pub kind: BlipKind,
    pub holds: bool,
    pub handed: bool,
    pub trail: Vec<Point>,
}

#[rustfmt::skip]
const SEED: [(&str, [f64; 5], &str, BlipKind); 6] = [
    // Across, up, heading, speed and altitude.
    ("TX41", [-40.0, 30.0, 110.0, 260.0, 340.0], "4211", BlipKind::Diamond),
    ("KR07", [34.0, 44.0, 215.0, 230.0, 280.0], "3306", BlipKind::Plus),
    ("VL22", [-12.0, -38.0, 20.0, 180.0, 120.0], "7012", BlipKind::Dot),
    ("MN63", [50.0, -20.0, 290.0, 250.0, 310.0], "5520", BlipKind::Diamond),
    ("PQ18", [-54.0, -10.0, 75.0, 150.0, 60.0], "1200", BlipKind::Tick),
    ("ZB90", [6.0, 12.0, 160.0, 210.0, 240.0], "6644", BlipKind::Plus),
];

impl Target {
    fn seed() -> Vec<Self> {
        SEED.map(|(id, numbers, squawk, kind)| Self::enter(id, numbers, squawk, kind))
            .into()
    }

    fn enter(
        id: &'static str,
        [x, y, heading, speed, altitude]: [f64; 5],
        squawk: &'static str,
        kind: BlipKind,
    ) -> Self {
        Self {
            id,
            at: Point::new(x, y),
            heading,
            speed,
            altitude,
            cleared_altitude: altitude,
            cleared_heading: heading,
            squawk,
            kind,
            holds: false,
            handed: false,
            trail: vec![Point::new(x, y)],
        }
    }

    /// How far it goes east and north for every mile.
    pub fn direction(&self) -> (f64, f64) {
        self.heading.to_radians().sin_cos()
    }

    fn fly(&mut self, dt: f64, steer: Option<Point>, record: bool) {
        if let Some(steer) = steer {
            self.cleared_heading = bearing(self.at, steer);
        }
        if self.holds {
            self.heading = (self.heading + 9.0 * dt) % 360.0;
        } else {
            let turn = (self.cleared_heading - self.heading + 540.0) % 360.0 - 180.0;
            let turn = turn.clamp(-6.0 * dt, 6.0 * dt);
            self.heading = (self.heading + turn + 360.0) % 360.0;
        }
        let climb = self.cleared_altitude - self.altitude;
        self.altitude += climb.clamp(-2.0 * dt, 2.0 * dt);
        let (east, north) = self.direction();
        let distance = self.speed * dt / 90.0;
        let next = Point::new(self.at.x + east * distance, self.at.y + north * distance);
        // What leaves the sector comes back in on the other side.
        let wrap = |value: f64| {
            if value.abs() > EDGE {
                -value.signum() * (EDGE - 1.0)
            } else {
                value
            }
        };
        self.at = Point::new(wrap(next.x), wrap(next.y));
        if self.at != next {
            self.trail.clear();
        }
        if record || self.trail.is_empty() {
            let from = self.trail.len().saturating_sub(13);
            self.trail.drain(..from);
            self.trail
                .push(Point::new(round(self.at.x), round(self.at.y)));
        }
    }
}

/// What an aircraft can be told to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clearance {
    Climb,
    Descend,
    Left,
    Right,
    Hold,
    Direct,
    HandOff,
    Slow,
}

impl Clearance {
    pub const ALL: [Self; 8] = [
        Self::Climb,
        Self::Descend,
        Self::Left,
        Self::Right,
        Self::Hold,
        Self::Direct,
        Self::HandOff,
        Self::Slow,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Climb => "CLB",
            Self::Descend => "DES",
            Self::Left => "LFT",
            Self::Right => "RGT",
            Self::Hold => "HOLD",
            Self::Direct => "DCT",
            Self::HandOff => "HDOF",
            Self::Slow => "SPD",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|it| it.name() == name)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    pub text: SharedString,
    pub highlight: Face,
}

impl Message {
    fn new(text: impl Into<SharedString>, highlight: Face) -> Self {
        Self {
            text: text.into(),
            highlight,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Airspace {
    pub targets: Vec<Target>,
    pub selected: usize,
    pub cursor: Point,
    pub transponder: bool,
    /// Whether the selected aircraft follows the cursor.
    pub vector: bool,
    pub corridor: bool,
    pub alerts: bool,
    /// The only class of aircraft to show, if there is one.
    pub filter: Option<BlipKind>,
    pub clear: Clearance,
    pub issued: u32,
    sample: f64,
    pub messages: Vec<Message>,
}

impl Default for Airspace {
    fn default() -> Self {
        Self {
            targets: Target::seed(),
            selected: 0,
            cursor: Point::new(30.0, -12.0),
            transponder: true,
            vector: false,
            corridor: true,
            alerts: true,
            filter: None,
            clear: Clearance::Climb,
            issued: 0,
            sample: 0.0,
            messages: vec![
                Message::new("TX41 CONTACT SECTOR 12 FL340", Face::Blue),
                Message::new("ZB90 MAINTAIN FL240", Face::Green),
            ],
        }
    }
}

impl Airspace {
    pub fn current(&self) -> &Target {
        &self.targets[self.selected]
    }

    pub fn select(&mut self, id: &str) {
        if let Some(index) = self.targets.iter().position(|target| target.id == id) {
            self.selected = index;
        }
    }

    /// Go `by` aircraft on, around the list.
    pub fn step(&mut self, by: isize) {
        let count = self.targets.len() as isize;
        self.selected = (self.selected as isize + by).rem_euclid(count) as usize;
    }

    pub fn in_sector(&self) -> usize {
        self.targets.iter().filter(|target| !target.handed).count()
    }

    pub fn dimmed(&self, target: &Target) -> bool {
        target.handed || self.filter.is_some_and(|kind| kind != target.kind)
    }

    /// The pairs that are too close to each other.
    pub fn conflicts(&self) -> Vec<(&Target, &Target)> {
        let mut pairs = Vec::new();
        for (index, a) in self.targets.iter().enumerate() {
            for b in &self.targets[index + 1..] {
                let apart = (a.at.x - b.at.x).hypot(a.at.y - b.at.y);
                if apart < 16.0 && (a.altitude - b.altitude).abs() < 40.0 {
                    pairs.push((a, b));
                }
            }
        }
        pairs
    }

    /// Let `dt` seconds pass. Trails grow twice a second.
    pub fn advance(&mut self, dt: f64) {
        self.sample += dt;
        let record = self.sample >= 0.5;
        if record {
            self.sample = 0.0;
        }
        for (index, target) in self.targets.iter_mut().enumerate() {
            let steer = (self.vector && index == self.selected).then_some(self.cursor);
            target.fly(dt, steer, record);
        }
    }

    /// Clear the selected aircraft for what the wheel points at.
    pub fn issue(&mut self) {
        let clear = self.clear;
        let target = &mut self.targets[self.selected];
        target.holds = clear == Clearance::Hold;
        match clear {
            Clearance::Climb => {
                target.cleared_altitude = (target.cleared_altitude + 40.0).min(400.0);
            }
            Clearance::Descend => {
                target.cleared_altitude = (target.cleared_altitude - 40.0).max(20.0);
            }
            Clearance::Left => target.cleared_heading = (target.cleared_heading + 330.0) % 360.0,
            Clearance::Right => target.cleared_heading = (target.cleared_heading + 30.0) % 360.0,
            Clearance::Hold => {}
            Clearance::Direct => target.cleared_heading = bearing(target.at, EXIT),
            Clearance::HandOff => target.handed = true,
            Clearance::Slow => target.speed = (target.speed - 20.0).max(140.0),
        }
        let detail = match clear {
            Clearance::Climb | Clearance::Descend => format!(" FL{}", target.cleared_altitude),
            Clearance::Left | Clearance::Right => {
                format!(" HDG {}", degrees(target.cleared_heading))
            }
            Clearance::Slow => format!(" {} KT", target.speed),
            Clearance::HandOff => " SECTOR 13".into(),
            Clearance::Hold | Clearance::Direct => String::new(),
        };
        let text = format!("{} {}{detail}", target.id, clear.name());
        let highlight = if clear == Clearance::HandOff {
            Face::Pink
        } else {
            Face::Green
        };
        self.issued += 1;
        let from = self.messages.len().saturating_sub(5);
        self.messages.drain(..from);
        self.messages.push(Message::new(text, highlight));
    }
}

/// The heading that leads from one place to another.
pub fn bearing(from: Point, to: Point) -> f64 {
    ((to.x - from.x).atan2(to.y - from.y).to_degrees() + 360.0) % 360.0
}

/// A heading in three digits.
pub fn degrees(heading: f64) -> String {
    format!("{:03}", round(heading) % 360.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_headings_in_three_digits() {
        assert_eq!(degrees(7.4), "007");
        assert_eq!(degrees(359.6), "000");
        let origin = Point::default();
        assert_eq!(bearing(origin, Point::new(1.0, 0.0)), 90.0);
        assert_eq!(bearing(origin, Point::new(-1.0, 0.0)), 270.0);
    }

    #[test]
    fn aircraft_turn_and_climb_as_cleared() {
        let mut airspace = Airspace::default();
        airspace.issue();
        airspace.clear = Clearance::Left;
        airspace.issue();
        for _ in 0..15 {
            airspace.advance(1.0 / 15.0);
        }
        let target = airspace.current();
        assert!((target.altitude - 342.0).abs() < 1e-6);
        assert!((target.heading - 104.0).abs() < 1e-6);
        assert_eq!(target.trail.len(), 2);
    }

    #[test]
    fn a_vector_leads_to_the_cursor() {
        let mut airspace = Airspace {
            vector: true,
            ..Airspace::default()
        };
        airspace.advance(1.0);
        let target = airspace.current();
        assert_eq!(degrees(target.cleared_heading), "121");
        assert!(airspace.targets[1].cleared_heading == 215.0);
    }

    #[test]
    fn what_leaves_comes_back_on_the_other_side() {
        let mut airspace = Airspace::default();
        airspace.targets[0].at = Point::new(63.9, 0.0);
        airspace.targets[0].heading = 90.0;
        airspace.targets[0].cleared_heading = 90.0;
        airspace.advance(1.0);
        assert_eq!(airspace.current().at.x, -63.0);
        assert_eq!(airspace.current().trail.len(), 1);
    }

    #[test]
    fn finds_aircraft_that_are_too_close() {
        let mut airspace = Airspace::default();
        assert!(airspace.conflicts().is_empty());
        airspace.targets[3].at = airspace.targets[0].at;
        let pairs = airspace.conflicts();
        assert_eq!((pairs.len(), pairs[0].1.id), (1, "MN63"));
    }

    #[test]
    fn logs_each_clearance() {
        let mut airspace = Airspace::default();
        airspace.select("KR07");
        let expected = [
            (Clearance::Climb, "KR07 CLB FL320"),
            (Clearance::Descend, "KR07 DES FL280"),
            (Clearance::Left, "KR07 LFT HDG 185"),
            (Clearance::Right, "KR07 RGT HDG 215"),
            (Clearance::Hold, "KR07 HOLD"),
            (Clearance::Direct, "KR07 DCT"),
            (Clearance::HandOff, "KR07 HDOF SECTOR 13"),
            (Clearance::Slow, "KR07 SPD 210 KT"),
        ];
        for (clear, text) in expected {
            airspace.clear = clear;
            airspace.issue();
            assert_eq!(airspace.messages.last().unwrap().text, text);
            assert_eq!(airspace.current().holds, clear == Clearance::Hold);
        }
        assert_eq!((airspace.issued, airspace.messages.len()), (8, 6));
        assert_eq!(airspace.in_sector(), 5);
    }

    #[test]
    fn steps_around_the_list() {
        let mut airspace = Airspace::default();
        airspace.step(-1);
        assert_eq!(airspace.current().id, "ZB90");
        airspace.step(1);
        assert_eq!(airspace.current().id, "TX41");
        airspace.filter = Some(BlipKind::Plus);
        assert!(airspace.dimmed(airspace.current()));
    }
}
