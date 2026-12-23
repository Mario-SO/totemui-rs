use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, Context, Div, ElementId, InteractiveElement, IntoElement,
    ParentElement, Pixels, RenderOnce, Role, SharedString, Stateful, StatefulInteractiveElement,
    Styled, Subscription, Window, canvas, div, prelude::FluentBuilder, px,
};

use crate::clock::{Channel, Clock, Fps};
use crate::internal::control::{Control, claim_activation, ring};
use crate::internal::frame::{Regions, Shell};
use crate::internal::number;
use crate::internal::part::Part;
use crate::internal::pixels::{Pen, drawing};
use crate::internal::position::{PAD_RANGE, PLOT_SIZE, Pixel, project};
use crate::internal::range::{expect, pixels};
use crate::internal::state::{Handler, key};
use crate::internal::text::Text;
use crate::internal::trace::round;
use crate::readouts::{Blip, BlipKind, Grid, GridOm, GridSystem, Label};
use crate::theme::Theme;
use crate::types::{Point, Tone};

/// One contact on a [`Scope`].
#[derive(Clone, Debug, PartialEq)]
pub struct ScopeBlip {
    /// What the scope reports when this is picked. Unique within a scope.
    pub id: SharedString,
    /// Where it is, from -64 to 64 each way.
    pub point: Point,
    /// What it stands for.
    pub kind: BlipKind,
    /// Its color, if it is not the one of its kind.
    pub tone: Option<Tone>,
    /// The text on its tag.
    pub tag: Option<SharedString>,
    /// What assistive technology calls it when it can be picked. The tag or the id by default.
    pub label: Option<SharedString>,
}

impl ScopeBlip {
    /// A contact at `point`.
    pub fn new(id: impl Into<SharedString>, point: impl Into<Point>, kind: BlipKind) -> Self {
        Self {
            id: id.into(),
            point: point.into(),
            kind,
            tone: None,
            tag: None,
            label: None,
        }
    }

    /// The color.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// The text on its tag. [`ScopeOm::tags`] shows the tags.
    pub fn tag(mut self, tag: impl Into<SharedString>) -> Self {
        self.tag = Some(tag.into());
        self
    }

    /// What assistive technology calls it when it can be picked.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    fn name(&self) -> &SharedString {
        let named = self.label.as_ref().or(self.tag.as_ref());
        named.unwrap_or(&self.id)
    }
}

/// What the sweep of a [`Scope`] does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ScopeSweep {
    /// It turns, once every six seconds.
    #[default]
    Scanning,
    /// It stands at 45 degrees.
    Still,
    /// There is none.
    Off,
}

/// What a [`Scope`] shows.
#[derive(Clone, Debug, PartialEq)]
pub struct ScopeReading {
    /// Every contact.
    pub blips: Rc<[ScopeBlip]>,
    /// What the sweep does.
    pub sweep: ScopeSweep,
    /// Where the sweep is, in degrees clockwise from the top.
    pub angle: f64,
    /// The id of the picked contact.
    pub selected: Option<SharedString>,
}

/// The plot of a [`Scope`], for an overlay to draw on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScopePlot {
    /// The side of the plot in pixels.
    pub size: f32,
}

impl ScopePlot {
    /// Where a contact at `point` is drawn, in pixels from the upper left corner of the plot.
    ///
    /// # Panics
    ///
    /// If a coordinate is not finite.
    pub fn project(&self, point: impl Into<Point>) -> gpui::Point<Pixels> {
        let Pixel { x, y } = self.pixel(point.into());
        gpui::point(px(x as f32), px(y as f32))
    }

    fn pixel(self, point: Point) -> Pixel {
        expect(
            "Scope",
            project(point, PAD_RANGE, PAD_RANGE, self.size as i32),
        )
    }
}

/// The optional parts of a [`Scope`]. It has a range grid unless told otherwise.
pub struct ScopeOm {
    range_grid: Part<ScopeReading, Grid>,
    tags: bool,
    caption: Part<ScopeReading, Label>,
}

impl Default for ScopeOm {
    fn default() -> Self {
        Self {
            range_grid: true.into(),
            tags: false,
            caption: Part::default(),
        }
    }
}

