use std::rc::Rc;

use gpui::{
    AccessibleAction, App, CursorStyle, ElementId, InteractiveElement, IntoElement, KeyDownEvent,
    ParentElement, RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled, Window, div,
    px,
};

use crate::internal::control::{Control, is_plain};
use crate::internal::frame::{Regions, Shell};
use crate::internal::number::{self, Format};
use crate::internal::part::Part;
use crate::internal::pixels::{Cells, drawing};
use crate::internal::pointer::{Drag, Phase, drag_sheet, hover_sheet};
use crate::internal::range::{expect, pixels, require};
use crate::internal::state::Handler;
use crate::internal::trace::{Plot, project, round};
use crate::readouts::{Label, Scale, Treatment, Value};
use crate::theme::Theme;
use crate::types::{Interval, Orientation, Tone};

/// One line of a [`Chart`].
#[derive(Clone, Debug, PartialEq)]
pub struct ChartSeries {
    /// Tells it apart from the others.
    pub id: SharedString,
    /// The name in the legend.
    pub label: SharedString,
    /// Evenly spaced samples. One that is not finite leaves no mark.
    pub samples: Rc<[f64]>,
    /// The color. Left out, each series gets the next of blue, green, pink, red and paper.
    pub tone: Option<Tone>,
}

impl ChartSeries {
    /// A series in the next color.
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        samples: impl Into<Rc<[f64]>>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            samples: samples.into(),
            tone: None,
        }
    }

    /// Choose the color.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }
}

/// What a [`Chart`] shows.
#[derive(Clone, Debug, PartialEq)]
pub struct ChartReading {
    /// The lines, first on top.
    pub series: Rc<[ChartSeries]>,
    /// The value at the floor.
    pub min: f64,
    /// The value at the top.
    pub max: f64,
    /// What the first and last samples stand for.
    pub span: Interval,
    /// The sample under the cursor, or the last one.
    pub index: usize,
}

/// The optional parts of a [`Chart`]. The legend and the grid are on unless told otherwise.
pub struct ChartOm {
    legend: bool,
    scale: Part<ChartReading, Scale>,
    axis: Part<ChartReading, Scale>,
    grid: bool,
    threshold: Option<f64>,
}

impl Default for ChartOm {
    fn default() -> Self {
        Self {
            legend: true,
            scale: Part::default(),
            axis: Part::default(),
            grid: true,
            threshold: None,
        }
    }
}

impl ChartOm {
    /// The legend, the grid and nothing else.
    pub fn new() -> Self {
        Self::default()
    }

    /// No parts.
    pub fn none() -> Self {
        Self::new().legend(false).grid(false)
    }

    /// Write the names and values above the plot, at the cursor if there is one.
    pub fn legend(mut self, legend: bool) -> Self {
        self.legend = legend;
        self
    }

    /// Put a scale of the values beside the plot. Its length always matches.
    pub fn scale(mut self, scale: impl Into<Part<ChartReading, Scale>>) -> Self {
        self.scale = scale.into();
        self
    }

    /// Put a scale of the span below the plot. Its length always matches.
    pub fn axis(mut self, axis: impl Into<Part<ChartReading, Scale>>) -> Self {
        self.axis = axis.into();
        self
    }

    /// Mark every quarter with a dotted line.
    pub fn grid(mut self, grid: bool) -> Self {
        self.grid = grid;
        self
    }

    /// Mark a level to stay under.
    pub fn threshold(mut self, threshold: impl Into<Option<f64>>) -> Self {
        self.threshold = threshold.into();
        self
    }
}

/// Several series of samples that share both axes.
///
/// With [`on_cursor_change`](Self::on_cursor_change) it reads out any sample: point at one, or
/// use the arrow keys, Page Up, Page Down, Home and End. Leaving the plot or pressing Escape goes
/// back to the latest values. Charts that share a cursor are read together.
///
/// ```
/// use totemui::{Chart, ChartOm, ChartSeries, Plot};
///
/// let load = [
///     ChartSeries::new("in", "IN", [40.0, 62.0, 55.0]),
///     ChartSeries::new("out", "OUT", [22.0, 30.0, 43.0]),
/// ];
/// let chart = Chart::new("load", "Load", load)
///     .plot(Plot::Filled)
///     .span((-2.0, 0.0))
///     .cursor(1)
///     .om(ChartOm::new().scale(true).axis(true).threshold(80.0));
/// ```
///
/// # Panics
///
/// If the range or the span does not increase or is not finite, or a size is not finite.
#[derive(IntoElement)]
pub struct Chart {
    id: ElementId,
    label: SharedString,
    series: Rc<[ChartSeries]>,
    plot: Plot,
    min: f64,
    max: f64,
    span: Option<Interval>,
    cursor: Option<usize>,
    on_cursor_change: Option<Handler<Option<usize>>>,
    format: Format,
    width: f32,
    height: f32,
    om: ChartOm,
    shell: Shell<ChartReading>,
}

