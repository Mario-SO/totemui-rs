//! The views besides the catalog show components at work together.

use gpui::{AnyView, App, AppContext, Context, Entity, IntoElement, Render, Window};
use totemui::{Label, Tone};

use crate::shared::Shared;

#[cfg(test)]
mod bench;
mod catalog;
mod consoles;
mod home;
mod instrument;
mod parallax;
mod parts;
mod recipes;
mod templates;

pub use catalog::Catalog;
#[cfg(feature = "screenshot")]
pub use catalog::block;

/// A composition with a page of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    /// The landing page, which opens first.
    Home,
    Recipes,
    Instrument,
    Consoles,
    Parallax,
    Templates,
    /// A row of the recipes, reached by name.
    Position,
    /// The instrument on its own, which opens from it.
    Board,
}

impl View {
    /// The views with a tab.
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
            .chain([Self::Home, Self::Position, Self::Board])
            .find(|view| view.name().eq_ignore_ascii_case(name))
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Home => "Home",
            Self::Recipes => "Recipes",
            Self::Instrument => "Instrument",
            Self::Consoles => "Consoles",
            Self::Parallax => "Parallax",
            Self::Templates => "Templates",
            Self::Position => "Position",
            Self::Board => "Board",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Home => "HOME",
            Self::Recipes => "RECIPES",
            Self::Instrument => "INSTRUMENT",
            Self::Consoles => "CONSOLES",
            Self::Parallax => "PARALLAX",
            Self::Templates => "TEMPLATES",
            Self::Position => "POSITION",
            Self::Board => "BOARD",
        }
    }

    pub fn build(self, shared: Entity<Shared>, cx: &mut App) -> AnyView {
        use recipes::{Anchor, Recipes};
        let mut recipes = |anchor| {
            cx.new(|cx| Recipes::new(shared.clone(), cx).at(anchor))
                .into()
        };
        match self {
            Self::Home => cx.new(|cx| home::Home::new(shared, cx)).into(),
            Self::Recipes => cx.new(|cx| Recipes::new(shared, cx)).into(),
            // The instrument is a row of the recipes.
            Self::Instrument => recipes(Anchor::Instrument),
            Self::Position => recipes(Anchor::Position),
            Self::Board => cx.new(|_| instrument::Board::new()).into(),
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
