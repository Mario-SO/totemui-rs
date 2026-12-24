use std::rc::Rc;

use gpui::{
    App, ElementId, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Pixels,
    RenderOnce, Role, ScrollHandle, SharedString, StatefulInteractiveElement, Styled, Window, div,
    point, prelude::FluentBuilder, px,
};

use crate::internal::control::{Control, is_plain};
use crate::internal::frame::{Regions, Shell};
use crate::internal::levels::LogLevel;
use crate::internal::paragraph::Paragraph;
use crate::internal::range::expect;
use crate::internal::state::key;
use crate::internal::text::Text;
use crate::internal::timeline::duration_text;
use crate::readouts::Quantity;
use crate::theme::Theme;

/// The height of a line.
const LINE: f32 = 15.0;

/// A line in a [`Log`].
#[derive(Clone, Debug, PartialEq)]
pub struct LogEntry {
    /// Tells the line from the others.
    pub id: ElementId,
    /// What happened.
    pub text: SharedString,
    /// When, in seconds, or in words of your own.
    pub time: Option<Quantity>,
    /// Where it comes from.
    pub source: Option<SharedString>,
    /// How serious it is.
    pub level: LogLevel,
}

impl LogEntry {
    /// A line that says `text`. No other line may have the same `id`.
    pub fn new(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            time: None,
            source: None,
            level: LogLevel::Info,
        }
    }

    /// When it happened: a number of seconds, or text, shown as it is.
    pub fn time(mut self, time: impl Into<Quantity>) -> Self {
        self.time = Some(time.into());
        self
    }

    /// Where it comes from.
    pub fn source(mut self, source: impl Into<SharedString>) -> Self {
        self.source = Some(source.into());
        self
    }

    /// How serious it is.
    pub fn level(mut self, level: LogLevel) -> Self {
        self.level = level;
        self
    }
}

/// What a [`Log`] shows.
#[derive(Clone, Debug, PartialEq)]
pub struct LogReading {
    /// The lines, oldest first.
    pub entries: Rc<[LogEntry]>,
    /// The newest line.
    pub latest: Option<LogEntry>,
}

/// The optional parts of a [`Log`]. All are on by default.
#[derive(Clone, Copy, Debug)]
pub struct LogOm {
    time: bool,
    level: bool,
    source: bool,
}

impl Default for LogOm {
    fn default() -> Self {
        Self {
            time: true,
            level: true,
            source: true,
        }
    }
}

impl LogOm {
    /// The time, the level and the source.
    pub fn new() -> Self {
        Self::default()
    }

    /// No parts.
    pub fn none() -> Self {
        Self::new().time(false).level(false).source(false)
    }

    /// Show when each line was written.
    pub fn time(mut self, time: bool) -> Self {
        self.time = time;
        self
    }

    /// Show how serious each line is.
    pub fn level(mut self, level: bool) -> Self {
        self.level = level;
        self
    }

    /// Show where each line comes from.
    pub fn source(mut self, source: bool) -> Self {
        self.source = source;
        self
    }
}

/// Lines that arrive over time.
///
/// It follows the newest line until the reader scrolls up, and again once they are back at the
/// end. The arrow keys, Page Up, Page Down, Space, Home and End scroll it.
///
/// ```
/// use totemui::{Log, LogEntry, LogLevel};
///
/// let log = Log::new(
///     "decoder",
///     "Decoder log",
///     [
///         LogEntry::new(1, "LINK UP").time(0).source("RX").level(LogLevel::Good),
///         LogEntry::new(2, "BURST 433.920").time(4).source("RX"),
///     ],
/// );
/// ```
///
/// # Panics
///
/// While rendering, if a time is not finite.
#[derive(IntoElement)]
pub struct Log {
    id: ElementId,
    label: SharedString,
    entries: Rc<[LogEntry]>,
    lines: usize,
    width: f32,
    om: LogOm,
    shell: Shell<LogReading>,
}

impl Log {
    /// Show `entries`, oldest first. Every one is laid out in every frame, so keep the last few
    /// hundred.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        entries: impl Into<Rc<[LogEntry]>>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            entries: entries.into(),
            lines: 6,
            width: 280.0,
            om: LogOm::new(),
            shell: Shell::default(),
        }
    }

    /// How many lines are visible, at least one. Older ones scroll. The default is 6.
    pub fn lines(mut self, lines: usize) -> Self {
        self.lines = lines.max(1);
        self
    }

    /// The width in pixels. The default is 280. It shrinks to fit its container.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Set the optional parts.
    pub fn om(mut self, om: LogOm) -> Self {
        self.om = om;
        self
    }
}

