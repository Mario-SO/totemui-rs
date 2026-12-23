use std::cell::Cell;
use std::rc::Rc;

use gpui::{IntoElement, ParentElement, Styled, TestAppContext, canvas, div, px};
use totemui::{
    Blip, BlipKind, Clock, Fps, Label, Scope, ScopeBlip, ScopeOm, ScopeSweep, Tone, prelude::*,
};

use crate::support::{Hands, Log, mount};

fn blips() -> [ScopeBlip; 2] {
    [
        ScopeBlip::new("a", (-24.0, 12.0), BlipKind::Cross).tag("A1"),
        ScopeBlip::new("b", (32.0, 32.0), BlipKind::Dot).label("Bravo"),
    ]
}

/// A scope that writes the angle of its sweep down.
fn watched(scope: Scope, angle: &Rc<Cell<f64>>) -> Scope {
    let angle = angle.clone();
    scope.trailing(move |reading, _, _| {
        angle.set(reading.angle);
        Label::new("")
    })
}

#[gpui::test]
fn a_blip_says_its_kind(cx: &mut TestAppContext) {
    for (kind, name) in [(BlipKind::Tick, "tick"), (BlipKind::Diamond, "diamond")] {
        let cx = mount(cx, move |_, _| {
            Blip::new(kind)
                .tone(Tone::Red)
                .trailing(|reading, _, _| Label::new(format!("{:?}", reading.tone)).id("tone"))
                .id("blip")
        });
        assert_eq!(cx.aria(name)["role"], "Image");
        cx.aria("Red");
    }
}

#[gpui::test]
fn a_scope_describes_its_contacts(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| {
        Scope::new("scope", blips())
            .sweep(ScopeSweep::Off)
            .om(ScopeOm::new().tags(true).caption(true))
    });
    let scope = cx.aria("scope, A1 cross X -24 Y 12, dot X 32 Y 32");
    assert_eq!(scope["role"], "Image");
}

#[gpui::test]
fn contacts_become_buttons_that_pick(cx: &mut TestAppContext) {
    let picks = Log::new();
    let log = picks.clone();
    let cx = mount(cx, move |_, _| {
        Scope::new("scope", blips())
            .sweep(ScopeSweep::Still)
            .selected("b")
            .on_change(log.listener())
    });
    let (alpha, bravo) = (cx.aria("Select A1"), cx.aria("Select Bravo"));
    assert_eq!(alpha["role"], "Button");
    assert_eq!(alpha["toggled"], "False");
    assert_eq!(bravo["toggled"], "True");
    let scope = cx.aria("still scope, cross X -24 Y 12, dot X 32 Y 32");
    assert_eq!(scope["role"], "Group");
    cx.click(40.0, 52.0);
    cx.click(64.0, 100.0);
    assert_eq!(picks.take(), ["a"]);
    // The first contact has focus since it was pressed.
    cx.keys("enter tab space");
    assert_eq!(picks.take(), ["a", "b"]);
}

#[gpui::test]
fn the_sweep_turns_on_the_clock(cx: &mut TestAppContext) {
    let clock = cx.update(|cx| Clock::new(Fps::Fps8, cx));
    let angle = Rc::new(Cell::new(-1.0));
    let seen = angle.clone();
    let cx = mount(cx, move |_, _| {
        watched(Scope::new("scope", blips()).clock(&clock), &seen)
    });
    assert_eq!(angle.get(), 0.0);
    cx.wait(125);
    assert_eq!(angle.get(), 7.5);
    cx.wait(125);
    assert_eq!(angle.get(), 15.0);
}

#[gpui::test]
fn the_sweep_stands_still_for_reduced_motion(cx: &mut TestAppContext) {
    let angle = Rc::new(Cell::new(-1.0));
    let seen = angle.clone();
    let cx = mount(cx, move |_, _| watched(Scope::new("scope", blips()), &seen));
    cx.wait(1000);
    let turned = angle.get();
    assert!(turned > 0.0);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    cx.run_until_parked();
    cx.wait(1000);
    assert_eq!(angle.get(), turned);
}

#[gpui::test]
fn the_sweep_rests_while_out_of_view(cx: &mut TestAppContext) {
    let angle = Rc::new(Cell::new(-1.0));
    let top = Rc::new(Cell::new(-200.0));
    let (seen, place) = (angle.clone(), top.clone());
    let cx = mount(cx, move |_, _| {
        let scope = watched(Scope::new("scope", blips()), &seen);
        div().absolute().top(px(place.get())).child(scope)
    });
    cx.wait(1000);
    assert_eq!(angle.get(), 0.0);
    top.set(0.0);
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    cx.wait(1000);
    assert!(angle.get() > 0.0);
}

#[gpui::test]
fn an_angle_holds_the_sweep(cx: &mut TestAppContext) {
    let angle = Rc::new(Cell::new(-1.0));
    let seen = angle.clone();
    let cx = mount(cx, move |_, _| {
        watched(Scope::new("scope", blips()).angle(90.0), &seen)
    });
    cx.wait(1000);
    assert_eq!(angle.get(), 90.0);
}

#[gpui::test]
fn an_overlay_fills_the_plot(cx: &mut TestAppContext) {
    let seen = Log::new();
    let log = seen.clone();
    mount(cx, move |_, _| {
        let log = log.clone();
        Scope::new("scope", blips())
            .size(256.0)
            .overlay(move |plot, _, _| {
                let place = plot.project((32.0, 32.0));
                let log = log.clone();
                canvas(
                    move |bounds, _, _| log.push((place, bounds)),
                    |_, _, _, _| (),
                )
                .size_full()
                .into_any_element()
            })
    });
    let (place, bounds) = seen.take().remove(0);
    assert_eq!(place, gpui::point(px(192.0), px(64.0)));
    assert_eq!(bounds.size, gpui::size(px(256.0), px(256.0)));
}

#[gpui::test]
#[should_panic(expected = "Scope")]
fn a_scope_names_itself_when_a_contact_is_nowhere(cx: &mut TestAppContext) {
    let blip = ScopeBlip::new("a", (f64::NAN, 0.0), BlipKind::Dot);
    mount(cx, move |_, _| Scope::new("scope", [blip.clone()]));
}
