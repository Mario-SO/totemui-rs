//! Colors, font and spacing.

use std::rc::Rc;

use gpui::{
    AnyElement, App, Global, Hsla, IntoElement, ParentElement, Pixels, RenderOnce, SharedString,
    Window, div, px, rgb,
};

use crate::internal::scope::{Scope, Scoped};
use crate::types::{Face, Tone};

/// The family name of the bundled font.
pub const FONT_FAMILY: &str = "Departure Mono";

/// The tokens every component draws with.
///
/// [`init`](crate::init) installs the default theme. Replace it for the whole app with
/// [`Theme::set`], or for part of a window with [`ThemeScope`].
#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    /// The font family. Glyphs should be 7 pixels wide at 11 pixels.
    pub font: SharedString,
    /// The background, and text on a bright fill.
    pub ink: Hsla,
    /// Raised surfaces and hovered controls.
    pub panel: Hsla,
    /// Rules, borders and empty tracks.
    pub line: Hsla,
    /// Secondary text and idle controls.
    pub muted: Hsla,
    /// Primary text.
    pub paper: Hsla,
    /// See [`Face::Blue`].
    pub blue: Hsla,
    /// See [`Face::Green`].
    pub green: Hsla,
    /// See [`Face::Red`].
    pub red: Hsla,
    /// See [`Face::Pink`].
    pub pink: Hsla,
    /// The space between a component and the regions around it.
    pub gap: Pixels,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            font: FONT_FAMILY.into(),
            ink: rgb(0x07070a).into(),
            panel: rgb(0x101015).into(),
            line: rgb(0x3c3c44).into(),
            muted: rgb(0x8a8a92).into(),
            paper: rgb(0xecebe6).into(),
            blue: rgb(0x7aa8ff).into(),
            green: rgb(0x3ee0a8).into(),
            red: rgb(0xff5c5c).into(),
            pink: rgb(0xf08ccc).into(),
            gap: px(8.),
        }
    }
}

impl Theme {
    /// The theme in force for the element being rendered.
    pub fn of(cx: &App) -> Rc<Self> {
        Scope::<Rc<Self>>::current(cx)
            .or_else(|| cx.try_global::<Installed>().map(|theme| theme.0.clone()))
            .unwrap_or_default()
    }

    /// Replace the app's theme and redraw every window.
    pub fn set(self, cx: &mut App) {
        cx.set_global(Installed(Rc::new(self)));
        cx.refresh_windows();
    }

    /// The color of a tone.
    pub fn tone(&self, tone: Tone) -> Hsla {
        match tone {
            Tone::Paper => self.paper,
            Tone::Muted => self.muted,
            Tone::Blue => self.blue,
            Tone::Green => self.green,
            Tone::Red => self.red,
            Tone::Pink => self.pink,
        }
    }

    /// The color of a face.
    pub fn face(&self, face: Face) -> Hsla {
        self.tone(face.into())
    }
}

struct Installed(Rc<Theme>);

impl Global for Installed {}

/// Draws its children with another theme.
///
/// Read [`Theme::of`] inside a component's `render` to follow it. A view is rendered while its
/// scope is open, so this reaches through entities as well.
#[derive(IntoElement)]
pub struct ThemeScope {
    theme: Rc<Theme>,
    children: Vec<AnyElement>,
}

impl ThemeScope {
    /// Draw the children with `theme`.
    pub fn new(theme: Theme) -> Self {
        Self {
            theme: Rc::new(theme),
            children: Vec::new(),
        }
    }
}

impl ParentElement for ThemeScope {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ThemeScope {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        Scoped::new(self.theme, div().children(self.children))
    }
}
