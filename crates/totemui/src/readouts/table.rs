use std::fmt;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Div, ElementId, InteractiveElement, IntoElement, ParentElement, Pixels,
    RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled, Toggled, Window, div,
    prelude::FluentBuilder, px,
};

use crate::internal::control::{Control, Ringed, claim_activation, click_source};
use crate::internal::frame::{Regions, Shell};
use crate::internal::pixels::drawing;
use crate::internal::state::{Handler, key};
use crate::internal::text::Text;
use crate::readouts::Quantity;
use crate::theme::Theme;
use crate::types::{EditSource, Tone};

/// The side of a column its contents are on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ColumnAlign {
    /// The left, for text.
    #[default]
    Start,
    /// The right, for numbers.
    End,
}

/// A column of a [`Table`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableColumn {
    /// What the cells of the column are filed under.
    pub id: SharedString,
    /// What the header says.
    pub label: SharedString,
    /// Which side its contents are on.
    pub align: ColumnAlign,
}

impl TableColumn {
    /// A column of text called `label`.
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            align: ColumnAlign::Start,
        }
    }

    /// Which side its contents are on.
    pub fn align(mut self, align: ColumnAlign) -> Self {
        self.align = align;
        self
    }
}

type DrawCell = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

/// What is in a cell of a [`Table`]: text, a number, or a drawing.
#[derive(Clone)]
pub struct TableCell(CellKind);

#[derive(Clone)]
enum CellKind {
    Text(SharedString),
    Drawing(f32, DrawCell),
}

impl TableCell {
    /// Draw something `width` pixels wide. Rows grow to fit it.
    pub fn custom<E: IntoElement>(
        width: f32,
        draw: impl Fn(&mut Window, &mut App) -> E + 'static,
    ) -> Self {
        let draw = move |window: &mut Window, cx: &mut App| draw(window, cx).into_any_element();
        Self(CellKind::Drawing(width, Rc::new(draw)))
    }

    /// The text, unless it is a drawing.
    pub fn text(&self) -> Option<&SharedString> {
        match &self.0 {
            CellKind::Text(text) => Some(text),
            CellKind::Drawing(..) => None,
        }
    }

    fn width(&self, theme: &Theme, window: &Window) -> Pixels {
        match &self.0 {
            CellKind::Text(text) => Text::new(text.clone()).boxed(0.0, theme, window),
            CellKind::Drawing(width, _) => px(*width),
        }
    }

    fn render(&self, window: &mut Window, cx: &mut App) -> AnyElement {
        match &self.0 {
            CellKind::Text(text) => Text::new(text.clone()).into_any_element(),
            CellKind::Drawing(width, draw) => {
                let drawing = draw(window, cx);
                div().w(px(*width)).child(drawing).into_any_element()
            }
        }
    }
}

impl fmt::Debug for TableCell {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            CellKind::Text(text) => f.debug_tuple("Text").field(text).finish(),
            CellKind::Drawing(width, _) => f.debug_tuple("Custom").field(width).finish(),
        }
    }
}

impl<T: Into<Quantity>> From<T> for TableCell {
    fn from(value: T) -> Self {
        Self(CellKind::Text(value.into().text()))
    }
}

/// A row of a [`Table`].
#[derive(Clone, Debug)]
pub struct TableRow {
    /// Tells the row from the others.
    pub id: SharedString,
    /// What is in it, each with the id of its column. A column may be missing.
    pub cells: Vec<(SharedString, TableCell)>,
    /// Its color.
    pub tone: Option<Tone>,
    /// What assistive technology calls it. Otherwise that is the id.
    pub label: Option<SharedString>,
}

impl TableRow {
    /// An empty row. No other row may have the same `id`.
    pub fn new(id: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            cells: Vec::new(),
            tone: None,
            label: None,
        }
    }

    /// Put `cell` in the column called `column`.
    pub fn cell(mut self, column: impl Into<SharedString>, cell: impl Into<TableCell>) -> Self {
        self.cells.push((column.into(), cell.into()));
        self
    }

    /// Its color.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// Tell assistive technology what selecting the row selects.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    fn at(&self, column: &TableColumn) -> Option<&TableCell> {
        let mut cells = self.cells.iter();
        cells.find_map(|(id, cell)| (*id == column.id).then_some(cell))
    }
}