impl Chart {
    /// A chart of values from 0 to 100, spaced by their index.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        series: impl Into<Rc<[ChartSeries]>>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            series: series.into(),
            plot: Plot::Line,
            min: 0.0,
            max: 100.0,
            span: None,
            cursor: None,
            on_cursor_change: None,
            format: Rc::new(number::text),
            width: 320.0,
            height: 120.0,
            om: ChartOm::new(),
            shell: Shell::default(),
        }
    }

    /// How the samples join up.
    pub fn plot(mut self, plot: Plot) -> Self {
        self.plot = plot;
        self
    }

    /// The values at the floor and at the top.
    pub fn range(mut self, min: impl Into<f64>, max: impl Into<f64>) -> Self {
        (self.min, self.max) = (min.into(), max.into());
        self
    }

    /// What the first and last samples stand for, such as seconds.
    pub fn span(mut self, span: impl Into<Interval>) -> Self {
        self.span = Some(span.into());
        self
    }

    /// The index of the sample to read.
    pub fn cursor(mut self, cursor: impl Into<Option<usize>>) -> Self {
        self.cursor = cursor.into();
        self
    }

    /// Let people read samples by pointer or keyboard: run this with each new cursor, and pass it
    /// back in `cursor`.
    pub fn on_cursor_change(
        mut self,
        on_cursor_change: impl Fn(&Option<usize>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_cursor_change = Some(Rc::new(on_cursor_change));
        self
    }

    /// Turn the values into text.
    pub fn format(mut self, format: impl Fn(f64) -> String + 'static) -> Self {
        self.format = Rc::new(format);
        self
    }

    /// The width of the plot in pixels. The default is 320.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// The height of the plot in pixels. The default is 120.
    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    /// Set the optional parts.
    pub fn om(mut self, om: ChartOm) -> Self {
        self.om = om;
        self
    }
}

const TONES: [Tone; 5] = [Tone::Blue, Tone::Green, Tone::Pink, Tone::Red, Tone::Paper];

/// Where samples land. The trace keeps one pixel clear on the left and two on the right.
#[derive(Clone, Copy)]
struct Plan {
    /// The samples in the longest series, and never less than one.
    count: usize,
    width: f32,
    height: f32,
    min: f64,
    max: f64,
}

impl Plan {
    fn spacing(self) -> f64 {
        f64::from(self.width - 3.0) / (self.count - 1).max(1) as f64
    }

    fn x(self, index: usize) -> f32 {
        1.0 + round(index as f64 * self.spacing()) as f32
    }

    fn y(self, value: f64) -> f32 {
        let level = ((value - self.min) / (self.max - self.min)).clamp(0.0, 1.0);
        round(f64::from(self.height - 4.0) - level * f64::from(self.height - 7.0)) as f32
    }

    /// The sample nearest to a place in the plot, or none outside it.
    fn sample(self, (x, y): (f64, f64)) -> Option<usize> {
        let inside =
            (0.0..f64::from(self.width)).contains(&x) && (0.0..f64::from(self.height)).contains(&y);
        // A negative place saturates at the first sample.
        let nearest = round((x - 1.0) / self.spacing()).max(0) as usize;
        inside.then_some(nearest.min(self.count - 1))
    }

    /// Where a key takes the cursor, if it is one that moves it.
    fn press(self, key: &str, index: usize) -> Option<usize> {
        let next = match key {
            "left" => index.saturating_sub(1),
            "right" => index + 1,
            "pagedown" => index.saturating_sub(10),
            "pageup" => index + 10,
            "home" => 0,
            "end" => self.count - 1,
            _ => return None,
        };
        Some(next.min(self.count - 1))
    }
}

/// The value a series reads: at the cursor, or else the newest that is there, so that a series
/// still filling in shows where it has got to.
fn read(samples: &[f64], cursor: Option<usize>) -> Option<f64> {
    let finite = |value: &f64| value.is_finite();
    match cursor {
        Some(index) => samples.get(index).copied().filter(finite),
        None => samples.iter().copied().rfind(finite),
    }
}

impl Regions for Chart {
    type Reading = ChartReading;

    fn shell(&mut self) -> &mut Shell<ChartReading> {
        &mut self.shell
    }
}

