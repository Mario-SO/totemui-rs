use gpui::{Context, Entity, IntoElement, ParentElement, Render, SharedString, Window};
use totemui::{Tone, Tree, TreeNode, TreeOm};

use super::Specimen;
use crate::chrome::{Menu, StartsWith, specimen, stack};
use crate::shared::Shared;

pub struct TreeSpecimen {
    menu: Entity<Menu>,
    file: SharedString,
}

impl Specimen for TreeSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        let parts = ["Guides", "Notes"];
        Self {
            menu: Menu::signal(&parts, &shared, cx).starts_with(&parts, cx),
            file: "kick".into(),
        }
    }
}

fn files() -> [TreeNode; 3] {
    [
        TreeNode::new("drums", "DRUMS").note(3).children([
            TreeNode::new("kick", "KICK"),
            TreeNode::new("snare", "SNARE"),
            TreeNode::new("hat", "HAT").tone(Tone::Pink).note("NEW"),
        ]),
        TreeNode::new("synths", "SYNTHS")
            .note(1)
            .children([TreeNode::new("lead", "LEAD")]),
        TreeNode::new("master", "MASTER"),
    ]
}

impl Render for TreeSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let menu = self.menu.read(cx);
        let om = TreeOm::new()
            .guides(menu.on("Guides"))
            .notes(menu.on("Notes"));
        let tree = Tree::new("files", "Tracks", files())
            .selected(self.file.clone())
            .expanded(["drums"])
            .disabled(menu.disabled())
            .on_selected_change(cx.listener(|specimen, file: &SharedString, _, cx| {
                specimen.file = file.clone();
                cx.notify();
            }))
            .om(om);
        stack().child(self.menu.clone()).child(specimen(tree))
    }
}
