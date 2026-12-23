use std::cell::RefCell;
use std::rc::Rc;

use gpui::{SharedString, TestAppContext, div, prelude::*, px};
use totemui::{
    ColumnAlign, Label, Table, TableCell, TableColumn, TableOm, TableRow, Tone, prelude::*,
};

use crate::support::{Hands, Log, mount};

fn tracks() -> Table {
    Table::new(
        "tracks",
        "Tracks",
        [
            TableColumn::new("name", "NAME"),
            TableColumn::new("v", "V").align(ColumnAlign::End),
        ],
        [
            TableRow::new("a").cell("name", "A").cell("v", 0),
            TableRow::new("b")
                .cell("name", "B")
                .cell("v", 1)
                .label("Bass"),
            TableRow::new("c")
                .cell("name", "C")
                .cell("v", 2)
                .tone(Tone::Red),
        ],
    )
}

#[gpui::test]
fn a_row_is_selected_from_any_cell_or_the_keyboard(cx: &mut TestAppContext) {
    let selected: Rc<RefCell<Option<SharedString>>> = Rc::default();
    let log = Log::new();
    let cx = mount(cx, {
        let log = log.clone();
        move |_, _| {
            let (log, change) = (log.clone(), selected.clone());
            tracks()
                .selected(selected.borrow().as_deref())
                .on_change(move |id, window, _| {
                    log.push(id.clone());
                    *change.borrow_mut() = Some(id.clone());
                    window.refresh();
                })
        }
    });
    assert_eq!(cx.aria("Select c")["toggled"], "False");

    // The value of the last row, and then its name, which has the button.
    cx.click(48.0, 58.0);
    assert_eq!(log.take(), ["c"]);
    assert_eq!(cx.aria("Select c")["toggled"], "True");
    cx.click(6.0, 58.0);
    assert_eq!(log.take(), ["c"]);

    cx.update(|window, cx| window.blur(cx));
    cx.keys("tab tab enter");
    assert_eq!(cx.focused().as_deref(), Some("Select Bass"));
    assert_eq!(log.take(), ["b"]);
    assert_eq!(cx.aria("Select c")["toggled"], "False");
    cx.keys("tab space");
    assert_eq!(log.take(), ["c"]);
}

#[gpui::test]
fn a_table_without_a_handler_has_no_buttons(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| tracks().selected(Some("b")));
    assert_eq!(cx.aria("Tracks")["role"], "Table");
    assert_eq!(cx.aria("B")["role"], "Cell");
    assert!(!cx.has("Select Bass"));
    cx.keys("tab");
    assert_eq!(cx.focused(), None);
}

#[gpui::test]
fn the_header_is_announced_even_when_hidden(cx: &mut TestAppContext) {
    let cases = [
        (TableOm::new(), 65.0),
        (TableOm::none(), 48.0),
        (TableOm::none().rules(true), 50.0),
    ];
    for (om, height) in cases {
        let cx = mount(cx, move |_, _| {
            div()
                .debug_selector(|| "table".into())
                .child(tracks().om(om))
        });
        assert_eq!(cx.aria("NAME")["role"], "ColumnHeader");
        let bounds = cx.debug_bounds("table").unwrap();
        assert_eq!(bounds.size.height, px(height), "{om:?}");
    }
}

#[gpui::test]
fn a_cell_can_be_drawn(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| {
        let cell = TableCell::custom(40.0, |_, _| Label::new("LAMP").id("lamp"));
        let columns = [TableColumn::new("a", "A"), TableColumn::new("b", "B")];
        // The second column is empty here.
        Table::new("t", "T", columns, [TableRow::new("1").cell("a", cell)])
    });
    assert!(cx.has("LAMP"));
}
