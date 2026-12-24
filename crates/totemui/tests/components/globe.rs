use std::cell::Cell;
use std::rc::Rc;

use gpui::{TestAppContext, VisualTestContext};
use totemui::{
    Clock, Fps, Globe, GlobeBlip, GlobeOm, GlobeProjection, GlobeRoute, Label, LatLon, prelude::*,
};

use crate::support::{Hands, Log, mount};

fn blips() -> [GlobeBlip; 2] {
    [
        GlobeBlip::new("mad", (40.4, -3.7))
            .tag("MAD")
            .label("Madrid"),
        GlobeBlip::new("akl", (-36.9, 174.8)),
    ]
}

/// A globe with everything to use on it. The plot is 26 pixels from the top and 31 from the left.
fn earth(cx: &mut TestAppContext) -> &mut VisualTestContext {
    mount(cx, |_, _| {
        Globe::new("earth")
            .label("Earth")
            .size(256.0)
            .drag(true)
            .blips(blips())
            .regions(["BRA", "ESP", "JPN", "EGY", "SGP"])
            .routes([GlobeRoute::new("mad", (0.0, 0.0))])
            .om(GlobeOm::new().dial(true).tags(true).coordinates(true))
    })
}

const LEFT: f32 = 31.0;
const TOP: f32 = 26.0;

fn region(cx: &mut VisualTestContext) -> String {
    let region = cx.aria("Earth region");
    region["value"].as_str().unwrap().to_string()
}

fn position(cx: &mut VisualTestContext) -> String {
    let position = cx.aria("Earth position");
    position["value"].as_str().unwrap().to_string()
}

fn longitude(cx: &mut VisualTestContext) -> f64 {
    cx.aria("Earth position")["numeric_value"].as_f64().unwrap()
}

/// Let a turn arrive.
fn settle(cx: &mut VisualTestContext) {
    for _ in 0..30 {
        cx.wait(67);
    }
}

#[gpui::test]
fn a_click_picks_the_country_under_it_and_the_globe_turns_to_it(cx: &mut TestAppContext) {
    let cx = earth(cx);
    assert_eq!(region(cx), "None");
    assert_eq!(position(cx), "20.0N 00.0E");
    cx.click(LEFT + 178.0, TOP + 108.0);
    assert_eq!(region(cx), "Egypt");
    assert_ne!(position(cx), "15.7N 29.4E");
    settle(cx);
    assert_eq!(position(cx), "15.7N 29.4E");
    let globe = cx.aria("Earth, globe, Egypt, Madrid, akl");
    assert_eq!(globe["role"], "Group");
    // Water, and what is beside the globe, pick nothing.
    cx.click(LEFT + 4.0, TOP + 4.0);
    assert_eq!(region(cx), "Egypt");
}

#[gpui::test]
fn the_dial_goes_from_west_to_east_and_by_name(cx: &mut TestAppContext) {
    let cx = earth(cx);
    cx.click(LEFT + 178.0, TOP + 108.0);
    settle(cx);
    // From the plot to the dial.
    cx.keys("tab");
    assert_eq!(cx.focused().as_deref(), Some("Earth region"));
    cx.keys("right");
    assert_eq!(region(cx), "Singapore");
    cx.keys("end right");
    assert_eq!(region(cx), "Brazil");
    cx.keys("s");
    assert_eq!(region(cx), "Spain");
    cx.keys("left left pageup");
    assert_eq!(region(cx), "Japan");
    cx.keys("home");
    assert_eq!(region(cx), "Brazil");
}

#[gpui::test]
fn the_first_press_takes_the_country_at_the_top(cx: &mut TestAppContext) {
    let cx = earth(cx);
    cx.keys("tab tab");
    assert_eq!(cx.focused().as_deref(), Some("Earth region"));
    assert_eq!(region(cx), "None");
    cx.keys("right");
    assert_eq!(region(cx), "Spain");
}

#[gpui::test]
fn a_code_on_the_dial_can_be_pressed(cx: &mut TestAppContext) {
    let cx = earth(cx);
    // Spain is at the top with nothing chosen, and Egypt is beside it.
    cx.click(LEFT + 128.0, 12.0);
    assert_eq!(region(cx), "Spain");
    assert_eq!(cx.focused().as_deref(), Some("Earth region"));
    settle(cx);
    let angle = 24.0_f32.to_radians();
    let (x, y) = (141.0 * angle.sin(), 141.0 * (1.0 - angle.cos()));
    cx.click(LEFT + 128.0 + x, 12.0 + y);
    assert_eq!(region(cx), "Egypt");
}

#[gpui::test]
fn a_drag_turns_and_picks_nothing(cx: &mut TestAppContext) {
    let cx = earth(cx);
    cx.press(LEFT + 60.0, TOP + 200.0);
    cx.drag(LEFT + 62.0, TOP + 200.0);
    assert_eq!(longitude(cx), 0.0);
    cx.drag(LEFT + 117.0, TOP + 200.0);
    // Half a radius is half a radian.
    assert_eq!(longitude(cx), -29.0);
    cx.drag(LEFT + 60.0, TOP + 900.0);
    assert_eq!(position(cx), "80.0N 00.0E");
    cx.release(LEFT + 60.0, TOP + 900.0);
    assert_eq!(region(cx), "None");
    assert_eq!(cx.focused().as_deref(), Some("Earth position"));
    cx.keys("down right");
    assert_eq!(position(cx), "75.0N 05.0E");
}

