use gpui::{Context, Entity, IntoElement, ParentElement, Render, SharedString, Window};
use totemui::{ColumnAlign, Table, TableColumn, TableOm, TableRow, Tone};

use super::Specimen;
use crate::chrome::{Menu, StartsWith, choices, named, stack};
use crate::shared::{Shared, targets};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Rows {
    Selectable,
    Static,
}

named!(Rows { Selectable, Static });

/// How far each of the targets is above the noise.
const STRENGTHS: [f64; 5] = [68.0, 85.0, 52.0, 49.0, 77.0];

fn columns() -> [TableColumn; 5] {
    [
        TableColumn::new("id", "TRK"),
        TableColumn::new("kind", "KIND"),
        TableColumn::new("x", "X").align(ColumnAlign::End),
        TableColumn::new("y", "Y").align(ColumnAlign::End),
        TableColumn::new("value", "SNR").align(ColumnAlign::End),
    ]
}

fn rows() -> Vec<TableRow> {
    let rows = targets().into_iter().zip(STRENGTHS);
    rows.map(|(target, strength)| {
        let row = TableRow::new(target.id.clone())
            .cell("id", target.id)
            .cell("kind", format!("{:?}", target.kind).to_uppercase())
            .cell("x", target.point.x)
            .cell("y", target.point.y)
            .cell("value", strength);
        if strength < 50.0 {
            row.tone(Tone::Red)
        } else {
            row
        }
    })
    .collect()
}

pub struct TableSpecimen {
    menu: Entity<Menu>,
    rows: Rows,
    track: SharedString,
}

impl Specimen for TableSpecimen {
    fn new(shared: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        Self {
            menu: Menu::readout(&["Header", "Rules"], &shared, cx).starts_with(&["Header"], cx),
            rows: Rows::Selectable,
            track: "02".into(),
        }
    }
}

impl Render for TableSpecimen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let menu = self.menu.read(cx);
        let om = TableOm::new()
            .header(menu.on("Header"))
            .rules(menu.on("Rules"));
        let table = Table::new("table", "Targets", columns(), rows()).om(om);
        let table = match self.rows {
            Rows::Selectable => table.selected(Some(&self.track)).on_change(cx.listener(
                |specimen, track: &SharedString, _, cx| {
                    specimen.track = track.clone();
                    cx.notify();
                },
            )),
            Rows::Static => table,
        };
        let choose = cx.listener(|specimen, rows: &Rows, _, cx| {
            specimen.rows = *rows;
            cx.notify();
        });
        stack()
            .child(choices("Rows", self.rows, choose))
            .child(self.menu.clone())
            .child(table)
    }
}