impl RenderOnce for Chart {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let Self {
            id,
            label,
            series,
            plot,
            min,
            max,
            format,
            om,
            ..
        } = self;
        let width = expect("Chart", pixels(self.width, 32.0));
        let height = expect("Chart", pixels(self.height, 24.0));
        let longest = series.iter().map(|series| series.samples.len()).max();
        let count = longest.unwrap_or(0).max(1);
        let last = count - 1;
        let span = self.span.unwrap_or(Interval::new(0.0, last.max(1) as f64));
        let finite = [min, max, span.start, span.end]
            .into_iter()
            .all(f64::is_finite);
        require(
            "Chart",
            finite && min < max && span.start < span.end,
            "Expected finite values with min < max and an increasing span",
        );
        let plan = Plan {
            count,
            width,
            height,
            min,
            max,
        };
        let cursor = self.cursor.map(|cursor| cursor.min(last));
        let index = cursor.unwrap_or(last);
        let reading = ChartReading {
            series: series.clone(),
            min,
            max,
            span,
            index,
        };
        let traces: Vec<_> = series
            .iter()
            .enumerate()
            .map(|(place, series)| {
                let (w, h) = (width as i32, height as i32);
                let trace = expect("Chart", project(&series.samples, plot, min, max, w, h));
                let tone = series.tone.unwrap_or(TONES[place % TONES.len()]);
                let value = read(&series.samples, cursor);
                (trace, theme.tone(tone), value)
            })
            .collect();
        let spoken = series
            .iter()
            .zip(&traces)
            .map(|(series, (.., value))| match value {
                Some(value) => format!("{} {}", series.label, format(*value)),
                None => format!("{} no data", series.label),
            })
            .collect::<Vec<_>>()
            .join(", ");

        let legend = om.legend.then(|| {
            let items = series.iter().zip(&traces);
            div()
                .flex()
                .flex_wrap()
                .gap_x(px(14.0))
                .gap_y(px(2.0))
                .children(items.map(|(series, (_, color, value))| {
                    let text = value.map_or("--".into(), |value| format(value));
                    div()
                        .flex()
                        .items_center()
                        .gap(px(5.0))
                        .child(div().flex_none().w(px(7.0)).h(px(3.0)).bg(*color))
                        .child(Label::new(series.label.clone()).tone(Tone::Muted))
                        .child(Value::new(text).treatment(Treatment::Plain))
                }))
        });
        let scale = om.scale.render_with(
            &reading,
            || Scale::new(min, max).format(move |value| format(value)),
            |scale| {
                scale
                    .orientation(Orientation::Vertical)
                    .length(height - 6.0)
            },
            window,
            cx,
        );
        let axis = om.axis.render_with(
            &reading,
            || Scale::new(span.start, span.end),
            |axis| {
                axis.orientation(Orientation::Horizontal)
                    .length(width - 2.0)
            },
            window,
            cx,
        );

        let (grid, threshold) = (om.grid, om.threshold);
        let control = self
            .on_cursor_change
            .map(|on_change| (Control::new(&id, false, window, cx), on_change));
        let focused = control
            .as_ref()
            .is_some_and(|(control, _)| control.focus_visible(window));
        let face = drawing(width, height, move |pen, _| {
            if grid {
                for quarter in [0.0, 0.25, 0.5, 0.75, 1.0] {
                    let y = plan.y(min + quarter * (max - min));
                    pen.dots(1.0, y, width - 2.0, 4, theme.line);
                }
            }
            for (trace, color, _) in &traces {
                for column in &trace.columns {
                    if let Some(fill) = column.fill {
                        let (x, top) = (column.x as f32, fill as f32);
                        let depth = height - 1.0 - top;
                        pen.dither(x, top, 1.0, depth, 1.0, Cells::Even, color.opacity(0.4));
                    }
                }
            }
            if let Some(threshold) = threshold {
                let end = width - 1.0;
                for dash in (1..end as i32).step_by(6) {
                    let x = dash as f32;
                    pen.rect(x, plan.y(threshold), 4.0_f32.min(end - x), 1.0, theme.red);
                }
            }
            for (trace, color, _) in traces.iter().rev() {
                for column in &trace.columns {
                    let (x, top) = (column.x as f32, column.top as f32);
                    pen.rect(x, top, 1.0, column.bottom as f32 - top, *color);
                }
            }
            if let Some(cursor) = cursor {
                let x = plan.x(cursor);
                pen.rect(x, 0.0, 1.0, height, theme.paper);
                for (_, color, value) in &traces {
                    if let Some(value) = *value {
                        let (left, top) = (x - 2.0, plan.y(value) - 2.0);
                        pen.rect(left, top, 5.0, 5.0, theme.ink);
                        pen.outline(left, top, 5.0, 5.0, *color);
                    }
                }
            }
            if focused {
                pen.outline(-1.0, -1.0, width + 2.0, height + 2.0, theme.blue);
            }
        });

