//! What the instrument shows, from `src/demo/instrument/data.ts`.

use std::rc::Rc;

use totemui::{Face, FaceKey, Header, HeaderOm, HeaderReadouts, LaneEvent, LaneTrack, MarkerShape};
use totemui::{FaceKeys, StatusItem};

/// The values of the targets on the scope, in their order.
pub const TARGETS: [u32; 5] = [68, 85, 52, 49, 77];

pub fn keys() -> FaceKeys {
    FaceKeys::new([
        FaceKey::new("J", "CONFIRM", Face::Blue),
        FaceKey::new("I", "LIVE", Face::Green),
        FaceKey::new("L", "EJECT", Face::Red),
        FaceKey::new("K", "PIN", Face::Pink),
    ])
}

/// The top of the instrument, with the rate of what moves on it.
pub fn header(motion: u32) -> Header {
    Header::new("TOTEMUI").om(HeaderOm::new()
        .keys(keys())
        .status("READY    /    RUN 04")
        .readouts(HeaderReadouts::new(15, motion)))
}

pub fn parameters() -> [StatusItem; 3] {
    [
        StatusItem::new("GAIN", "0.72"),
        StatusItem::new("BIAS", "-0.1"),
        StatusItem::new("GATE", "ON"),
    ]
}

/// Four tracks with the same events, the first of them before time zero.
pub fn tracks() -> Rc<[LaneTrack]> {
    let events = [
        LaneEvent::new(-4.7, MarkerShape::Square),
        LaneEvent::new(-0.2, MarkerShape::Tick),
        LaneEvent::new(4.9, MarkerShape::Dot),
        LaneEvent::new(9.9, MarkerShape::Square),
        LaneEvent::new(14.4, MarkerShape::Tick),
    ];
    ["EVT", "SIG", "ERR", "IO"]
        .map(|label| LaneTrack::new(label, label, events))
        .into()
}
