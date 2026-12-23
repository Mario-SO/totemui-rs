//! Optional parts of a component: its "optionally maximal" (OM) settings.

use gpui::{AnyElement, App, IntoElement, SharedString, Window};

use crate::readouts::Label;

/// Draws something from a component's live reading.
pub(crate) type Region<R> = Box<dyn FnOnce(&R, &mut Window, &mut App) -> AnyElement>;

pub(crate) fn region<R, E: IntoElement>(
    draw: impl FnOnce(&R, &mut Window, &mut App) -> E + 'static,
) -> Region<R> {
    Box::new(|reading, window, cx| draw(reading, window, cx).into_any_element())
}

/// An optional part that the component can supply on its own.
///
/// `true` and `false` show and hide it. [`Part::with`] adjusts the readout the component would
/// draw, and [`Part::custom`] draws something else in its place.
///
/// ```
/// # use totemui::{FaderOm, FaderReading, Label, Part, Treatment, Value};
/// let om = FaderOm::new()
///     .label(true)
///     .value(Part::with(|value: Value| value.treatment(Treatment::Plain)))
///     .scale(Part::custom(|reading: &FaderReading, _, _| {
///         Label::new(format!("OF {}", reading.max))
///     }));
/// ```
pub struct Part<R, C>(pub(crate) PartKind<R, C>);

pub(crate) enum PartKind<R, C> {
    Off,
    On,
    With(Box<dyn FnOnce(C) -> C>),
    Custom(Region<R>),
}

impl<R: 'static, C: 'static> Part<R, C> {
    /// Show the component's own readout after passing it through `adjust`.
    pub fn with(adjust: impl FnOnce(C) -> C + 'static) -> Self {
        Self(PartKind::With(Box::new(adjust)))
    }

    /// Draw something else here, from the component's live reading.
    pub fn custom<E: IntoElement>(
        draw: impl FnOnce(&R, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        Self(PartKind::Custom(region(draw)))
    }

    pub(crate) fn is_on(&self) -> bool {
        !matches!(self.0, PartKind::Off)
    }

    /// Draw the part. `base` is the readout the component supplies.
    pub(crate) fn render(
        self,
        reading: &R,
        base: impl FnOnce() -> C,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement>
    where
        C: IntoElement,
    {
        self.render_with(reading, base, |readout| readout, window, cx)
    }

    /// Draw the part, passing the readout through `finish` after the caller's adjustments. That
    /// is the place for defaults the caller may override.
    pub(crate) fn render_with<E: IntoElement>(
        self,
        reading: &R,
        base: impl FnOnce() -> C,
        finish: impl FnOnce(C) -> E,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        match self.0 {
            PartKind::Off => None,
            PartKind::On => Some(finish(base()).into_any_element()),
            PartKind::With(adjust) => Some(finish(adjust(base())).into_any_element()),
            PartKind::Custom(draw) => Some(draw(reading, window, cx)),
        }
    }
}

impl<R, C> Default for Part<R, C> {
    fn default() -> Self {
        Self(PartKind::Off)
    }
}

impl<R, C> From<bool> for Part<R, C> {
    fn from(on: bool) -> Self {
        Self(if on { PartKind::On } else { PartKind::Off })
    }
}

impl<R, C> From<Option<Self>> for Part<R, C> {
    fn from(part: Option<Self>) -> Self {
        part.unwrap_or_default()
    }
}

/// An optional part that needs something only the caller has.
///
/// Pass the readout itself, or `None` to leave it out, or [`Supplied::custom`] to draw from the
/// component's live reading. Where the part is a [`Label`], plain text will do.
///
/// ```
/// # use totemui::{Binding, FaderOm, Meter};
/// let monitoring = true;
/// let om = FaderOm::new()
///     .binding(Binding::key("K"))
///     .meter(monitoring.then(|| Meter::new(64)));
/// ```
pub struct Supplied<R, C>(pub(crate) SuppliedKind<R, C>);

pub(crate) enum SuppliedKind<R, C> {
    Off,
    Given(C),
    Custom(Region<R>),
}

impl<R: 'static, C: 'static> Supplied<R, C> {
    /// Draw something else here, from the component's live reading.
    pub fn custom<E: IntoElement>(
        draw: impl FnOnce(&R, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        Self(SuppliedKind::Custom(region(draw)))
    }

    pub(crate) fn is_on(&self) -> bool {
        !matches!(self.0, SuppliedKind::Off)
    }

    /// Draw the part, passing a supplied readout through `finish` first.
    pub(crate) fn render<E: IntoElement>(
        self,
        reading: &R,
        finish: impl FnOnce(C) -> E,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        match self.0 {
            SuppliedKind::Off => None,
            SuppliedKind::Given(given) => Some(finish(given).into_any_element()),
            SuppliedKind::Custom(draw) => Some(draw(reading, window, cx)),
        }
    }
}

impl<R, C> Default for Supplied<R, C> {
    fn default() -> Self {
        Self(SuppliedKind::Off)
    }
}

impl<R, C> From<C> for Supplied<R, C> {
    fn from(given: C) -> Self {
        Self(SuppliedKind::Given(given))
    }
}

impl<R, C> From<Option<C>> for Supplied<R, C> {
    fn from(given: Option<C>) -> Self {
        given.map_or_else(Self::default, Self::from)
    }
}

macro_rules! caption_from {
    ($($text:ty),*) => {$(
        impl<R> From<$text> for Supplied<R, Label> {
            fn from(text: $text) -> Self {
                Label::new(text).into()
            }
        }

        impl<R> From<Option<$text>> for Supplied<R, Label> {
            fn from(text: Option<$text>) -> Self {
                text.map(Label::new).into()
            }
        }

        impl<R: 'static> From<$text> for Part<R, Label> {
            fn from(text: $text) -> Self {
                Self::with(move |label: Label| label.text(text))
            }
        }
    )*};
}

impl<R> From<&'static str> for Supplied<R, SharedString> {
    fn from(text: &'static str) -> Self {
        Self(SuppliedKind::Given(text.into()))
    }
}

impl<R> From<String> for Supplied<R, SharedString> {
    fn from(text: String) -> Self {
        Self(SuppliedKind::Given(text.into()))
    }
}

caption_from!(&'static str, String, SharedString);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shorthands_switch_parts_on_and_off() {
        assert!(Part::<(), Label>::from(true).is_on());
        assert!(!Part::<(), Label>::from(false).is_on());
        assert!(Supplied::<(), Label>::from("HZ").is_on());
        assert!(!Supplied::<(), Label>::from(None::<Label>).is_on());
        assert!(!Supplied::<(), Label>::default().is_on());
    }
}