        let sized = div()
            .relative()
            .flex_none()
            .w(px(width))
            .h(px(height))
            .child(face);
        let graph = if let Some((control, on_change)) = control {
            let set = move |next: Option<usize>, window: &mut Window, cx: &mut App| {
                if next != cursor {
                    on_change(&next, window, cx);
                }
            };
            let point = set.clone();
            let drag = drag_sheet(&id, true, window, cx, move |drag: &Drag, window, cx| {
                if matches!(drag.phase, Phase::Start | Phase::Move) {
                    point(plan.sample((drag.x, drag.y)), window, cx);
                }
            });
            let point = set.clone();
            let hover = hover_sheet(&id, CursorStyle::Crosshair, window, cx, {
                move |place, window, cx| {
                    point(place.and_then(|place| plan.sample(place)), window, cx);
                }
            });
            let step = |key: &'static str| {
                let set = set.clone();
                move |window: &mut Window, cx: &mut App| set(plan.press(key, index), window, cx)
            };
            let (more, less) = (step("right"), step("left"));
            control
                .attach(sized, cx)
                .role(Role::Slider)
                .aria_label(label)
                .aria_value(spoken)
                .aria_numeric_value(index as f64)
                .aria_min_numeric_value(0.0)
                .aria_max_numeric_value(last as f64)
                .aria_numeric_value_step(1.0)
                .on_key_down(move |event: &KeyDownEvent, window, cx| {
                    let key = event.keystroke.key.as_str();
                    if key == "escape" && cursor.is_some() {
                        set(None, window, cx);
                    } else if let Some(next) = plan.press(key, index)
                        && is_plain(event)
                    {
                        set(Some(next), window, cx);
                    } else {
                        return;
                    }
                    cx.stop_propagation();
                })
                .on_a11y_action(AccessibleAction::Increment, move |_, window, cx| {
                    more(window, cx);
                })
                .on_a11y_action(AccessibleAction::Decrement, move |_, window, cx| {
                    less(window, cx);
                })
                .child(drag)
                .child(hover)
        } else {
            sized
                .id(id)
                .role(Role::Image)
                .aria_label(format!("{label}: {spoken}"))
        };

        let core = div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(4.0))
            .children(legend)
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(6.0))
                    // The plot keeps its place when there is no scale.
                    .child(div().flex_none().py(px(3.0)).children(scale))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_start()
                            .gap(px(4.0))
                            .child(graph)
                            .children(axis.map(|axis| div().pl(px(1.0)).child(axis))),
                    ),
            );
        self.shell.wrap(&reading, core, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAN: Plan = Plan {
        count: 3,
        width: 103.0,
        height: 67.0,
        min: 0.0,
        max: 100.0,
    };

    #[test]
    fn samples_land_where_their_traces_do() {
        assert_eq!([0, 1, 2].map(|index| PLAN.x(index)), [1.0, 51.0, 101.0]);
        assert_eq!(
            [0.0, 50.0, 100.0, 900.0].map(|value| PLAN.y(value)),
            [63.0, 33.0, 3.0, 3.0]
        );
        let samples = [0.0, 50.0, 100.0];
        let trace = project(&samples, Plot::Line, 0.0, 100.0, 103, 67).unwrap();
        let latest = trace.latest.unwrap();
        assert_eq!(
            (latest.x as f32, latest.y as f32),
            (PLAN.x(2), PLAN.y(100.0))
        );
    }

    #[test]
    fn a_place_reads_the_nearest_sample() {
        assert_eq!(PLAN.sample((0.0, 0.0)), Some(0));
        assert_eq!(PLAN.sample((25.0, 9.0)), Some(0));
        assert_eq!(PLAN.sample((26.0, 9.0)), Some(1));
        assert_eq!(PLAN.sample((102.5, 66.0)), Some(2));
        assert_eq!(PLAN.sample((103.0, 9.0)), None);
        assert_eq!(PLAN.sample((9.0, -1.0)), None);
    }

    #[test]
    fn keys_stay_within_the_samples() {
        assert_eq!(PLAN.press("pageup", 0), Some(2));
        assert_eq!(PLAN.press("pagedown", 2), Some(0));
        assert_eq!(PLAN.press("right", 2), Some(2));
        assert_eq!(PLAN.press("up", 1), None);
    }

    #[test]
    fn without_a_cursor_the_newest_value_reads() {
        let samples = [1.0, 2.0, f64::NAN];
        assert_eq!(read(&samples, None), Some(2.0));
        assert_eq!(read(&samples, Some(2)), None);
        assert_eq!(read(&samples, Some(7)), None);
    }
}