/// What a [`Table`] shows.
#[derive(Clone, Debug)]
pub struct TableReading {
    /// The columns, from left to right.
    pub columns: Rc<[TableColumn]>,
    /// The rows, from top to bottom.
    pub rows: Rc<[TableRow]>,
    /// The id of the selected row.
    pub selected: Option<SharedString>,
}

/// The optional parts of a [`Table`]. It has a header unless told otherwise.
#[derive(Clone, Copy, Debug)]
pub struct TableOm {
    header: bool,
    rules: bool,
}

impl Default for TableOm {
    fn default() -> Self {
        Self {
            header: true,
            rules: false,
        }
    }
}

impl TableOm {
    /// The header.
    pub fn new() -> Self {
        Self::default()
    }

    /// No parts.
    pub fn none() -> Self {
        Self::new().header(false)
    }

    /// Name the columns. Assistive technology hears their names either way.
    pub fn header(mut self, header: bool) -> Self {
        self.header = header;
        self
    }

    /// Draw a dotted line between rows.
    pub fn rules(mut self, rules: bool) -> Self {
        self.rules = rules;
        self
    }
}

/// Rows of values under named columns.
///
/// With [`on_change`](Table::on_change) a click selects a row. So do Enter and Space, on the
/// first cell of the row.
///
/// ```
/// use totemui::{ColumnAlign, Table, TableColumn, TableRow, Tone};
///
/// let targets = Table::new(
///     "targets",
///     "Targets",
///     [
///         TableColumn::new("id", "TRK"),
///         TableColumn::new("snr", "SNR").align(ColumnAlign::End),
///     ],
///     [
///         TableRow::new("01").cell("id", "01").cell("snr", 68),
///         TableRow::new("04").cell("id", "04").cell("snr", 49).tone(Tone::Red),
///     ],
/// )
/// .selected(Some("01"))
/// .on_change(|id, _, _| println!("{id}"));
/// ```
#[derive(IntoElement)]
pub struct Table {
    id: ElementId,
    label: SharedString,
    reading: TableReading,
    on_change: Option<Handler<SharedString>>,
    om: TableOm,
    shell: Shell<TableReading>,
}

impl Table {
    /// A table called `label`. Every row is laid out in every frame, so keep to a few hundred.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        columns: impl Into<Rc<[TableColumn]>>,
        rows: impl Into<Rc<[TableRow]>>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            reading: TableReading {
                columns: columns.into(),
                rows: rows.into(),
                selected: None,
            },
            on_change: None,
            om: TableOm::new(),
            shell: Shell::default(),
        }
    }

    /// The id of the selected row, if there is one.
    pub fn selected(mut self, id: Option<&str>) -> Self {
        self.reading.selected = id.map(|id| SharedString::from(id.to_string()));
        self
    }

    /// Let people select a row. This runs with its id, which the caller passes back in
    /// [`selected`](Table::selected).
    pub fn on_change(
        mut self,
        on_change: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(on_change));
        self
    }

    /// Set the optional parts.
    pub fn om(mut self, om: TableOm) -> Self {
        self.om = om;
        self
    }
}

impl Regions for Table {
    type Reading = TableReading;

    fn shell(&mut self) -> &mut Shell<TableReading> {
        &mut self.shell
    }
}

/// The boxes of a row's cells. They line up because every row has the same ones.
struct Columns {
    widths: Vec<Pixels>,
}

impl Columns {
    fn new(reading: &TableReading, header: bool, theme: &Theme, window: &Window) -> Self {
        let width = |column: &TableColumn| {
            let title = header.then(|| TableCell::from(column.label.clone()));
            let cells = reading.rows.iter().filter_map(|row| row.at(column));
            title
                .iter()
                .chain(cells)
                .map(|cell| cell.width(theme, window))
                .fold(px(0.0), Pixels::max)
        };
        Self {
            widths: reading.columns.iter().map(width).collect(),
        }
    }

    /// The width of a row: its contents, and the padding around them.
    fn width(&self) -> f32 {
        let contents: f32 = self.widths.iter().map(|width| f32::from(*width)).sum();
        contents + self.widths.len() as f32 * 14.0 - 6.0
    }

    fn cell(&self, index: usize, column: &TableColumn) -> Div {
        let last = index + 1 == self.widths.len();
        let right = px(if last { 4.0 } else { 10.0 });
        div()
            .flex()
            .flex_none()
            .items_center()
            .when(column.align == ColumnAlign::End, |cell| cell.justify_end())
            .w(self.widths[index] + px(4.0) + right)
            .min_h(px(16.0))
            .pt(px(1.0))
            .pl(px(4.0))
            .pr(right)
    }
}

