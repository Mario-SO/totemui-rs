use std::rc::Rc;

use gpui::{
    AnyElement, App, Div, ElementId, Hsla, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, Role, SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div,
    prelude::FluentBuilder, px,
};

use crate::internal::art;
use crate::internal::control::{Control, Ringed, claim_activation};
use crate::internal::frame::{Regions, Shell};
use crate::internal::part::{Part, Supplied};
use crate::internal::pixels::{Glyph, drawing};
use crate::internal::range::expect;
use crate::internal::state::{Handler, key};
use crate::internal::text::Text;
use crate::readouts::{Binding, Label, Time, Treatment, Value};
use crate::signals::Button;
use crate::theme::Theme;
use crate::types::{RangeError, Tone};

/// Whether something plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Playback {
    /// Waiting where it is.
    Paused,
    /// Moving on.
    Playing,
    /// Back at the start.
    Stopped,
}

impl Playback {
    fn name(self) -> &'static str {
        match self {
            Self::Paused => "PAUSED",
            Self::Playing => "PLAYING",
            Self::Stopped => "STOPPED",
        }
    }

    fn tone(self) -> Tone {
        match self {
            Self::Paused => Tone::Pink,
            Self::Playing => Tone::Green,
            Self::Stopped => Tone::Red,
        }
    }
}

/// What a button of a [`Transport`] asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TransportCommand {
    /// Go back.
    Back,
    /// Start playing.
    Play,
    /// Stop where it is.
    Pause,
    /// Stop, and return to the start.
    Stop,
    /// Go forward.
    Forward,
}

/// What a [`Transport`] shows.
#[derive(Clone, Debug, PartialEq)]
pub struct TransportReading {
    /// What it plays.
    pub label: SharedString,
    /// Whether it plays.
    pub playback: Playback,
    /// Where it is, in seconds.
    pub position: f64,
    /// How long the whole is, in seconds.
    pub duration: f64,
    /// How much has played, from 0 to 1.
    pub fraction: f64,
    /// Whether it ignores input.
    pub disabled: bool,
}

/// The optional parts of a [`Transport`]. All are off by default.
#[derive(Default)]
pub struct TransportOm {
    status: Part<TransportReading, Label>,
    clock: Part<TransportReading, (Time, Time)>,
    speed: Supplied<TransportReading, Value>,
    progress: Part<TransportReading, Value>,
    binding: Supplied<TransportReading, Binding>,
}

impl TransportOm {
    /// No parts.
    pub fn new() -> Self {
        Self::default()
    }

    /// Say whether it plays.
    pub fn status(mut self, status: impl Into<Part<TransportReading, Label>>) -> Self {
        self.status = status.into();
        self
    }

    /// Show the position and the duration.
    pub fn clock(mut self, clock: impl Into<Part<TransportReading, (Time, Time)>>) -> Self {
        self.clock = clock.into();
        self
    }

    /// Show how fast it plays. A number gets two decimals, unless it has a format.
    pub fn speed(mut self, speed: impl Into<Supplied<TransportReading, Value>>) -> Self {
        self.speed = speed.into();
        self
    }

    /// Show how much has played, as a bar and in percent.
    pub fn progress(mut self, progress: impl Into<Part<TransportReading, Value>>) -> Self {
        self.progress = progress.into();
        self
    }

    /// Name the key that starts and pauses it.
    pub fn binding(mut self, binding: impl Into<Supplied<TransportReading, Binding>>) -> Self {
        self.binding = binding.into();
        self
    }
}

/// The buttons that play something.
///
/// It only asks. The caller plays, and passes back what happened.
///
/// ```
/// use totemui::{Playback, Transport, TransportOm};
///
/// let transport = Transport::new("song", "Playback", Playback::Paused, 24, 60)
///     .on_command(|command, _, _| println!("{command:?}"))
///     .om(TransportOm::new().status(true).clock(true).progress(true));
/// ```
///
/// # Panics
///
/// If the position or the duration is not finite.
#[derive(IntoElement)]
pub struct Transport {
    id: ElementId,
    label: SharedString,
    playback: Playback,
    position: f64,
    duration: f64,
    on_command: Option<Handler<TransportCommand>>,
    disabled: bool,
    om: TransportOm,
    shell: Shell<TransportReading>,
}

