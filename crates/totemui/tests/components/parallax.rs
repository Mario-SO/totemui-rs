use gpui::{
    InteractiveElement, IntoElement, ParentElement, Styled, TestAppContext, VisualTestContext, div,
    px,
};
use totemui::{Button, Clock, Fps, Layer, ParallaxContext, ParallaxInput, Point};

use crate::support::{Hands, Log, at, mount};

/// A square of 100 pixels with a layer in its corner.
fn stage(clock: &Clock) -> ParallaxContext {
    let square = div().size(px(10.0)).debug_selector(|| "layer".into());
    ParallaxContext::new("stage", clock)
        .size(px(100.0))
        .child(Layer::new(1.0, square))
}

fn clock(cx: &mut TestAppContext) -> Clock {
    cx.update(|cx| Clock::new(Fps::Fps8, cx))
}

fn shift(cx: &mut VisualTestContext) -> (f32, f32) {
    let origin = cx.debug_bounds("layer").unwrap().origin;
    (origin.x.into(), origin.y.into())
}

fn hover(cx: &mut VisualTestContext, x: f32, y: f32) {
    cx.simulate_mouse_move(at(x, y), None, gpui::Modifiers::none());
}

#[gpui::test]
fn layers_follow_the_pointer_on_the_beat(cx: &mut TestAppContext) {
    let clock = clock(cx);
    let cx = mount(cx, move |_, _| stage(&clock));
    hover(cx, 100.0 - 0.01, 50.0);
    assert_eq!(shift(cx), (0.0, 0.0));
    cx.wait(125);
    assert_eq!(shift(cx), (4.0, 0.0));
    hover(cx, 300.0, 300.0);
    cx.run_until_parked();
    assert_eq!(shift(cx), (0.0, 0.0));
}

#[gpui::test]
fn layers_hold_still_while_a_button_is_down(cx: &mut TestAppContext) {
    let clock = clock(cx);
    let cx = mount(cx, move |_, _| stage(&clock));
    cx.press(50.0, 50.0);
    cx.drag(99.0, 99.0);
    cx.wait(500);
    assert_eq!(shift(cx), (0.0, 0.0));
    cx.release(99.0, 99.0);
    cx.run_until_parked();
    assert_eq!(shift(cx), (4.0, 4.0));
}

#[gpui::test]
fn takes_a_position_from_elsewhere(cx: &mut TestAppContext) {
    let clock = clock(cx);
    let cx = mount(cx, move |_, _| {
        stage(&clock)
            .travel(10.0)
            .input(ParallaxInput::Manual(Point::new(-0.5, 1.0)))
    });
    assert_eq!(shift(cx), (-5.0, 10.0));
}

#[gpui::test]
fn the_pointer_passes_through_decoration(cx: &mut TestAppContext) {
    let clicks = Log::new();
    let clock = clock(cx);
    for (interactive, expected) in [(false, 0), (true, 1)] {
        let (log, clock) = (clicks.clone(), clock.clone());
        let cx = mount(cx, move |_, _| {
            let log = log.clone();
            let button = Button::new("fire", "FIRE").on_click(move |_, _, _| log.push(()));
            let layer = Layer::new(1.0, button).interactive(interactive);
            ParallaxContext::new("stage", &clock)
                .child(layer)
                .into_any_element()
        });
        cx.click(10.0, 10.0);
        assert_eq!(clicks.take().len(), expected);
    }
}
