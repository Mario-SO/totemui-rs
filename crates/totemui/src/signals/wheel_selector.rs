use std::rc::Rc;

use gpui::{
    App, CursorStyle, ElementId, Entity, InteractiveElement, IntoElement, KeyDownEvent,
    ParentElement, RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled, Window, div,
    prelude::FluentBuilder, px,
};

use crate::internal::control::{Control, is_plain, ring};
use crate::internal::frame::{Regions, Shell};
use crate::internal::pointer::{Drag, Phase, drag_sheet, hover_sheet};
use crate::internal::state::{Bindable, Handler, key};
use crate::internal::trace::round;
use crate::readouts::{IdeaWheel, IdeaWheelOm, WheelItem, WheelSlot, WheelSlotOm, WheelSlotState};
use crate::theme::Theme;

/// What a [`WheelSelector`] shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WheelSelectorReading {
    /// What it selects.
    pub label: SharedString,
    /// Every choice, clockwise from the top.
    pub items: Rc<[WheelItem]>,
    /// The id of the picked choice.
    pub value: SharedString,
    /// The picked choice, unless the value fits none.
    pub selected: Option<WheelItem>,
    /// The choice under the needle while the pointer aims.
    pub aimed: Option<WheelItem>,
    /// Whether it ignores input.
    pub disabled: bool,
}

/// The optional parts of a [`WheelSelector`]. It has slots and a needle unless told otherwise.
#[derive(Clone, Copy, Debug)]
pub struct WheelSelectorOm {
    slots: bool,
    needle: bool,
    caption: bool,
}

impl Default for WheelSelectorOm {
    fn default() -> Self {
        Self {
            slots: true,
            needle: true,
            caption: false,
        }
    }
}

impl WheelSelectorOm {
    /// Slots and a needle.
    pub fn new() -> Self {
        Self::default()
    }

    /// No parts.
    pub fn none() -> Self {
        Self::new().slots(false).needle(false)
    }

    /// Name the choices around the dial.
    pub fn slots(mut self, slots: bool) -> Self {
        self.slots = slots;
        self
    }

    /// Point at the choice.
    pub fn needle(mut self, needle: bool) -> Self {
        self.needle = needle;
        self
    }

    /// Write WHEEL below the dial.
    pub fn caption(mut self, caption: bool) -> Self {
        self.caption = caption;
        self
    }
}

/// One choice out of several around a dial.
///
/// The needle follows the pointer, and a click picks the choice it points at. The arrow keys, Home
/// and End move the choice.
///
/// ```
/// use totemui::{WheelItem, WheelSelector};
///
/// let heading = WheelSelector::new("heading", "HEADING", "e", [
///     WheelItem::new("n", "N"),
///     WheelItem::new("e", "E"),
///     WheelItem::new("s", "S"),
///     WheelItem::new("w", "W").pinned(true),
/// ]);
/// ```
#[derive(IntoElement)]
pub struct WheelSelector {
    id: ElementId,
    label: SharedString,
    value: SharedString,
    items: Rc<[WheelItem]>,
    disabled: bool,
    on_change: Option<Handler<SharedString>>,
    om: WheelSelectorOm,
    shell: Shell<WheelSelectorReading>,
}

impl WheelSelector {
    /// A wheel for `label`, on the choice whose id is `value`. The choices are evenly spaced,
    /// clockwise from the top.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        value: impl Into<SharedString>,
        items: impl Into<Rc<[WheelItem]>>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            value: value.into(),
            items: items.into(),
            disabled: false,
            on_change: None,
            om: WheelSelectorOm::new(),
            shell: Shell::default(),
        }
    }

    /// Take over the value: run this with each new one, and pass it back in `value`.
    pub fn on_change(
        mut self,
        on_change: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(on_change));
        self
    }

    /// Ignore input.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Set the optional parts.
    pub fn om(mut self, om: WheelSelectorOm) -> Self {
        self.om = om;
        self
    }
}

/// The size of a wheel with its slots, in pixels.
const WIDTH: f32 = 254.0;
const HEIGHT: f32 = 192.0;

/// How close to the hub the pointer aims at nothing, in pixels.
const HUB: f64 = 6.0;

