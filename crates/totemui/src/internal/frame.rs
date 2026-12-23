//! The layout every component shares: a core, and optional regions around it.

use gpui::{
    AnyElement, App, Div, ElementId, InteractiveElement, IntoElement, ParentElement, Role,
    SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};

use crate::internal::part::{Region, region};
use crate::theme::Theme;

/// The size and line height of all text.
pub(crate) const FONT_SIZE: f32 = 11.0;
pub(crate) const LINE_HEIGHT: f32 = 13.0;

/// The regions around a component, and its place in the accessibility tree.
pub struct Shell<R> {
    id: Option<ElementId>,
    name: Option<SharedString>,
    above: Option<Region<R>>,
    leading: Option<Region<R>>,
    trailing: Option<Region<R>>,
    below: Option<Region<R>>,
    /// Whether the core takes all the room there is.
    pub(crate) fill: bool,
}

impl<R> Default for Shell<R> {
    fn default() -> Self {
        Self {
            id: None,
            name: None,
            above: None,
            leading: None,
            trailing: None,
            below: None,
            fill: false,
        }
    }
}

/// Four places around every component to draw something from its live reading.
///
/// ```
/// use totemui::{Label, Meter, prelude::*};
///
/// let meter = Meter::new(64)
///     .leading(|_, _, _| Label::new("IN"))
///     .trailing(|reading, _, _| Label::new(format!("{:.0}%", reading.fraction * 100.0)));
/// ```
pub trait Regions: Sized {
    /// What the component shows right now.
    type Reading: 'static;

    #[doc(hidden)]
    fn shell(&mut self) -> &mut Shell<Self::Reading>;

    /// Draw a region above the component.
    fn above<E: IntoElement>(
        mut self,
        draw: impl FnOnce(&Self::Reading, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.shell().above = Some(region(draw));
        self
    }

    /// Draw a region to the left of the component.
    fn leading<E: IntoElement>(
        mut self,
        draw: impl FnOnce(&Self::Reading, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.shell().leading = Some(region(draw));
        self
    }

    /// Draw a region to the right of the component.
    fn trailing<E: IntoElement>(
        mut self,
        draw: impl FnOnce(&Self::Reading, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.shell().trailing = Some(region(draw));
        self
    }

    /// Draw a region below the component.
    fn below<E: IntoElement>(
        mut self,
        draw: impl FnOnce(&Self::Reading, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.shell().below = Some(region(draw));
        self
    }
}

/// A component that only shows something.
pub trait Readout: Regions {
    /// Put the readout in the accessibility tree under this id.
    ///
    /// GPUI identifies accessible nodes by element id, so a readout without one is visible but
    /// silent. Give an id to a readout that says something its surroundings do not.
    fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.shell().id = Some(id.into());
        self
    }

    /// Tell assistive technology what this readout is of. It takes an [`id`](Readout::id) too.
    fn aria_label(mut self, name: impl Into<SharedString>) -> Self {
        self.shell().name = Some(name.into());
        self
    }
}

/// What a readout tells assistive technology.
pub(crate) struct Announcement {
    pub(crate) role: Role,
    pub(crate) label: SharedString,
    pub(crate) value: Option<SharedString>,
    /// The value, minimum and maximum of a gauge.
    pub(crate) range: Option<[f64; 3]>,
}

impl Announcement {
    pub(crate) fn new(role: Role, label: impl Into<SharedString>) -> Self {
        Self {
            role,
            label: label.into(),
            value: None,
            range: None,
        }
    }

    pub(crate) fn text(text: impl Into<SharedString>) -> Self {
        let text = text.into();
        Self {
            value: Some(text.clone()),
            ..Self::new(Role::Label, text)
        }
    }

    pub(crate) fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = Some(value.into());
        self
    }

    pub(crate) fn range(mut self, value: f64, min: f64, max: f64) -> Self {
        self.range = Some([value, min, max]);
        self
    }
}

impl<R: 'static> Shell<R> {
    /// Lay a control out. Its own elements carry the ids and roles.
    pub(crate) fn wrap(
        self,
        reading: &R,
        core: impl IntoElement,
        window: &mut Window,
        cx: &mut App,
    ) -> Div {
        let theme = Theme::of(cx);
        let gap = theme.gap;
        let fill = self.fill;
        let mut place = |draw: Option<Region<R>>| -> Option<AnyElement> {
            draw.map(|draw| draw(reading, window, cx))
        };
        let above = place(self.above);
        let leading = place(self.leading);
        let trailing = place(self.trailing);
        let below = place(self.below);

        div()
            .flex()
            .flex_col()
            .flex_none()
            .items_start()
            .max_w_full()
            .when(fill, |frame| frame.size_full())
            .font_family(theme.font.clone())
            .text_size(px(FONT_SIZE))
            .line_height(px(LINE_HEIGHT))
            .text_color(theme.paper)
            .when_some(above, |frame, above| {
                frame.child(div().flex().items_center().mb(gap).child(above))
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .max_w_full()
                    .when(fill, |row| row.w_full().flex_1().items_stretch())
                    .when_some(leading, |row, leading| {
                        row.child(div().flex().items_center().mr(gap).child(leading))
                    })
                    .child(core)
                    .when_some(trailing, |row, trailing| {
                        row.child(div().flex().items_center().ml(gap).child(trailing))
                    }),
            )
            .when_some(below, |frame, below| {
                frame.child(div().flex().items_center().mt(gap).child(below))
            })
    }

    /// The id the caller gave a readout, if any.
    pub(crate) fn id(&self) -> Option<&ElementId> {
        self.id.as_ref()
    }

    /// Announce a piece of the readout on its own, under a name that no other piece has. Like the
    /// readout, it stays silent until the caller gives an id.
    pub(crate) fn piece(
        &self,
        name: impl Into<SharedString>,
        announcement: Announcement,
        piece: Div,
    ) -> AnyElement {
        match &self.id {
            Some(id) => piece
                .id((id.clone(), name))
                .role(announcement.role)
                .aria_label(announcement.label)
                .when_some(announcement.value, |node, value| node.aria_value(value))
                .into_any_element(),
            None => piece.into_any_element(),
        }
    }

    /// Lay a readout out, and announce it if the caller gave it an id.
    pub(crate) fn announce(
        mut self,
        reading: &R,
        announcement: Announcement,
        core: impl IntoElement,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let id = self.id.take();
        let name = self.name.take().unwrap_or(announcement.label);
        let frame = self.wrap(reading, core, window, cx);
        let Some(id) = id else {
            return frame.into_any_element();
        };
        frame
            .id(id)
            .role(announcement.role)
            .aria_label(name)
            .when_some(announcement.value, |node, value| node.aria_value(value))
            .when_some(announcement.range, |node, [value, min, max]| {
                node.aria_numeric_value(value)
                    .aria_min_numeric_value(min)
                    .aria_max_numeric_value(max)
            })
            .into_any_element()
    }
}
