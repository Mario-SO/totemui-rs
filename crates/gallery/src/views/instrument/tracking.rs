use gpui::{
    App, Hsla, IntoElement, ParentElement, PathBuilder, RenderOnce, Styled, Window, canvas, div,
    point, prelude::FluentBuilder, px,
};
use totemui::{Clock, DataTag, DataTagOm, DataTagState, Scope, ScopeSweep, Theme};

use super::data::TARGETS;
use crate::shared::targets;

/// The lines from the contacts to their tags: a slope, then level to the end. The board draws them
/// at twice their size, and the measures are its own.
const LEADERS: [[(f32, f32); 3]; 5] = [
    [(104.195, 136.0), (326.195, 42.0), (413.195, 42.0)],
    [(203.198, 163.0), (326.198, 110.0), (413.198, 110.0)],
    [(117.069, 207.0), (326.069, 178.0), (413.069, 178.0)],
    [(239.023, 242.0), (326.023, 246.0), (413.023, 246.0)],
    [(165.112, 277.0), (326.112, 314.0), (413.112, 314.0)],
];
const LEADER_SCALE: f32 = 0.5;

/// A scope with a tag for each of its contacts.
#[derive(IntoElement)]
pub struct Tracking {
    sweep: Sweep,
    labels: bool,
}

enum Sweep {
    At(f64),
    By(Clock, bool),
}

impl Tracking {
    /// A scope that turns by the clock, or rests.
    pub fn new(clock: Clock, scanning: bool) -> Self {
        Self {
            sweep: Sweep::By(clock, scanning),
            labels: true,
        }
    }

    /// A scope that points at an angle.
    pub fn at(angle: f64) -> Self {
        Self {
            sweep: Sweep::At(angle),
            labels: true,
        }
    }

    /// Show the tags.
    pub fn labels(mut self, labels: bool) -> Self {
        self.labels = labels;
        self
    }
}

fn leaders(color: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            for corners in LEADERS {
                let mut path = PathBuilder::stroke(px(LEADER_SCALE));
                let [start, bend, end] = corners.map(|(x, y)| {
                    bounds.origin + point(px(x * LEADER_SCALE), px(y * LEADER_SCALE))
                });
                path.move_to(start);
                path.line_to(bend);
                path.line_to(end);
                if let Ok(path) = path.build() {
                    window.paint_path(path, color);
                }
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

fn tags() -> impl IntoElement {
    let tag = |(index, value)| {
        let state = match index {
            1 => DataTagState::Selected,
            4 => DataTagState::Pinned,
            _ => DataTagState::Idle,
        };
        let tag = DataTag::new(format!("IDEA 0{}", index + 1))
            .value(value)
            .state(state)
            .om(DataTagOm::new().leader(false));
        div().h(px(34.0)).child(tag)
    };
    div()
        .absolute()
        .left(px(215.0))
        .top(px(15.0))
        .flex()
        .flex_col()
        .items_start()
        .children(TARGETS.into_iter().enumerate().map(tag))
}

impl RenderOnce for Tracking {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let scope = Scope::new("scope", targets()).map(|scope| match &self.sweep {
            Sweep::At(angle) => scope.angle(*angle),
            Sweep::By(clock, true) => scope.clock(clock).sweep(ScopeSweep::Scanning),
            Sweep::By(clock, false) => scope.clock(clock).sweep(ScopeSweep::Still),
        });
        let bus = div()
            .absolute()
            .left(px(206.5))
            .top(px(16.0))
            .w(px(1.0))
            .h(px(160.0))
            .bg(theme.muted);
        div()
            .relative()
            .flex_none()
            .w(px(296.0))
            .h(px(192.0))
            .pt(px(32.0))
            .pl(px(18.0))
            .child(scope)
            .when(self.labels, |tracking| {
                tracking
                    .child(leaders(theme.line).into_any_element())
                    .child(bus)
                    .child(tags())
            })
    }
}