impl ScopeOm {
    /// A range grid.
    pub fn new() -> Self {
        Self::default()
    }

    /// No parts.
    pub fn none() -> Self {
        Self::new().range_grid(false)
    }

    /// Draw the rings behind the contacts. [`Part::with`] receives a polar [`Grid`].
    pub fn range_grid(mut self, range_grid: impl Into<Part<ScopeReading, Grid>>) -> Self {
        self.range_grid = range_grid.into();
        self
    }

    /// Show the tags of the contacts that have one.
    pub fn tags(mut self, tags: bool) -> Self {
        self.tags = tags;
        self
    }

    /// Write SCOPE in the lower left corner.
    pub fn caption(mut self, caption: impl Into<Part<ScopeReading, Label>>) -> Self {
        self.caption = caption.into();
        self
    }
}

type Overlay = Box<dyn FnOnce(&ScopePlot, &mut Window, &mut App) -> AnyElement>;

/// Contacts around a center, under a turning sweep.
///
/// The sweep turns while the scope is in view, and stands still while the platform asks for
/// reduced motion. Pass the scope a [`Clock`] to keep it in step with everything else that moves.
///
/// ```
/// use totemui::{BlipKind, Scope, ScopeBlip, ScopeOm};
///
/// let scope = Scope::new("scope", [
///     ScopeBlip::new("01", (-30.0, 28.0), BlipKind::Plus).tag("A1"),
///     ScopeBlip::new("02", (19.0, 15.0), BlipKind::Tick),
/// ])
/// .selected("01")
/// .on_change(|id, _, _| println!("{id}"))
/// .om(ScopeOm::new().tags(true).caption(true));
/// ```
///
/// # Panics
///
/// If the size or a coordinate is not finite.
#[derive(IntoElement)]
pub struct Scope {
    id: ElementId,
    blips: Rc<[ScopeBlip]>,
    sweep: ScopeSweep,
    angle: Option<f64>,
    clock: Option<Clock>,
    size: f32,
    selected: Option<SharedString>,
    on_change: Option<Handler<SharedString>>,
    overlay: Option<Overlay>,
    om: ScopeOm,
    shell: Shell<ScopeReading>,
}

impl Scope {
    /// A scanning scope with `blips` on it.
    pub fn new(id: impl Into<ElementId>, blips: impl Into<Rc<[ScopeBlip]>>) -> Self {
        Self {
            id: id.into(),
            blips: blips.into(),
            sweep: ScopeSweep::Scanning,
            angle: None,
            clock: None,
            size: PLOT_SIZE as f32,
            selected: None,
            on_change: None,
            overlay: None,
            om: ScopeOm::new(),
            shell: Shell::default(),
        }
    }

    /// What the sweep does.
    pub fn sweep(mut self, sweep: ScopeSweep) -> Self {
        self.sweep = sweep;
        self
    }

    /// Hold the sweep at an angle in degrees clockwise from the top.
    pub fn angle(mut self, angle: impl Into<Option<f64>>) -> Self {
        self.angle = angle.into();
        self
    }

    /// Turn the sweep by this clock. Without one it runs at 15 frames a second.
    pub fn clock(mut self, clock: &Clock) -> Self {
        self.clock = Some(clock.clone());
        self
    }

    /// The side of the square plot in pixels. The default is 128.
    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    /// The id of the picked contact.
    pub fn selected(mut self, id: impl Into<SharedString>) -> Self {
        self.selected = Some(id.into());
        self
    }

    /// Turn every contact into a button, and run this with the id of the one that is pressed.
    pub fn on_change(
        mut self,
        on_change: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(on_change));
        self
    }

    /// Draw vectors, zones or callouts over the sweep and under the contacts. What this returns
    /// fills the plot. Place its parts with [`ScopePlot::project`].
    pub fn overlay<E: IntoElement>(
        mut self,
        draw: impl FnOnce(&ScopePlot, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.overlay = Some(Box::new(|plot, window, cx| {
            draw(plot, window, cx).into_any_element()
        }));
        self
    }

    /// Set the optional parts.
    pub fn om(mut self, om: ScopeOm) -> Self {
        self.om = om;
        self
    }
}