impl Transport {
    /// Buttons for `label`, which is `position` seconds into `duration`.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        playback: Playback,
        position: impl Into<f64>,
        duration: impl Into<f64>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            playback,
            position: position.into(),
            duration: duration.into(),
            on_command: None,
            disabled: false,
            om: TransportOm::new(),
            shell: Shell::default(),
        }
    }

    /// Run this with what a button asks for.
    pub fn on_command(
        mut self,
        on_command: impl Fn(&TransportCommand, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_command = Some(Rc::new(on_command));
        self
    }

    /// Ignore input.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Set the optional parts.
    pub fn om(mut self, om: TransportOm) -> Self {
        self.om = om;
        self
    }
}

fn fraction(position: f64, duration: f64) -> Result<f64, RangeError> {
    if !position.is_finite() || !duration.is_finite() {
        return Err(RangeError::new("Expected a finite position and duration"));
    }
    Ok(if duration > 0.0 {
        (position / duration).clamp(0.0, 1.0)
    } else {
        0.0
    })
}

const BAR: f32 = 98.0;
const SEGMENT: f32 = 8.0;

/// The left edge and the width of every piece of the bar before (`true`) and after `fraction`.
fn segments(fraction: f64) -> Vec<(f32, f32, bool)> {
    let end = (BAR * fraction as f32).round();
    let starts = (0..).map(|count| count as f32 * (SEGMENT + 2.0));
    starts
        .take_while(|left| *left < BAR)
        .flat_map(|left| {
            let right = (left + SEGMENT).min(BAR);
            let middle = end.clamp(left, right);
            [(left, middle - left, true), (middle, right - middle, false)]
        })
        .filter(|(_, width, _)| *width > 0.0)
        .collect()
}

/// A square button that `control` belongs to.
fn face(control: &Control, name: &'static str, face: Div, cx: &App) -> Stateful<Div> {
    let face = face
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(27.0));
    control.attach(face, cx).role(Role::Button).aria_label(name)
}

impl Regions for Transport {
    type Reading = TransportReading;

    fn shell(&mut self) -> &mut Shell<TransportReading> {
        &mut self.shell
    }
}

impl Transport {
    fn toggle(&self, control: &Control, window: &Window, cx: &App) -> Stateful<Div> {
        let theme = Theme::of(cx);
        let running = self.playback == Playback::Playing;
        let pressed = control.pressed();
        let (fill, color): (Option<Hsla>, Hsla) = if pressed {
            (Some(theme.paper), theme.ink)
        } else if control.hovered() {
            (Some(theme.blue), theme.ink)
        } else if running {
            (None, theme.green)
        } else {
            (None, theme.blue)
        };
        let art = if running { &art::PAUSE } else { &art::PLAY };
        let key = div()
            .size(px(21.0))
            .when_some(fill, |key, fill| key.bg(fill))
            .child(
                div()
                    .relative()
                    .when(pressed, |glyph| glyph.top(px(1.0)))
                    .child(Glyph::new(art).color(color)),
            );
        let button = div()
            .child(key)
            .ringed(control.focus_visible(window) && !pressed, theme.blue);
        face(control, if running { "Pause" } else { "Play" }, button, cx)
    }

    fn stop(&self, control: &Control, window: &Window, cx: &App) -> Stateful<Div> {
        let theme = Theme::of(cx);
        let red = theme.red;
        let (pressed, hovered) = (control.pressed(), control.hovered());
        let (edge, fill) = if pressed {
            (theme.paper, Some(theme.paper))
        } else {
            (red, (self.playback == Playback::Stopped).then_some(red))
        };
        let square = drawing(27.0, 27.0, move |pen, _| {
            if pressed {
                pen.move_by(0.0, 1.0);
            }
            if hovered {
                pen.outline(7.0, 7.0, 13.0, 13.0, red);
                pen.outline(8.0, 8.0, 11.0, 11.0, red);
            }
            if let Some(fill) = fill {
                pen.rect(9.0, 9.0, 9.0, 9.0, fill);
            }
            pen.outline(9.0, 9.0, 9.0, 9.0, edge);
        });
        let button = div()
            .child(square)
            .ringed(control.focus_visible(window) && !pressed, red);
        face(control, "Stop", button, cx)
    }
}

impl RenderOnce for Transport {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id.clone();
        let disabled = self.disabled;
        let playback = self.playback;
        let fraction = expect("Transport", fraction(self.position, self.duration));
        let om = std::mem::take(&mut self.om);
        let shell = std::mem::take(&mut self.shell);
        let on_command = self.on_command.take();
        let ask = |command: TransportCommand| {
            let on_command = on_command.clone();
            move |window: &mut Window, cx: &mut App| {
                if let Some(on_command) = &on_command {
                    on_command(&command, window, cx);
                }
            }
        };
        let side = |name: &'static str, sign: &'static str, command| {
            let ask = ask(command);
            Button::new(key(&id, name), sign)
                .aria_label(name)
                .disabled(disabled)
                .on_click(move |_, window, cx| ask(window, cx))
        };
        let live = |button: Stateful<Div>, command| -> AnyElement {
            let ask = ask(command);
            button
                .when(!disabled, |button| {
                    button
                        .on_key_down(claim_activation)
                        .on_click(move |_, window, cx| ask(window, cx))
                })
                .into_any_element()
        };

