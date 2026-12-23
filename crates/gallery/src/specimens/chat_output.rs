use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window};
use totemui::{ChatHighlight, ChatOutput, ChatOutputOm, ChatRun, ChatSize, Face};

use super::Specimen;
use crate::chrome::{Menu, StartsWith, choices, named, stack};
use crate::shared::Shared;

named!(ChatHighlight { Marker, Ink, Off });
named!(ChatSize { Reading, Compact });

/// An answer with its figures highlighted.
pub fn response() -> [ChatRun; 9] {
    [
        ChatRun::new("Play a click every "),
        ChatRun::new("10\u{a0}ms").highlight(Face::Blue),
        ChatRun::new(" and you get 100 clicks a second. They blend into a low buzz at "),
        ChatRun::new("100\u{a0}Hz").highlight(Face::Green),
        ChatRun::new(".\n\nCut the gap to "),
        ChatRun::new("5\u{a0}ms").highlight(Face::Pink),
        ChatRun::new(
            ". Twice as many clicks fit into each second, so the pitch rises an octave to ",
        ),
        ChatRun::new("200\u{a0}Hz").highlight(Face::Red),
        ChatRun::new("."),
    ]
}

pub struct ChatOutputSpecimen {
    menu: Entity<Menu>,
    highlight: ChatHighlight,
    size: ChatSize,
}

impl Specimen for ChatOutputSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        Self {
            menu: Menu::readout(&["Header", "Time", "Streaming"], &shared, cx)
                .starts_with(&["Header", "Time"], cx),
            highlight: ChatHighlight::Marker,
            size: ChatSize::Compact,
        }
    }
}

impl Render for ChatOutputSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let menu = self.menu.read(cx);
        let om = ChatOutputOm::new()
            .header(menu.on("Header").then(|| "TOTEMUI".into()))
            .time(menu.on("Time").then_some(12.0))
            .streaming(menu.on("Streaming"));
        let output = ChatOutput::new(response())
            .highlight(self.highlight)
            .size(self.size)
            .om(om);
        let choose_highlight = cx.listener(|specimen, highlight: &ChatHighlight, _, cx| {
            specimen.highlight = *highlight;
            cx.notify();
        });
        let choose_size = cx.listener(|specimen, size: &ChatSize, _, cx| {
            specimen.size = *size;
            cx.notify();
        });
        stack()
            .child(choices("Highlight", self.highlight, choose_highlight))
            .child(choices("Size", self.size, choose_size))
            .child(self.menu.clone())
            .child(output)
    }
}