/// Where the middle of a slot goes. It sits where a ray from the hub meets a rounded box, so that
/// wide labels clear the dial.
fn slot_center(index: usize, count: usize) -> (i32, i32) {
    let angle = index as f64 * std::f64::consts::TAU / count as f64;
    let (x, y) = angle.sin_cos();
    let along = (x.powi(4) + y.powi(4)).powf(-0.25);
    (
        round(f64::from(WIDTH) / 2.0 + x * along * 90.0),
        round(f64::from(HEIGHT) / 2.0 - y * along * 82.0),
    )
}

/// The slot closest to an angle.
fn slot_at(angle: f64, count: usize) -> Option<usize> {
    (round(angle * count as f64 / 360.0) as usize).checked_rem(count)
}

/// The direction from the hub to the pointer, in degrees clockwise from the top.
fn direction(dx: f64, dy: f64) -> Option<f64> {
    (dx.hypot(dy) >= HUB).then(|| (dx.atan2(-dy).to_degrees() + 360.0) % 360.0)
}

/// Where a key moves the choice, as an index among `count` items.
fn destination(key: &str, index: Option<usize>, count: usize) -> Option<usize> {
    let last = count.checked_sub(1)?;
    Some(match key {
        "right" | "up" => index.map_or(0, |index| (index + 1) % count),
        "left" | "down" => index.map_or(last, |index| (index + last) % count),
        "home" => 0,
        "end" => last,
        _ => return None,
    })
}

/// Follows the pointer around the dial, and picks what it points at.
#[derive(Clone)]
struct Needle {
    items: Rc<[WheelItem]>,
    value: Bindable<SharedString>,
    angle: Entity<Option<f64>>,
    /// The middle of the dial, in pixels.
    hub: (f64, f64),
    disabled: bool,
}

impl Needle {
    fn turn(&self, angle: Option<f64>, cx: &mut App) {
        self.angle.update(cx, |current, cx| {
            if *current != angle {
                *current = angle;
                cx.notify();
            }
        });
    }

    fn aim(&self, x: f64, y: f64, cx: &mut App) {
        if !self.disabled {
            self.turn(direction(x - self.hub.0, y - self.hub.1), cx);
        }
    }

    /// The place of the item the pointer aims at.
    fn aimed(&self, cx: &App) -> Option<usize> {
        let angle = self.angle.read(cx).filter(|_| !self.disabled)?;
        slot_at(angle, self.items.len())
    }

    fn drag(&self, drag: &Drag, window: &mut Window, cx: &mut App) {
        match drag.phase {
            Phase::Start | Phase::Move => self.aim(drag.x, drag.y, cx),
            Phase::End => {
                self.aim(drag.x, drag.y, cx);
                if let Some(index) = self.aimed(cx) {
                    self.value.set(self.items[index].id.clone(), window, cx);
                }
                self.turn(None, cx);
            }
            Phase::Lost => self.turn(None, cx),
        }
    }

    fn press(&self, event: &KeyDownEvent, window: &mut Window, cx: &mut App) {
        let current = self.value.get(cx);
        let index = self.items.iter().position(|item| item.id == current);
        if is_plain(event)
            && let Some(next) = destination(&event.keystroke.key, index, self.items.len())
        {
            cx.stop_propagation();
            self.value.set(self.items[next].id.clone(), window, cx);
            self.turn(None, cx);
        }
    }
}

impl Regions for WheelSelector {
    type Reading = WheelSelectorReading;

    fn shell(&mut self) -> &mut Shell<WheelSelectorReading> {
        &mut self.shell
    }
}

impl RenderOnce for WheelSelector {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let Self {
            id,
            items,
            disabled,
            om,
            ..
        } = self;
        let control = Control::new(&id, disabled, window, cx);
        let value = Bindable::new(&id, self.value, self.on_change, window, cx);
        let current = value.get(cx);
        let (width, height) = if om.slots {
            (WIDTH, HEIGHT)
        } else {
            (IdeaWheel::DIAL, IdeaWheel::DIAL)
        };
        let needle = Needle {
            items: items.clone(),
            value,
            angle: window.use_keyed_state(key(&id, "aim"), cx, |_, _| None),
            // A caption can hang below the dial.
            hub: (f64::from(width) / 2.0, f64::from(height) / 2.0),
            disabled,
        };
        let index = items.iter().position(|item| item.id == current);
        let aimed = needle.aimed(cx);
        let shown = aimed.or(index);
        let reading = WheelSelectorReading {
            label: self.label,
            value: current,
            selected: index.map(|index| items[index].clone()),
            aimed: aimed.map(|index| items[index].clone()),
            items,
            disabled,
        };
        let items = &reading.items;