        let control = Control::new(&key(&id, "toggle"), disabled, window, cx);
        let toggle = live(
            self.toggle(&control, window, cx),
            if playback == Playback::Playing {
                TransportCommand::Pause
            } else {
                TransportCommand::Play
            },
        );
        let control = Control::new(&key(&id, "stop"), disabled, window, cx);
        let stop = live(self.stop(&control, window, cx), TransportCommand::Stop);
        let theme = Theme::of(cx);
        let (red, line, blue) = (theme.red, theme.line, theme.blue);
        let (green, pink) = (theme.green, theme.pink);
        let buttons = div()
            .id(id.clone())
            .role(Role::Group)
            .aria_label(self.label.clone())
            .flex()
            .items_center()
            .gap(px(4.0))
            .child(side("Back", "<", TransportCommand::Back))
            .child(toggle)
            .child(stop)
            .child(side("Forward", ">", TransportCommand::Forward));

        let reading = TransportReading {
            label: self.label,
            playback,
            position: self.position,
            duration: self.duration,
            fraction,
            disabled,
        };
        let row = || div().flex().items_center().gap(px(6.0));
        let lamp = |label: Label| {
            let lamp = match playback {
                Playback::Stopped => div().size(px(7.0)).bg(red).into_any_element(),
                Playback::Playing => Glyph::new(&art::STATUS_PLAYING)
                    .color(green)
                    .into_any_element(),
                Playback::Paused => Glyph::new(&art::STATUS_PAUSED)
                    .color(pink)
                    .into_any_element(),
            };
            row()
                .child(lamp)
                .child(label.tone_or(playback.tone()).inside())
        };
        let word = || Label::new(playback.name());
        let status = om.status.render_with(&reading, word, lamp, window, cx);
        let times = |(position, duration): (Time, Time)| {
            row()
                .child(position)
                .child(Text::new("/").lowered().color(line))
                .child(duration.still())
        };
        let clock = || {
            (
                Time::elapsed(reading.position),
                Time::elapsed(reading.duration),
            )
        };
        let clock = om.clock.render_with(&reading, clock, times, window, cx);
        let rate = |value: Value| {
            value
                .treatment_or(Treatment::Plain)
                .format_or(Rc::new(|rate| format!("{rate:.2}")))
                .prefix_or("RATE")
                .unit_or("X")
        };
        let speed = om.speed.render(&reading, rate, window, cx);
        let bar = |value: Value| {
            let bar = drawing(BAR, 5.0, move |pen, _| {
                for (left, width, played) in segments(fraction) {
                    pen.rect(left, 0.0, width, 5.0, if played { blue } else { line });
                }
            });
            let value = value.treatment_or(Treatment::Plain).unit_or("%");
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(bar)
                .child(value)
        };
        let percent = || Value::new((fraction * 100.0).round());
        let progress = om.progress.render_with(&reading, percent, bar, window, cx);
        let binding = om.binding.render(&reading, |binding| binding, window, cx);

        let core = div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(6.0))
            .children(status)
            .child(buttons)
            .children(clock)
            .children(speed)
            .children(progress)
            .children(binding);
        shell.wrap(&reading, core, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_position_out_of_range_fills_the_bar_or_leaves_it_empty() {
        assert_eq!(fraction(30.0, 60.0), Ok(0.5));
        assert_eq!(fraction(90.0, 60.0), Ok(1.0));
        assert_eq!(fraction(-1.0, 60.0), Ok(0.0));
        assert_eq!(fraction(5.0, 0.0), Ok(0.0));
        assert!(fraction(f64::NAN, 60.0).is_err());
    }

    #[test]
    fn the_bar_changes_color_inside_a_segment() {
        assert_eq!(segments(0.0).len(), 10);
        assert_eq!(segments(1.0)[9], (90.0, 8.0, true));
        let half = segments(0.45);
        assert_eq!(half[4..6], [(40.0, 4.0, true), (44.0, 4.0, false)]);
        assert_eq!(half.len(), 11);
    }
}
