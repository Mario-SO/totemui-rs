use std::rc::Rc;

use gpui::{
    AnyElement, App, AppContext, Context, Hsla, InteractiveElement, IntoElement, ParentElement,
    Render, RenderOnce, Rgba, Role, SharedString, StatefulInteractiveElement, Styled, Window, div,
    px,
};

use crate::internal::frame::{Announcement, FONT_SIZE, LINE_HEIGHT, Readout, Regions, Shell};
use crate::internal::number::{self, Format};
use crate::internal::range::{expect, pixels, require};
use crate::internal::text::Text;
use crate::theme::Theme;
use crate::types::Face;

/// One row of a [`Heatmap`].
#[derive(Clone, Debug, PartialEq)]
pub struct HeatmapRow {
    /// What sets it apart. Unique among the rows.
    pub id: SharedString,
    /// Its name.
    pub label: SharedString,
    /// A value for each column. NaN leaves a gap.
    pub values: Vec<f64>,
}

impl HeatmapRow {
    /// A row for `values`.
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        values: impl Into<Vec<f64>>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            values: values.into(),
        }
    }
}

/// What a [`Heatmap`] shows.
#[derive(Clone, Debug, PartialEq)]
pub struct HeatmapReading {
    /// The rows.
    pub rows: Vec<HeatmapRow>,
    /// The names of the columns.
    pub columns: Vec<SharedString>,
    /// The value the shades start from.
    pub min: f64,
    /// The value they lead to.
    pub max: f64,
}

/// The optional parts of a [`Heatmap`]. Its rows and columns have names unless told otherwise.
#[derive(Clone, Copy, Debug)]
pub struct HeatmapOm {
    labels: bool,
    columns: Option<usize>,
    key: bool,
}

impl Default for HeatmapOm {
    fn default() -> Self {
        Self {
            labels: true,
            columns: Some(1),
            key: false,
        }
    }
}

impl HeatmapOm {
    /// The names and nothing else.
    pub fn new() -> Self {
        Self::default()
    }

    /// No parts.
    pub fn none() -> Self {
        Self::new().labels(false).columns(None)
    }

    /// Name each row.
    pub fn labels(mut self, labels: bool) -> Self {
        self.labels = labels;
        self
    }

    /// Name every nth column, or none.
    pub fn columns(mut self, every: impl Into<Option<usize>>) -> Self {
        self.columns = every.into();
        self
    }

    /// Show the shades from low to high.
    pub fn key(mut self, key: bool) -> Self {
        self.key = key;
        self
    }
}

/// A table of values as five shades of one color.
///
/// With an id, every cell says its value to assistive technology, and shows it in a tooltip.
///
/// ```
/// use totemui::{Face, Heatmap, HeatmapOm, HeatmapRow, prelude::*};
///
/// let rows = [
///     HeatmapRow::new("mon", "MON", [0.0, 12.0, 48.0]),
///     HeatmapRow::new("tue", "TUE", [4.0, f64::NAN, 100.0]),
/// ];
/// let traffic = Heatmap::new("Traffic by hour", rows, ["00", "08", "16"])
///     .tone(Face::Green)
///     .om(HeatmapOm::new().key(true))
///     .id("traffic");
/// ```
///
/// # Panics
///
/// If the bounds are not finite with the lower one first, or the cell size is not finite.
#[derive(IntoElement)]
pub struct Heatmap {
    label: SharedString,
    rows: Vec<HeatmapRow>,
    columns: Vec<SharedString>,
    min: f64,
    max: f64,
    tone: Face,
    cell: f32,
    format: Format,
    om: HeatmapOm,
    shell: Shell<HeatmapReading>,
}

impl Heatmap {
    /// A blue heatmap for values from 0 to 100.
    pub fn new<C: Into<SharedString>>(
        label: impl Into<SharedString>,
        rows: impl IntoIterator<Item = HeatmapRow>,
        columns: impl IntoIterator<Item = C>,
    ) -> Self {
        Self {
            label: label.into(),
            rows: rows.into_iter().collect(),
            columns: columns.into_iter().map(Into::into).collect(),
            min: 0.0,
            max: 100.0,
            tone: Face::Blue,
            cell: 12.0,
            format: Rc::new(number::text),
            om: HeatmapOm::new(),
            shell: Shell::default(),
        }
    }