        let selection = shown.map(|index| items[index].id.clone());
        let angle = needle.angle.read(cx).filter(|_| !disabled);
        let dial = IdeaWheel::new(selection.unwrap_or_default(), items.clone())
            .angle(angle)
            .om(IdeaWheelOm::new().needle(om.needle).caption(om.caption));
        let slots = items.iter().enumerate().filter(|_| om.slots);
        let slots: Vec<_> = slots
            .map(|(index, item)| {
                let slot = WheelSlot::new(item.label.clone())
                    .state(if shown == Some(index) {
                        WheelSlotState::Selected
                    } else {
                        WheelSlotState::Idle
                    })
                    .om(WheelSlotOm::new().pinned(item.pinned));
                let (x, y) = slot_center(index, items.len());
                let left = (px(x as f32) - slot.width(&theme, window) / 2.0).round();
                let top = y as f32 - (WheelSlot::HEIGHT / 2.0).floor();
                div().absolute().left(left).top(px(top)).child(slot)
            })
            .collect();

        let sheet = drag_sheet(&id, !disabled, window, cx, {
            let needle = needle.clone();
            move |drag, window, cx| needle.drag(drag, window, cx)
        });
        let hover = (!disabled).then(|| {
            let needle = needle.clone();
            hover_sheet(
                &id,
                CursorStyle::Crosshair,
                window,
                cx,
                move |place, _, cx| match place {
                    Some((x, y)) => needle.aim(x, y, cx),
                    None => needle.turn(None, cx),
                },
            )
        });

        let focused = control.focus_visible(window);
        let wheel = div()
            .relative()
            .flex_none()
            .flex()
            .items_start()
            .justify_center()
            .when(om.slots, |wheel| {
                let caption = if om.caption { IdeaWheel::CAPTION } else { 0.0 };
                let above = (HEIGHT - IdeaWheel::DIAL - caption) / 2.0;
                wheel.w(px(WIDTH)).h(px(HEIGHT)).pt(px(above.floor()))
            })
            .child(dial)
            .children(slots)
            // The ring goes around the wheel, because the dial fills it to the edge.
            .when(focused, |wheel| {
                wheel.child(ring(theme.blue).inset(px(-1.0)))
            })
            .child(sheet)
            .children(hover);
        // A slider counts from one, and has a place even without a choice.
        let place = index.map_or(1, |index| index + 1);
        let places = items.len().max(1);
        let text = reading
            .selected
            .as_ref()
            .map_or("None".into(), |item| item.label.clone());
        let core = control
            .attach(wheel, cx)
            .role(Role::Slider)
            .aria_label(reading.label.clone())
            .aria_value(text)
            .aria_numeric_value(place as f64)
            .aria_min_numeric_value(1.0)
            .aria_max_numeric_value(places as f64)
            .when(!disabled, |wheel| {
                wheel.on_key_down(move |event, window, cx| needle.press(event, window, cx))
            });
        self.shell.wrap(&reading, core, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slots_surround_the_dial() {
        assert_eq!(slot_center(0, 8), (127, 14));
        assert_eq!(slot_center(2, 8), (217, 96));
        assert_eq!(slot_center(4, 8), (127, 178));
        assert_eq!(slot_center(6, 8), (37, 96));
    }

    #[test]
    fn the_closest_slot_takes_the_needle() {
        assert_eq!(slot_at(0.0, 8), Some(0));
        assert_eq!(slot_at(50.0, 8), Some(1));
        assert_eq!(slot_at(359.0, 8), Some(0));
        assert_eq!(slot_at(90.0, 0), None);
    }

    #[test]
    fn directions_turn_clockwise_from_the_top() {
        assert_eq!(direction(0.0, -50.0), Some(0.0));
        assert_eq!(direction(50.0, 0.0), Some(90.0));
        assert_eq!(direction(-50.0, 0.0), Some(270.0));
        assert_eq!(direction(3.0, 3.0), None);
    }

    #[test]
    fn keys_go_around() {
        assert_eq!(destination("right", Some(7), 8), Some(0));
        assert_eq!(destination("down", Some(0), 8), Some(7));
        assert_eq!(destination("up", None, 8), Some(0));
        assert_eq!(destination("left", None, 8), Some(7));
        assert_eq!(destination("end", Some(1), 8), Some(7));
        assert_eq!(destination("home", None, 0), None);
        assert_eq!(destination("a", None, 8), None);
    }
}
