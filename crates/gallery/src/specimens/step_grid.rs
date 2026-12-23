use gpui::{Context, Entity, IntoElement, ParentElement, Render, Window, px};
use totemui::{StepGrid, StepGridOm, StepPattern, StepTrack, Tone};

use super::Specimen;
use crate::chrome::{Menu, StartsWith, specimen, stack};
use crate::shared::Shared;

const BEAT: [&str; 3] = ["1000100010001010", "0000100000001000", "1010101110101011"];

pub struct StepGridSpecimen {
    shared: Entity<Shared>,
    menu: Entity<Menu>,
    pattern: StepPattern,
}

impl Specimen for StepGridSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        let lit = |row: &str| row.chars().map(|step| step == '1').collect();
        Self {
            menu: Menu::signal(&["Labels", "Lamps", "Playhead"], &shared, cx)
                .starts_with(&["Labels", "Lamps"], cx),
            shared,
            pattern: BEAT.map(lit).into(),
        }
    }
}

impl Render for StepGridSpecimen {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let menu = self.menu.read(cx);
        let tracks = [
            StepTrack::new("kick", "KCK").name("KICK").tone(Tone::Red),
            StepTrack::new("snare", "SNR")
                .name("SNARE")
                .tone(Tone::Pink),
            StepTrack::new("hat", "HAT").tone(Tone::Blue),
        ];
        let om = StepGridOm::new()
            .labels(menu.on("Labels"))
            .lamps(menu.on("Lamps"))
            .playhead(menu.on("Playhead"));
        let narrow = window.viewport_size().width < px(480.0);
        let grid = StepGrid::new("pattern", "Pattern", tracks, self.pattern.clone())
            .cell(if narrow { 14.0 } else { 18.0 })
            .step(Some(self.shared.read(cx).playhead as usize % 16))
            .disabled(menu.disabled())
            .on_change(cx.listener(|specimen, pattern: &StepPattern, _, cx| {
                specimen.pattern = pattern.clone();
                cx.notify();
            }))
            .om(om);
        stack().child(self.menu.clone()).child(specimen(grid))
    }
}