impl RenderOnce for Table {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let (reading, om) = (self.reading, self.om);
        let layout = Columns::new(&reading, om.header, &theme, window);
        let columns = || reading.columns.iter().enumerate();
        let part = |name: &'static str, index: usize| -> ElementId {
            (key(&self.id, name), index.to_string()).into()
        };

        let titles = columns().map(|(index, column)| {
            let title = if om.header {
                layout
                    .cell(index, column)
                    .child(Text::new(column.label.clone()))
            } else {
                div()
            };
            title
                .id(part("column", index))
                .role(Role::ColumnHeader)
                .aria_label(column.label.clone())
        });
        let header = div()
            .id(key(&self.id, "header"))
            .role(Role::Row)
            .flex()
            .when(om.header, |header| {
                header
                    .border_b(px(1.0))
                    .border_color(theme.line)
                    .text_color(theme.muted)
            })
            .when(!om.header, |header| header.absolute())
            .children(titles);

        let mut rows = Vec::with_capacity(reading.rows.len());
        for (index, row) in reading.rows.iter().enumerate() {
            let on = reading.selected.as_ref() == Some(&row.id);
            let row_id: ElementId = (key(&self.id, "row"), row.id.clone()).into();
            let mut button = self.on_change.clone().map(|on_change| {
                let control = Control::new(&key(&row_id, "select"), false, window, cx);
                (control, on_change)
            });
            let focused = button
                .as_ref()
                .is_some_and(|(control, _)| control.focus_visible(window));
            let on_click = button.as_ref().map(|(_, on_change)| {
                let (id, on_change) = (row.id.clone(), on_change.clone());
                move |window: &mut Window, cx: &mut App| on_change(&id, window, cx)
            });

            let mut cells = Vec::with_capacity(layout.widths.len());
            for (at, column) in columns() {
                let cell = row.at(column);
                let content = cell.map(|cell| cell.render(window, cx));
                let content = match button.take() {
                    // The row takes the clicks of the pointer, and this button those of the keyboard.
                    Some((control, on_change)) => {
                        let id = row.id.clone();
                        let name = row.label.as_ref().unwrap_or(&row.id);
                        let button = control
                            .attach(div().children(content), cx)
                            .role(Role::Button)
                            .aria_label(format!("Select {name}"))
                            .aria_toggled(if on { Toggled::True } else { Toggled::False })
                            .on_key_down(claim_activation)
                            .on_click(move |event, window, cx| {
                                if click_source(event) == EditSource::Keyboard {
                                    on_change(&id, window, cx);
                                }
                            });
                        Some(button.into_any_element())
                    }
                    None => content,
                };
                let cell_id = (key(&row_id, "cell"), column.id.clone());
                let cell = layout
                    .cell(at, column)
                    .id(cell_id)
                    .role(Role::Cell)
                    .when_some(cell.and_then(TableCell::text), |node, text| {
                        node.aria_label(text.clone())
                    })
                    .children(content);
                cells.push(cell);
            }

            let ruled = om.rules && index + 1 < reading.rows.len();
            let width = layout.width();
            let line = theme.line;
            let rule = ruled.then(|| {
                drawing(width, 1.0, move |pen, _| {
                    pen.dots(0.0, 0.0, width, 2, line);
                })
            });
            let color = if on {
                Some(theme.ink)
            } else {
                row.tone.map(|tone| theme.tone(tone))
            };
            let row = div()
                .id(row_id)
                .role(Role::Row)
                .relative()
                .when_some(color, |row, color| row.text_color(color))
                .when(on, |row| row.bg(theme.paper))
                .when_some(on_click, |row, on_click| {
                    row.cursor_pointer()
                        .when(!on, |row| row.hover(|row| row.bg(theme.panel)))
                        .on_click(move |_, window, cx| on_click(window, cx))
                })
                .child(div().flex().children(cells))
                .children(rule)
                .ringed(focused, theme.blue);
            rows.push(row);
        }

        let core = div()
            .id(self.id.clone())
            .role(Role::Table)
            .aria_label(self.label)
            .aria_column_count(reading.columns.len())
            .aria_row_count(reading.rows.len() + 1)
            .relative()
            .flex_none()
            .child(header)
            .children(rows);
        self.shell.wrap(&reading, core, window, cx)
    }
}