#[gpui::test]
fn marks_are_buttons_that_say_their_tag(cx: &mut TestAppContext) {
    let picks = Log::new();
    let log = picks.clone();
    let cx = mount(cx, move |_, _| {
        Globe::new("earth")
            .size(256.0)
            .blips(blips())
            .selected(Some("mad"))
            .on_selected_change(log.listener())
            .om(GlobeOm::new().tags(true))
    });
    assert_eq!(cx.aria("Select Madrid, MAD")["toggled"], "True");
    // The other one is behind the globe.
    assert!(!cx.has("Select akl"));
    cx.click(122.0, 88.0);
    assert_eq!(picks.take(), ["mad"]);
}

#[gpui::test]
fn the_caller_owns_the_region_and_the_center(cx: &mut TestAppContext) {
    let (regions, centers) = (Log::new(), Log::new());
    let (picked, turned) = (regions.clone(), centers.clone());
    let cx = mount(cx, move |_, _| {
        Globe::new("earth")
            .label("Earth")
            .size(256.0)
            .drag(true)
            .center((20.0, 0.0))
            .on_center_change(turned.listener())
            .on_region_change(picked.listener())
    });
    cx.click(178.0, 108.0);
    assert_eq!(regions.take(), ["EGY"]);
    assert_eq!(region(cx), "None");
    cx.keys("right");
    assert_eq!(centers.take(), [LatLon::new(20.0, 5.0)]);
    assert_eq!(position(cx), "20.0N 00.0E");
    // The dial does not show, and works from the keyboard.
    cx.keys("tab home");
    assert_eq!(regions.take(), ["WLF"]);
}

#[gpui::test]
fn a_new_region_takes_over_from_where_it_was_turned_to(cx: &mut TestAppContext) {
    let lit = Rc::new(Cell::new(None));
    let given = lit.clone();
    let cx = mount(cx, move |_, _| {
        Globe::new("earth")
            .label("Earth")
            .drag(true)
            .region(given.get())
    });
    cx.keys("tab right");
    assert_eq!(position(cx), "20.0N 05.0E");
    lit.set(Some("EGY"));
    cx.update(|window, _| window.refresh());
    settle(cx);
    assert_eq!(position(cx), "15.7N 29.4E");
}

#[gpui::test]
fn it_lands_at_once_for_reduced_motion(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let cx = earth(cx);
    cx.click(LEFT + 178.0, TOP + 108.0);
    assert_eq!(position(cx), "15.7N 29.4E");
}

#[gpui::test]
fn it_spins_on_the_clock_until_a_country_is_lit(cx: &mut TestAppContext) {
    let clock = cx.update(|cx| Clock::new(Fps::Fps8, cx));
    let center = Rc::new(Cell::new(LatLon::default()));
    let lit = Rc::new(Cell::new(None));
    let (seen, given) = (center.clone(), lit.clone());
    let cx = mount(cx, move |_, _| {
        let seen = seen.clone();
        Globe::new("earth")
            .size(200.0)
            .height(80.0)
            .center((0.0, 10.0))
            .spin(true)
            .clock(&clock)
            .region(given.get())
            .trailing(move |reading, _, _| {
                seen.set(reading.center);
                Label::new("")
            })
    });
    assert_eq!(center.get().lon, 10.0);
    cx.wait(125);
    assert_eq!(center.get().lon, 10.0 - 125.0 * 0.0225);
    lit.set(Some("BRA"));
    cx.update(|window, _| window.refresh());
    settle(cx);
    assert_eq!(center.get(), LatLon::new(-12.1 * 0.6, -49.6));
}

#[gpui::test]
fn a_flat_map_says_so_and_turns_only_around(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| {
        Globe::new("atlas")
            .label("Earth")
            .projection(GlobeProjection::Flat)
            .size(360.0)
            .drag(true)
            .region(Some("BRA"))
            // A flat map has no dial.
            .om(GlobeOm::new().axis(true).dial(true))
    });
    assert_eq!(cx.aria("Earth, map, Brazil")["role"], "Group");
    assert!(!cx.has("Earth region"));
    cx.keys("tab right up");
    assert_eq!(position(cx), "20.0N 05.0E");
}

#[gpui::test]
fn a_globe_that_only_shows_is_an_image(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| Globe::new("earth"));
    assert_eq!(cx.aria("World, globe")["role"], "Image");
}

#[gpui::test]
#[should_panic(expected = "Globe")]
fn a_globe_names_itself_when_a_place_is_nowhere(cx: &mut TestAppContext) {
    mount(cx, |_, _| {
        Globe::new("earth").blips([GlobeBlip::new("a", (f64::NAN, 0.0))])
    });
}