    /// The values the shades start from and lead to.
    pub fn range(mut self, min: impl Into<f64>, max: impl Into<f64>) -> Self {
        (self.min, self.max) = (min.into(), max.into());
        self
    }

    /// The color.
    pub fn tone(mut self, tone: Face) -> Self {
        self.tone = tone;
        self
    }

    /// The side of a cell in pixels, with the gap after it. The default is 12.
    pub fn cell(mut self, cell: f32) -> Self {
        self.cell = cell;
        self
    }

    /// Write values this way.
    pub fn format(mut self, format: impl Fn(f64) -> String + 'static) -> Self {
        self.format = Rc::new(format);
        self
    }

    /// Set the optional parts.
    pub fn om(mut self, om: HeatmapOm) -> Self {
        self.om = om;
        self
    }
}

/// Which of the five shades stands for a value. The lowest means nothing above the minimum, so
/// faint activity is never lost in it.
fn shade(value: f64, min: f64, max: f64) -> usize {
    if value <= min {
        0
    } else {
        (((value - min) / (max - min) * 4.0) as usize + 1).min(4)
    }
}

/// `share` of one color, and the rest of another.
fn mix(color: Hsla, other: Hsla, share: f32) -> Hsla {
    let (color, other) = (Rgba::from(color), Rgba::from(other));
    let mix = |a: f32, b: f32| a * share + b * (1.0 - share);
    Rgba {
        r: mix(color.r, other.r),
        g: mix(color.g, other.g),
        b: mix(color.b, other.b),
        a: mix(color.a, other.a),
    }
    .into()
}

/// The value of a cell, next to the pointer. It is drawn out of reach of the `ThemeScope` around
/// the heatmap, so it brings the theme along.
struct Tip {
    text: SharedString,
    theme: Rc<Theme>,
}

impl Render for Tip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let theme = &self.theme;
        div()
            .px(px(4.0))
            .py(px(2.0))
            .border(px(1.0))
            .border_color(theme.line)
            .bg(theme.ink)
            .font_family(theme.font.clone())
            .text_size(px(FONT_SIZE))
            .line_height(px(LINE_HEIGHT))
            .child(Text::new(self.text.clone()).color(theme.paper))
    }
}

impl Regions for Heatmap {
    type Reading = HeatmapReading;

    fn shell(&mut self) -> &mut Shell<HeatmapReading> {
        &mut self.shell
    }
}

impl Readout for Heatmap {}

impl RenderOnce for Heatmap {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let Self {
            min,
            max,
            format,
            om,
            shell,
            ..
        } = self;
        require(
            "Heatmap",
            min.is_finite() && max.is_finite() && min < max,
            "Expected finite bounds with min < max",
        );
        let side = expect("Heatmap", pixels(self.cell, 4.0));
        let reading = HeatmapReading {
            rows: self.rows,
            columns: self.columns,
            min,
            max,
        };
        let tone = theme.face(self.tone);
        let faint = |share| mix(tone, theme.ink, share);
        let shades = [theme.panel, faint(0.28), faint(0.52), faint(0.76), tone];
        let paper = theme.paper;
        let muted = theme.muted;
        // A name is never cut off, so it can stretch the cells of its row.
        let tall = if om.labels { side.max(FONT_SIZE) } else { side };
        // Center a line of text on something `height` pixels tall.
        let caption = |text: SharedString, height: f32| {
            div().flex_none().h(px(height)).child(
                div()
                    .mt(px(((height - LINE_HEIGHT) / 2.0).floor()))
                    .child(Text::new(text).color(muted)),
            )
        };