/// The turning sweep. It listens to a clock only while there is something to see.
struct Motion {
    clock: Clock,
    angle: f64,
    turning: bool,
    /// Whether any of the plot was in view when it was last drawn.
    visible: bool,
    ticking: Option<Subscription>,
}

/// Degrees in a millisecond, for a turn of six seconds.
const SPEED: f64 = 0.06;

impl Motion {
    fn follow(&mut self, clock: Option<&Clock>, turning: bool, cx: &mut Context<Self>) {
        if let Some(clock) = clock
            && clock.entity() != self.clock.entity()
        {
            self.clock = clock.clone();
            self.ticking = None;
        }
        self.turning = turning;
        self.sync(cx);
    }

    fn see(&mut self, visible: bool, cx: &mut Context<Self>) {
        self.visible = visible;
        self.sync(cx);
    }

    fn sync(&mut self, cx: &mut Context<Self>) {
        if !(self.turning && self.visible) {
            self.ticking = None;
        } else if self.ticking.is_none() {
            let motion = cx.weak_entity();
            let clock = self.clock.clone();
            self.ticking = Some(clock.subscribe(Channel::Motion, cx, move |ms, cx| {
                motion
                    .update(cx, |motion, cx| {
                        motion.angle = (motion.angle + ms * SPEED) % 360.0;
                        cx.notify();
                    })
                    .ok();
            }));
        }
    }
}

/// Visit the cells of a line from the center out to the rim, on a plot of `side` cells.
fn radial(angle: f64, side: f64, mut visit: impl FnMut(i32, i32)) {
    let (center, reach) = (side / 2.0, side * 0.42);
    let (sin, cos) = angle.to_radians().sin_cos();
    let mut x = center.floor() as i32;
    let mut y = x;
    let (to_x, to_y) = (round(center + sin * reach), round(center - cos * reach));
    let (dx, dy) = ((to_x - x).abs(), (to_y - y).abs());
    let (step_x, step_y) = (if x < to_x { 1 } else { -1 }, if y < to_y { 1 } else { -1 });
    let mut error = dx - dy;
    loop {
        visit(x, y);
        if x == to_x && y == to_y {
            break;
        }
        let twice = 2 * error;
        if twice > -dy {
            error -= dy;
            x += step_x;
        }
        if twice < dx {
            error += dx;
            y += step_y;
        }
    }
}

/// Draw the sweep in cells of two pixels, and its afterglow: seven lines behind it, a 32nd of a
/// turn apart, inked on every other pixel.
fn draw_sweep(pen: &mut Pen, angle: f64, side: f32, theme: &Theme) {
    let side = f64::from(side);
    for age in 1..8 {
        radial(angle - f64::from(age) * 360.0 / 32.0, side, |x, y| {
            if (x + y) % 2 == 0 {
                pen.rect(x as f32, y as f32, 1.0, 1.0, theme.line);
            }
        });
    }
    radial(angle, side / 2.0, |x, y| {
        pen.rect(2.0 * x as f32, 2.0 * y as f32, 2.0, 2.0, theme.green);
    });
}

/// The top of a tag, relative to its contact. A tag stays inside the plot.
fn tag_top(y: i32, side: i32) -> i32 {
    (side - 16 - y).min(-8).max(1 - y)
}

impl ScopeReading {
    fn describe(&self, tags: bool) -> String {
        let scope = match self.sweep {
            ScopeSweep::Scanning => "scanning scope",
            ScopeSweep::Still => "still scope",
            ScopeSweep::Off => "scope",
        };
        let mut text = String::from(scope);
        for blip in self.blips.iter() {
            text.push_str(", ");
            if let Some(tag) = blip.tag.as_ref().filter(|_| tags) {
                text.push_str(tag);
                text.push(' ');
            }
            let (x, y) = (number::text(blip.point.x), number::text(blip.point.y));
            text.push_str(&format!("{} X {x} Y {y}", blip.kind.name()));
        }
        text
    }
}

