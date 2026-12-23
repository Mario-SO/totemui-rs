//! The views besides the catalog show components at work together.

use gpui::{AnyView, App, AppContext, Context, Entity, IntoElement, Render, Window};
use totemui::{Label, Tone};

use crate::shared::Shared;

mod catalog;
mod consoles;
mod instrument;
mod parallax;
mod recipes;
mod templates;

pub use catalog::Catalog;
#[cfg(feature = "screenshot")]
pub use catalog::block;

/// A composition with a page of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Recipes,
    Instrument,
    Consoles,
    Parallax,
    Templates,
}

impl View {
    pub const ALL: [Self; 5] = [
        Self::Recipes,
        Self::Instrument,
        Self::Consoles,
        Self::Parallax,
        Self::Templates,
    ];

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|view| view.name().eq_ignore_ascii_case(name))
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Recipes => "Recipes",
            Self::Instrument => "Instrument",
            Self::Consoles => "Consoles",
            Self::Parallax => "Parallax",
            Self::Templates => "Templates",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Recipes => "RECIPES",
            Self::Instrument => "INSTRUMENT",
            Self::Consoles => "CONSOLES",
            Self::Parallax => "PARALLAX",
            Self::Templates => "TEMPLATES",
        }
    }

    pub fn build(self, shared: Entity<Shared>, cx: &mut App) -> AnyView {
        match self {
            Self::Recipes => cx.new(|cx| recipes::Recipes::new(shared, cx)).into(),
            Self::Instrument => cx.new(|cx| instrument::Instrument::new(shared, cx)).into(),
            Self::Consoles => cx.new(|cx| consoles::Consoles::new(shared, cx)).into(),
            Self::Parallax => cx.new(|cx| parallax::Parallax::new(shared, cx)).into(),
            Self::Templates => cx.new(|cx| templates::Templates::new(shared, cx)).into(),
        }
    }
}

/// Stands in for a view that is not ported yet.
pub struct Pending;

impl Pending {
    pub fn new(_: Entity<Shared>, _: &mut Context<Self>) -> Self {
        Self
    }
}

impl Render for Pending {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Label::new("NOT PORTED YET").tone(Tone::Muted)
    }
}