impl Regions for Log {
    type Reading = LogReading;

    fn shell(&mut self) -> &mut Shell<LogReading> {
        &mut self.shell
    }
}

/// How far a key scrolls through `page` pixels of a log. Down is positive.
fn step(event: &KeyDownEvent, page: Pixels) -> Option<Pixels> {
    // What browsers do: a little of the last page stays in sight.
    let page = (page * 0.875).round();
    if !is_plain(event) {
        return None;
    }
    Some(match event.keystroke.key.as_str() {
        "up" => px(-40.0),
        "down" => px(40.0),
        "pageup" => -page,
        "pagedown" => page,
        "space" if event.keystroke.modifiers.shift => -page,
        "space" => page,
        "home" => -Pixels::MAX,
        "end" => Pixels::MAX,
        _ => return None,
    })
}

impl RenderOnce for Log {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let control = Control::new(&self.id, false, window, cx);
        let om = self.om;

        let mut is_new = false;
        let state = window.use_keyed_state(key(&self.id, "scroll"), cx, |_, _| {
            is_new = true;
            ScrollHandle::new()
        });
        let scroll = state.read(cx).clone();
        // The handle still knows where the last frame ended. Lines that arrive with this one only
        // push the end away if nothing follows them.
        if is_new || scroll.offset().y - px(1.0) <= -scroll.max_offset().y {
            scroll.scroll_to_bottom();
        }

        let rows = self.entries.iter().map(|entry| {
            let time = entry.time.as_ref().filter(|_| om.time).map(|time| {
                SharedString::from(match time {
                    Quantity::Number(seconds) => expect("Log", duration_text(*seconds)),
                    Quantity::Text(text) => text.to_string(),
                })
            });
            let source = entry.source.clone().filter(|_| om.source);
            let level = om.level.then(|| entry.level.word());
            let words: Vec<SharedString> = [time.clone(), level.map(Into::into), source.clone()]
                .into_iter()
                .flatten()
                .chain([entry.text.clone()])
                .collect();
            let id = entry.id.clone();
            div()
                // Where a line ends up depends on scrolling, which tests have to see.
                .debug_selector({
                    let id = id.clone();
                    move || format!("log line {id}")
                })
                .id(id)
                .role(Role::Label)
                .aria_label(words.join(" "))
                .flex()
                .gap(px(8.0))
                .min_h(px(LINE))
                .children(time.map(|time| Text::new(time).color(theme.muted)))
                .children(level.map(|word| {
                    let color = theme.tone(entry.level.tone());
                    let word = Text::new(word).color(color);
                    div().flex_none().w(px(21.0)).child(word)
                }))
                .children(source.map(|source| Text::new(source).color(theme.muted)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .when(entry.level == LogLevel::Error, |text| {
                            text.text_color(theme.red)
                        })
                        .child(Paragraph::new(entry.text.clone())),
                )
        });
        let height = px(self.lines as f32 * LINE);
        let list = div()
            .w_full()
            .h_full()
            .flex()
            .flex_col()
            .line_height(px(LINE))
            .children(rows.map(Styled::flex_none));
        let on_key = {
            let scroll = scroll.clone();
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                let Some(step) = step(event, height) else {
                    return;
                };
                cx.stop_propagation();
                let end = -scroll.max_offset().y;
                let y = (scroll.offset().y - step).clamp(end, px(0.0));
                scroll.set_offset(point(px(0.0), y));
                window.refresh();
            }
        };
        let list = control
            .attach(list, cx)
            .cursor_default()
            .role(Role::Log)
            .aria_label(self.label)
            .overflow_y_scroll()
            .track_scroll(&scroll)
            .on_key_down(on_key);

        let core = div()
            .relative()
            .w(px(self.width))
            .max_w_full()
            .h(height)
            // What is left of a scroll at either end stays here.
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .child(list)
            .when(control.focus_visible(window), |core| {
                let ring = div().absolute().inset(px(-3.0));
                core.child(ring.border(px(1.0)).border_color(theme.blue))
            });
        let latest = self.entries.last().cloned();
        let reading = LogReading {
            entries: self.entries,
            latest,
        };
        self.shell.wrap(&reading, core, window, cx)
    }
}