/// The box around a contact, for the pointer to hit.
const TARGET: f32 = 17.0;

/// Center something of `size` pixels on a contact's pixel, rounding toward it.
fn centered(at: i32, size: f32) -> f32 {
    at as f32 + (1.0 - size / 2.0).floor()
}

fn button(
    id: &ElementId,
    blip: &ScopeBlip,
    selected: bool,
    on_change: Handler<SharedString>,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let theme = Theme::of(cx);
    let control = Control::new(
        &(key(id, "blip"), blip.id.clone()).into(),
        false,
        window,
        cx,
    );
    let outline = if control.focus_visible(window) {
        Some(theme.blue)
    } else if selected {
        Some(theme.pink)
    } else if control.hovered() {
        Some(theme.muted)
    } else {
        None
    };
    let target = div()
        .relative()
        .size(px(TARGET))
        .children(outline.map(|color| ring(color).inset(px(-1.0))));
    let id = blip.id.clone();
    control
        .attach(target, cx)
        .role(Role::Button)
        .aria_label(format!("Select {}", blip.name()))
        .aria_toggled(selected.into())
        .on_key_down(claim_activation)
        .on_click(move |_, window, cx| on_change(&id, window, cx))
}

impl Regions for Scope {
    type Reading = ScopeReading;

    fn shell(&mut self) -> &mut Shell<ScopeReading> {
        &mut self.shell
    }
}

impl RenderOnce for Scope {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let side = expect("Scope", pixels(self.size, 48.0));
        let plot = ScopePlot { size: side };
        let turning =
            self.sweep == ScopeSweep::Scanning && self.angle.is_none() && !cx.reduce_motion();
        let motion = window.use_keyed_state(key(&self.id, "sweep"), cx, |_, cx| Motion {
            clock: self
                .clock
                .clone()
                .unwrap_or_else(|| Clock::new(Fps::default(), cx)),
            angle: 0.0,
            turning,
            visible: false,
            ticking: None,
        });
        motion.update(cx, |motion, cx| {
            motion.follow(self.clock.as_ref(), turning, cx);
        });
        let reading = ScopeReading {
            angle: self.angle.unwrap_or(match self.sweep {
                ScopeSweep::Still => 45.0,
                ScopeSweep::Scanning | ScopeSweep::Off => motion.read(cx).angle,
            }),
            blips: self.blips,
            sweep: self.sweep,
            selected: self.selected,
        };

        let om = self.om;
        let rings = || {
            Grid::new()
                .system(GridSystem::Polar)
                .om(GridOm::new().center(false))
        };
        let fit = |grid: Grid| grid.backdrop(PAD_RANGE, PAD_RANGE, side);
        let grid = om.range_grid.render_with(&reading, rings, fit, window, cx);
        // A label sits a pixel low, and the caption does not.
        let raise = |label: Label| {
            let label = label.tone_or(Tone::Muted).inside();
            div().mt(px(-1.0)).child(label)
        };
        let scope = || Label::new("SCOPE");
        let caption = om.caption.render_with(&reading, scope, raise, window, cx);
        let overlay = self.overlay.map(|draw| draw(&plot, window, cx));

        let sweep = (reading.sweep != ScopeSweep::Off).then(|| {
            let (angle, theme) = (reading.angle, theme.clone());
            drawing(side, side, move |pen, _| {
                draw_sweep(pen, angle, side, &theme);
            })
        });
        let mut contacts = Vec::new();
        for blip in reading.blips.iter() {
            let Pixel { x, y } = plot.pixel(blip.point);
            let tone = blip.tone.unwrap_or(blip.kind.default_tone());
            let tag = blip.tag.clone().filter(|_| om.tags).map(|tag| {
                let text = Text::new(tag).color(theme.ink);
                let left = x as f32 > side / 2.0;
                let tag = div()
                    .absolute()
                    .top(px((y + tag_top(y, side as i32)) as f32))
                    .h(px(15.0))
                    .px(px(2.0))
                    .bg(theme.tone(tone));
                if left {
                    tag.right(px(side - (x - 7) as f32))
                } else {
                    tag.left(px((x + 8) as f32))
                }
                .child(text)
            });
            let (width, height) = blip.kind.size();
            let mark = div()
                .absolute()
                .left(px(centered(x, width)))
                .top(px(centered(y, height)))
                .child(Blip::new(blip.kind).tone(tone));
            let target = self.on_change.clone().map(|on_change| {
                let selected = reading.selected.as_ref() == Some(&blip.id);
                let button = button(&self.id, blip, selected, on_change, window, cx);
                button
                    .absolute()
                    .left(px(centered(x, TARGET)))
                    .top(px(centered(y, TARGET)))
            });
            contacts.push(
                div()
                    .absolute()
                    .inset_0()
                    .children(tag)
                    .child(mark)
                    .children(target),
            );
        }