        let margin = 8.0;
        let names = if om.labels {
            let widths = reading.rows.iter().map(|row| {
                let text = Text::new(row.label.clone());
                f32::from(text.boxed(0.0, &theme, window))
            });
            widths.fold(0.0, f32::max) + margin
        } else {
            margin
        };
        let every = om.columns.map(|every| every.max(1));
        let heads = reading.columns.iter().enumerate().map(|(index, column)| {
            let named = every.is_some_and(|every| index.is_multiple_of(every));
            // It may be wider than its cell, so it never sets the column's width.
            let name = named.then(|| {
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .child(Text::new(column.clone()).color(muted))
            });
            let head = div().relative().flex_none().w(px(side)).h(px(LINE_HEIGHT));
            shell.piece(
                format!("column {index}"),
                Announcement::new(Role::ColumnHeader, column.clone()),
                head.children(name),
            )
        });
        let heads = div()
            .flex()
            .child(div().flex_none().w(px(names)))
            .children(heads);
        let heads = shell.piece("columns", Announcement::new(Role::Row, "Columns"), heads);

        let cell = |row: &HeatmapRow, index: usize, column: &SharedString| -> AnyElement {
            let value = row.values.get(index).copied().filter(|it| it.is_finite());
            let text = value.map_or_else(|| "No data".into(), |value| format(value));
            let text = SharedString::from(format!("{} {column}: {text}", row.label));
            let cell = div()
                .flex_none()
                .w(px(side - 1.0))
                .h(px(tall - 1.0))
                .mr(px(1.0))
                .mb(px(1.0))
                .hover(move |cell| cell.bg(paper));
            let cell = match value {
                Some(value) => cell.bg(shades[shade(value, min, max)]),
                None => cell,
            };
            // Only an element with an id can have a tooltip.
            let cell = match shell.id() {
                Some(_) => {
                    let (text, theme) = (text.clone(), theme.clone());
                    let tip = div().id("tip").size_full();
                    cell.child(tip.tooltip(move |_, cx| {
                        let (text, theme) = (text.clone(), theme.clone());
                        cx.new(|_| Tip { text, theme }).into()
                    }))
                }
                None => cell,
            };
            shell.piece(
                format!("{} {index}", row.id),
                Announcement::new(Role::Cell, text),
                cell,
            )
        };
        let rows: Vec<AnyElement> = reading
            .rows
            .iter()
            .map(|row| {
                let name = div().flex_none().w(px(names)).h(px(tall));
                let name = if om.labels {
                    name.child(caption(row.label.clone(), tall))
                } else {
                    name
                };
                let head = Announcement::new(Role::RowHeader, row.label.clone());
                let name = shell.piece(format!("{} name", row.id), head, name);
                let cells = reading.columns.iter().enumerate();
                let cells = cells.map(|(index, column)| cell(row, index, column));
                shell.piece(
                    format!("row {}", row.id),
                    Announcement::new(Role::Row, row.label.clone()),
                    div().flex().child(name).children(cells),
                )
            })
            .collect();

        let key = om.key.then(|| {
            let height = side.max(LINE_HEIGHT);
            let swatches = shades.map(|shade| div().size(px(side - 1.0)).mr(px(1.0)).bg(shade));
            div()
                .flex()
                .child(caption(format(min).into(), height))
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .mx(px(6.0))
                        .mt(px(((height - side) / 2.0).floor()))
                        .children(swatches),
                )
                .child(caption(format(max).into(), height))
        });
        let core = div()
            .flex()
            .flex_col()
            .items_end()
            .gap(px(4.0))
            .child(div().flex().flex_col().child(heads).children(rows))
            .children(key);
        let announcement = Announcement::new(Role::Table, self.label);
        shell.announce(&reading, announcement, core, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lowest_shade_means_nothing() {
        let shades = [-5.0, 0.0, 1.0, 49.0, 50.0, 99.0, 100.0, 900.0];
        let shades = shades.map(|value| shade(value, 0.0, 100.0));
        assert_eq!(shades, [0, 0, 1, 2, 3, 4, 4, 4]);
    }

    #[test]
    fn mixes_by_share() {
        let (white, black) = (gpui::white(), gpui::black());
        assert_eq!(Rgba::from(mix(white, black, 0.25)).r, 0.25);
        assert_eq!(mix(white, black, 1.0), white);
    }
}
