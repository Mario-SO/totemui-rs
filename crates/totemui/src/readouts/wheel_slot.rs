use gpui::{
    App, IntoElement, ParentElement, Pixels, RenderOnce, SharedString, Styled, Window, div,
    prelude::FluentBuilder, px,
};

use crate::internal::frame::{Announcement, Readout, Regions, Shell};
use crate::internal::text::{TIGHT, Text};
use crate::theme::Theme;

/// Whether a [`WheelSlot`] is the one the wheel points at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum WheelSlotState {
    /// The wheel points at it.
    #[default]
    Selected,
    /// The wheel points elsewhere.
    Idle,
}

/// The right edge of a [`WheelSlot`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum WheelSlotEdge {
    /// Straight.
    #[default]
    Square,
    /// With a notch beside its upper corner, in the color of the background. It shows where the
    /// slot lies on something brighter.
    Notched,
}

/// What a [`WheelSlot`] shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WheelSlotReading {
    /// What the slot holds.
    pub label: SharedString,
    /// Whether the wheel points at it.
    pub state: WheelSlotState,
    /// Its right edge.
    pub edge: WheelSlotEdge,
    /// Whether it is pinned.
    pub pinned: bool,
}

/// The optional parts of a [`WheelSlot`]. All are off by default.
#[derive(Clone, Copy, Debug, Default)]
pub struct WheelSlotOm {
    pinned: bool,
}

impl WheelSlotOm {
    /// No parts.
    pub fn new() -> Self {
        Self::default()
    }

    /// Mark the slot as pinned.
    pub fn pinned(mut self, pinned: bool) -> Self {
        self.pinned = pinned;
        self
    }
}

/// The name of one choice on a wheel.
///
/// [`WheelSelector`](crate::WheelSelector) sets these around a dial.
///
/// ```
/// use totemui::{WheelSlot, WheelSlotOm, WheelSlotState};
///
/// let slot = WheelSlot::new("SYNTH")
///     .state(WheelSlotState::Idle)
///     .om(WheelSlotOm::new().pinned(true));
/// ```
#[derive(IntoElement)]
pub struct WheelSlot {
    label: SharedString,
    state: WheelSlotState,
    edge: WheelSlotEdge,
    om: WheelSlotOm,
    shell: Shell<WheelSlotReading>,
}

impl WheelSlot {
    /// The height in pixels.
    pub(crate) const HEIGHT: f32 = 15.0;

    /// A selected slot that says `label`.
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            state: WheelSlotState::Selected,
            edge: WheelSlotEdge::Square,
            om: WheelSlotOm::new(),
            shell: Shell::default(),
        }
    }

    /// Whether the wheel points at it.
    pub fn state(mut self, state: WheelSlotState) -> Self {
        self.state = state;
        self
    }

    /// The right edge.
    pub fn edge(mut self, edge: WheelSlotEdge) -> Self {
        self.edge = edge;
        self
    }

    /// Set the optional parts.
    pub fn om(mut self, om: WheelSlotOm) -> Self {
        self.om = om;
        self
    }

    fn text(&self) -> Text {
        Text::new(self.label.clone()).tracking(TIGHT)
    }

    /// The width in whole pixels.
    pub(crate) fn width(&self, theme: &Theme, window: &Window) -> Pixels {
        // An idle slot has a border, and a pixel less inside it.
        let edges = match self.state {
            WheelSlotState::Selected => 4.5,
            WheelSlotState::Idle => 5.5,
        };
        let pin = if self.om.pinned { 7.0 } else { 0.0 };
        self.text().boxed(edges + pin, theme, window)
    }
}

impl Regions for WheelSlot {
    type Reading = WheelSlotReading;

    fn shell(&mut self) -> &mut Shell<WheelSlotReading> {
        &mut self.shell
    }
}

impl Readout for WheelSlot {}

impl RenderOnce for WheelSlot {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let width = self.width(&theme, window);
        let text = self.text();
        let reading = WheelSlotReading {
            label: self.label,
            state: self.state,
            edge: self.edge,
            pinned: self.om.pinned,
        };
        let idle = reading.state == WheelSlotState::Idle;
        let (fill, ink) = if idle {
            (theme.ink, theme.paper)
        } else {
            (theme.paper, theme.ink)
        };

        let slot = div()
            .flex()
            .items_start()
            .gap(px(2.0))
            .size_full()
            .pl(px(2.0))
            .line_height(px(11.0))
            .bg(fill)
            .when(idle, |slot| slot.border(px(1.0)).border_color(theme.muted))
            .child(text.lowered().color(ink))
            .when(reading.pinned, |slot| {
                slot.child(div().flex_none().size(px(5.0)).bg(theme.pink))
            });
        let core = div()
            .relative()
            .flex_none()
            .w(width)
            .h(px(Self::HEIGHT))
            .child(slot)
            .when(reading.edge == WheelSlotEdge::Notched, |core| {
                let notch = div().absolute().top_0().left(width + px(2.0));
                core.child(notch.size(px(2.0)).bg(theme.ink))
            });
        let name = if reading.pinned {
            format!("{}, pinned", reading.label).into()
        } else {
            reading.label.clone()
        };
        self.shell
            .announce(&reading, Announcement::text(name), core, window, cx)
    }
}