        let sight = canvas(
            |_, _, _| (),
            move |bounds: Bounds<Pixels>, (), window, cx| {
                let shown = bounds.intersect(&window.content_mask().bounds);
                let visible = shown.size.width > px(0.0) && shown.size.height > px(0.0);
                motion.update(cx, |motion, cx| motion.see(visible, cx));
            },
        );
        let layer = || div().absolute().inset_0();
        let role = if self.on_change.is_some() {
            Role::Group
        } else {
            Role::Image
        };
        let core = div()
            .id(self.id)
            .role(role)
            .aria_label(reading.describe(om.tags))
            .relative()
            .flex_none()
            .size(px(side))
            .overflow_hidden()
            .bg(theme.ink)
            .child(sight.absolute().inset_0())
            .children(grid.map(|grid| layer().child(grid)))
            .children(sweep.map(|sweep| sweep.absolute().inset_0()))
            .children(overlay.map(|overlay| layer().child(overlay)))
            .children(contacts)
            .children(caption.map(|caption| {
                div()
                    .absolute()
                    .left(px(3.0))
                    .bottom(px(2.0))
                    .min_w(px(43.0))
                    .h(px(15.0))
                    .pl(px(1.0))
                    .bg(theme.ink)
                    .child(caption)
            }))
            .child(ring(theme.line));
        self.shell.wrap(&reading, core, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cells(angle: f64, side: f64) -> Vec<(i32, i32)> {
        let mut cells = Vec::new();
        radial(angle, side, |x, y| cells.push((x, y)));
        cells
    }

    #[test]
    fn the_sweep_runs_from_the_center_to_the_rim() {
        assert_eq!(cells(0.0, 64.0).first(), Some(&(32, 32)));
        assert_eq!(cells(0.0, 64.0).last(), Some(&(32, 5)));
        assert_eq!(cells(90.0, 64.0).last(), Some(&(59, 32)));
        assert_eq!(cells(180.0, 64.0).last(), Some(&(32, 59)));
        assert_eq!(cells(-90.0, 64.0).last(), Some(&(5, 32)));
    }

    #[test]
    fn tags_stay_inside_the_plot() {
        assert_eq!(tag_top(64, 128), -8);
        assert_eq!(tag_top(2, 128), -1);
        assert_eq!(tag_top(126, 128), -14);
    }

    #[test]
    fn marks_of_any_size_sit_on_whole_pixels() {
        assert_eq!(centered(40, 1.0), 40.0);
        assert_eq!(centered(40, 3.0), 39.0);
        assert_eq!(centered(40, 7.0), 37.0);
        assert_eq!(centered(40, 10.0), 36.0);
        assert_eq!(centered(40, 17.0), 32.0);
    }

    #[test]
    fn describes_every_contact() {
        let reading = ScopeReading {
            blips: [ScopeBlip::new("a", (-24.0, 12.0), BlipKind::Cross).tag("A1")].into(),
            sweep: ScopeSweep::Still,
            angle: 45.0,
            selected: None,
        };
        assert_eq!(reading.describe(true), "still scope, A1 cross X -24 Y 12");
        assert_eq!(reading.describe(false), "still scope, cross X -24 Y 12");
    }

    #[test]
    fn overlays_share_the_projection() {
        let plot = ScopePlot { size: 256.0 };
        assert_eq!(plot.project((32.0, 32.0)), gpui::point(px(192.0), px(64.0)));
    }
}
