//! What the readouts of a timeline say.

use std::time::SystemTime;

use gpui::{TestAppContext, prelude::*};
use totemui::{
    EventLanes, EventLanesOm, LaneDensity, LaneEvent, LanePlayhead, LaneTrack, MarkerShape,
    Playhead, PlayheadOm, PlayheadTreatment, TimeAxis, TimeAxisOm, TimeAxisTicks, prelude::*,
};

use crate::support::{Hands, mount};

fn lanes() -> EventLanes {
    let kick = [0, 4, 80].map(|time| LaneEvent::new(time, MarkerShape::Square).detail(time == 4));
    let tracks = [
        LaneTrack::new("kick", "KCK", kick),
        LaneTrack::new("snare", "SNR", []),
    ];
    EventLanes::new(tracks, (0.0, 60.0)).id("lanes")
}

#[gpui::test]
fn a_time_axis_reads_its_elapsed_time_and_span(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| {
        TimeAxis::new(3661, 60)
            .ticks(TimeAxisTicks::Major)
            .om(TimeAxisOm::new().clock(SystemTime::UNIX_EPOCH))
            .id("axis")
    });
    assert_eq!(cx.aria("61:01, 60s")["role"], "Label");
}

#[gpui::test]
#[should_panic(expected = "TimeAxis")]
fn a_time_axis_names_itself_when_its_time_is_not_finite(cx: &mut TestAppContext) {
    mount(cx, |_, _| TimeAxis::new(f64::NAN, 60));
}

#[gpui::test]
fn lanes_list_what_is_in_view(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| lanes().om(EventLanesOm::new().playhead(24.0)));
    assert_eq!(cx.aria("Events")["role"], "Group");
    assert_eq!(cx.aria("KCK, square at 0s, square at 4s")["role"], "Image");
    assert_eq!(cx.aria("SNR, no events")["role"], "Image");
    assert_eq!(cx.aria("Playhead at 24s")["role"], "Image");
}

#[gpui::test]
fn sparse_lanes_leave_details_out(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| lanes().density(LaneDensity::Sparse));
    cx.aria("KCK, square at 0s");
}

#[gpui::test]
#[should_panic(expected = "Playhead at 80s")]
fn a_playhead_out_of_view_is_hidden(cx: &mut TestAppContext) {
    let playhead = LanePlayhead::new(80).with(|playhead| playhead.om(PlayheadOm::none()));
    let playhead = std::cell::RefCell::new(Some(playhead));
    let cx = mount(cx, move |_, _| {
        lanes().om(EventLanesOm::none().playhead(playhead.take()))
    });
    cx.aria("Playhead at 80s");
}

#[gpui::test]
fn every_playhead_is_an_image(cx: &mut TestAppContext) {
    for treatment in [
        PlayheadTreatment::Checker,
        PlayheadTreatment::Solid,
        PlayheadTreatment::Overlay,
    ] {
        let cx = mount(cx, move |_, _| {
            Playhead::new().treatment(treatment).id("now")
        });
        assert_eq!(cx.aria("Playhead")["role"], "Image");
    }
}

#[gpui::test]
fn lane_labels_take_the_width_they_are_given(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| {
        let lanes = lanes().length(100.0).label_width(44.0);
        gpui::div()
            .flex_none()
            .debug_selector(|| "lanes".into())
            .child(lanes)
    });
    let bounds = cx.debug_bounds("lanes").unwrap();
    assert_eq!(bounds.size.width, gpui::px(144.0));
}
