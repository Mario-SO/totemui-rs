//! The landing page: an instrument with most of the library on it, and the consoles below.

use gpui::{
    AnyElement, App, AppContext, ClickEvent, Context, Div, Entity, FocusHandle, InteractiveElement,
    IntoElement, ParentElement, Render, Role, SharedString, StatefulInteractiveElement, Styled,
    Subscription, Window, div, px,
};
use totemui::{
    Binding, Bindings, Button, Callout, CalloutAccent, Channel, ChatHighlight, ChatOutput, ChatRun,
    ChatSize, Clock, Counter, DataTag, DataTagState, Delta, Encoder, EncoderOm, EventLanes,
    EventLanesOm, Face, FaceKey, FaceKeys, Fader, FaderOm, FrequencyTag, FrequencyTagState, Grid,
    GridOm, Header, HeaderOm, HeaderReadouts, Interval, Label, LabelOm, LampState, LaneEvent,
    LaneTrack, Live, Marker, MarkerShape, Meter, MeterFill, MeterOm, MovementTrail, OptionRow,
    Orientation, Panel, Part, Plot, Point, RangeSelector, RangeSelectorOm, Scope, ScopeBlip,
    ScopeSweep, Scrubber, ScrubberMarker, ScrubberOm, Selector, SelectorOption, Sparkline,
    SparklineOm, Spectrum, SpectrumOm, StateLamp, Status, StatusItem, Stepper, Switch, SwitchOm,
    TextInput, Theme, ThemeScope, Time, TimeAxis, TimeAxisTicks, Tone, Transport, TransportCommand,
    Treatment, TriggerPad, Value, ValueOm, WheelItem, WheelSelector, XYPad, XYPadOm, prelude::*,
};

use crate::app::{Route, SITES};
use crate::chrome::motion_picker;
use crate::shared::{Shared, directions, targets};
use crate::views::View;
use crate::views::consoles::motion::{Motion, round};
use crate::views::consoles::{Consoles, edit, letters};

mod machine;
mod spiral;
#[cfg(test)]
mod tests;

use machine::{ACTIONS, BANKS, Machine, STEPS, VOICES};
use spiral::Spiral;

/// The size of the panel. Every part of it has its own place.
const FIELD: (f32, f32) = (716.0, 520.0);

const TONES: [Tone; VOICES] = [Tone::Blue, Tone::Green, Tone::Red, Tone::Pink];
const LANES: [&str; VOICES] = ["KCK", "SNR", "HAT", "CUE"];
const KNOBS: [&str; 3] = ["MIX", "PAN", "RATE"];
const SHAPES: [MarkerShape; VOICES] = [
    MarkerShape::Square,
    MarkerShape::Diamond,
    MarkerShape::Tick,
    MarkerShape::Cross,
];

fn keys() -> [FaceKey; VOICES] {
    let faces = [
        ("J", Face::Blue),
        ("I", Face::Green),
        ("L", Face::Red),
        ("K", Face::Pink),
    ];
    std::array::from_fn(|index| {
        let (key, face) = faces[index];
        FaceKey::new(key, ACTIONS[index], face)
    })
}

pub struct Home {
    /// What the gallery shares, and where a page to open is asked for.
    gallery: Entity<Shared>,
    /// The values of this panel.
    shared: Entity<Shared>,
    clock: Clock,
    machine: Machine,
    /// The slot of the wheel, from 1.
    slot: usize,
    pins: [bool; 8],
    message: SharedString,
    angle: f64,
    spiral: Spiral,
    /// Whatever is inside the position pad.
    pad: FocusHandle,
    playing: Motion,
    pulsing: Motion,
    sweeping: Motion,
    tracing: Motion,
    consoles: Entity<Consoles>,
    _observers: Vec<Subscription>,
}

impl Home {
    pub fn new(gallery: Entity<Shared>, cx: &mut Context<Self>) -> Self {
        let clock = gallery.read(cx).clock.clone();
        let shared = cx.new(|cx| Shared {
            clock: clock.clone(),
            output: 92.0,
            ..Shared::new(cx)
        });
        let mut machine = Machine::default();
        if cx.reduce_motion() {
            machine.command(TransportCommand::Pause);
        }
        let motion = |channel| Motion::new(channel, &clock);
        Self {
            _observers: vec![
                cx.observe(&shared, |_, _, cx| cx.notify()),
                cx.observe(clock.entity(), |_, _, cx| cx.notify()),
            ],
            spiral: Spiral::new(&shared.read(cx).points),
            machine,
            slot: 3,
            pins: std::array::from_fn(|index| index == 2 || index == 7),
            message: SharedString::default(),
            angle: 0.0,
            pad: cx.focus_handle(),
            // It starts paused where motion is reduced. Whoever starts it wants it to move.
            playing: motion(Channel::Motion).despite_reduced_motion(),
            pulsing: motion(Channel::Readout),
            sweeping: motion(Channel::Motion),
            tracing: motion(Channel::Motion),
            consoles: cx.new(|cx| Consoles::embedded(&gallery, cx)),
            gallery,
            shared,
            clock,
        }
    }

    /// Keep what should move moving. Off screen, the panel holds its place.
    fn animate(&mut self, window: &Window, cx: &mut Context<Self>) {
        let active = self.shared.read(cx).active;
        let playing = self.machine.playback == totemui::Playback::Playing;
        self.playing
            .follow(playing, cx, |home, ms, _| home.machine.advance(ms));
        self.pulsing.follow(active, cx, |home, _, _| {
            home.machine.frame = home.machine.frame.wrapping_add(1);
        });
        self.sweeping.follow(active, cx, |home, ms, _| {
            home.angle = (home.angle + ms * 0.06) % 360.0;
        });
        // The pad is still while someone uses it.
        let held = self.pad.contains_focused(window, cx);
        self.tracing.follow(!held, cx, |home, ms, cx| {
            if let Some(points) = home.spiral.advance(ms) {
                home.shared.update(cx, |shared, _| shared.points = points);
            }
        });
    }

    /// A handler that changes one of the shared values.
    fn share<T: Clone + 'static>(
        &self,
        change: fn(&mut Shared, T, &mut Context<Shared>),
    ) -> impl Fn(&T, &mut Window, &mut App) + 'static + use<T> {
        let shared = self.shared.clone();
        move |value, _, cx| {
            shared.update(cx, |shared, cx| {
                change(shared, value.clone(), cx);
                cx.notify();
            });
        }
    }

    fn add_note(&mut self) {
        let message = self.message.trim();
        if !message.is_empty() {
            self.machine.last = message.into();
            self.message = SharedString::default();
        }
    }

    fn header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::of(cx);
        let marks = [
            (MarkerShape::Cross, Tone::Blue),
            (MarkerShape::Rise, Tone::Green),
            (MarkerShape::Diamond, Tone::Red),
            (MarkerShape::Outline, Tone::Pink),
        ];
        let marks = marks.map(|(shape, tone)| Marker::new(shape).tone(tone));
        let open = |route: Route| {
            let gallery = self.gallery.clone();
            move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                gallery.update(cx, |_, cx| cx.emit(route));
            }
        };
        let pages = [
            ("CATALOG", Route::CATALOG),
            ("RECIPES", Route::View(View::Recipes)),
            ("TEMPLATES", Route::View(View::Templates)),
            ("PARALLAX", Route::View(View::Parallax)),
        ];
        let nav = line()
            .gap(px(5.0))
            .ml(px(6.0))
            .children(pages.map(|(name, route)| link(name, cx).on_click(open(route))))
            .children(
                SITES.map(|(name, url)| link(name, cx).on_click(move |_, _, cx| cx.open_url(url))),
            );

        // Dark on bright, and the list it opens too.
        let (paper, blue) = (theme.paper, theme.blue);
        let scheme = Theme {
            ink: theme.blue,
            panel: theme.paper,
            line: theme.ink,
            muted: theme.ink,
            paper: theme.ink,
            blue: theme.ink,
            ..(*theme).clone()
        };
        let picker = motion_picker("fps", "Motion FPS", &self.clock, cx);
        let picker = div()
            .id("motion")
            .flex()
            .items_center()
            .justify_center()
            .w(px(90.0))
            .h(px(27.0))
            .bg(blue)
            .hover(|picker| picker.bg(paper))
            .child(ThemeScope::new(scheme).child(picker));
        line()
            .mb(px(7.0))
            .h(px(28.0))
            .child(Value::new("TOTEMui").scale(2))
            .children(marks)
            .child(nav)
            .child(div().flex_1())
            .child(picker)
    }

    fn levels(&self, cx: &mut Context<Self>) -> Div {
        let shared = self.shared.read(cx);
        let gain = shared.gain;
        let peak = shared.samples.iter().copied().fold(0.0, f64::max);
        let history = Sparkline::new(shared.samples.clone())
            .range(0, 100)
            .plot(Plot::Filled);
        let om = FaderOm::new()
            .label(Part::with(|label: Label| {
                label.tone(Tone::Blue).om(LabelOm::new().rule(true))
            }))
            .value(Part::with(|value: Value| {
                value.om(ValueOm::new().unit("%"))
            }))
            .scale(true)
            .history(history);
        let meter = Meter::new(gain).om(MeterOm::new().peak(peak).threshold(85.0).scale(false));
        let peak = Value::new(peak)
            .treatment(Treatment::Accent)
            .om(ValueOm::new().prefix("PEAK"));
        stack()
            .w(px(182.0))
            .child(
                Fader::new("gain", "GAIN", gain)
                    .on_change(self.share(Shared::set_gain))
                    .om(om),
            )
            .child(meter)
            .child(
                spread()
                    .child(peak)
                    .child(Delta::new(shared.baseline, gain)),
            )
    }

    fn sequence(&self) -> Div {
        let machine = &self.machine;
        let tracks: Vec<LaneTrack> = machine
            .tracks
            .iter()
            .enumerate()
            .map(|(voice, steps)| {
                let event = |step: &u32| LaneEvent::new(*step, SHAPES[voice]).tone(TONES[voice]);
                LaneTrack::new(ACTIONS[voice], LANES[voice], steps.iter().map(event))
            })
            .collect();
        let live = Live::new(machine.live()).id("live");
        stack()
            .w(px(200.0))
            .child(
                spread()
                    .child(live)
                    .child(Time::elapsed(machine.playhead).id("time")),
            )
            .child(
                EventLanes::new(tracks, (0.0, f64::from(STEPS)))
                    .om(EventLanesOm::new().playhead(machine.playhead)),
            )
            .child(TimeAxis::new(machine.playhead, STEPS).ticks(TimeAxisTicks::Major))
    }

    fn playback(&self, cx: &mut Context<Self>) -> Div {
        let machine = &self.machine;
        let transport = Transport::new(
            "playback",
            "Playback",
            machine.playback,
            machine.playhead,
            STEPS,
        )
        .on_command(edit(cx, |home: &mut Self, command: TransportCommand| {
            home.machine.command(command);
        }));
        let markers = vec![
            ScrubberMarker::new(4, MarkerShape::Diamond),
            ScrubberMarker::new(20, MarkerShape::Dot),
        ];
        let seek = Scrubber::new("seek", "Seek", machine.playhead, STEPS)
            .on_change(edit(cx, |home: &mut Self, to| home.machine.seek(to)))
            .om(ScrubberOm::new().markers(markers));
        let range = RangeSelector::new("loop", "Loop range", machine.range)
            .range(0, STEPS)
            .min_span(1)
            .on_change(edit(cx, |home: &mut Self, range: Interval| {
                home.machine.range = range;
            }))
            .om(RangeSelectorOm::new().endpoints(true));
        let looping = Switch::new("looping", "LOOP", machine.looping)
            .on_change(edit(cx, |home: &mut Self, on| home.machine.looping = on))
            .om(SwitchOm::new().label(true));
        let events = Counter::new(machine.events() as f64, STEPS * VOICES as u32).id("events");
        stack()
            .w(px(182.0))
            .child(transport)
            .child(seek)
            .child(range)
            .child(spread().child(looping).child(events))
    }

    fn mixer(&self, cx: &mut Context<Self>) -> Div {
        let machine = &self.machine;
        let volumes = machine.volumes();
        let levels = machine.levels(self.shared.read(cx).output);
        let banks = BANKS.map(|bank| SelectorOption::new(bank, bank));
        let banks = Selector::new("bank", "Bank", BANKS[machine.bank], banks).on_change(edit(
            cx,
            |home: &mut Self, id: SharedString| {
                if let Some(bank) = BANKS.iter().position(|bank| *bank == id.as_ref()) {
                    home.machine.bank = bank;
                }
            },
        ));
        let channels = (0..VOICES).map(|voice| {
            let number = voice + 1;
            let volume = volumes[voice];
            let fader = Fader::new(("channel", voice), format!("Channel {number}"), volume)
                .orientation(Orientation::Vertical)
                .on_change(edit(cx, move |home: &mut Self, volume| {
                    home.machine.set_volume(voice, volume);
                }));
            let meter = Meter::new(levels[voice])
                .orientation(Orientation::Vertical)
                .fill(MeterFill::Segmented)
                .om(MeterOm::none())
                .id(("output", voice))
                .aria_label(format!("Output {number}"));
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(2.0))
                .w(px(31.0))
                .child(Label::new(format!("0{number}")).tone(TONES[voice]))
                .child(div().flex().gap(px(1.0)).child(fader).child(tinted(
                    TONES[voice],
                    meter,
                    cx,
                )))
                .child(Value::new(volume).treatment(Treatment::Plain))
        });
        stack()
            .child(
                line()
                    .child(banks)
                    .child(Label::new("BANK").tone(Tone::Muted).tracking(1.0)),
            )
            .child(line().items_start().children(channels))
    }

    fn knobs(&self, cx: &mut Context<Self>) -> Div {
        let knobs = KNOBS.iter().enumerate().map(|(index, name)| {
            let tone = TONES[index + 1];
            Encoder::new(*name, *name, self.machine.knobs[index])
                .on_change(edit(cx, move |home: &mut Self, value| {
                    home.machine.knobs[index] = value;
                }))
                .om(EncoderOm::new()
                    .label(Part::with(move |label: Label| label.tone(tone)))
                    .value(true))
        });
        line().gap(px(5.0)).items_start().children(knobs)
    }

    fn radar(&self, cx: &mut Context<Self>) -> Div {
        let shared = self.shared.read(cx);
        let (point, _) = shared.position();
        let mut blips = targets()[..4].to_vec();
        blips.push(ScopeBlip::new("xy", point, totemui::BlipKind::Diamond).tone(Tone::Pink));
        let (sweep, angle) = if shared.active {
            (ScopeSweep::Scanning, self.angle)
        } else {
            (ScopeSweep::Still, 45.0)
        };
        let scope = Scope::new("scope", blips).sweep(sweep).angle(angle);
        // Without the frame around it.
        let dial = div()
            .relative()
            .flex_none()
            .m(px(1.0))
            .size(px(126.0))
            .overflow_hidden()
            .child(div().absolute().left(px(-1.0)).top(px(-1.0)).child(scope));
        let scan = Switch::new("scan", "SCAN", shared.active)
            .on_change(self.share(|shared, on, _| shared.active = on));
        let lamp = StateLamp::new(LampState::from(shared.active)).id("scanning");
        let tags = div()
            .relative()
            .w(px(89.0))
            .h(px(128.0))
            .child(place(0.0, 7.0).child(DataTag::new("X PAN").value(point.x).id("x")))
            .child(
                place(0.0, 49.0).child(
                    DataTag::new("Y TILT")
                        .value(point.y)
                        .state(DataTagState::Pinned)
                        .id("y"),
                ),
            )
            .child(place(0.0, 93.0).child(line().child(scan).child(lamp)));
        div().flex().gap(px(6.0)).child(dial).child(tags)
    }

    fn position(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let shared = self.shared.read(cx);
        let (point, _) = shared.position();
        let grid = Part::with(|grid: Grid| grid.om(GridOm::new().quadrants(true)));
        let pad = XYPad::new("position", "Position", point)
            .on_change(self.share(|shared, to: Point, cx| shared.move_to(to, cx)))
            .om(XYPadOm::new()
                .grid(grid)
                .trail(MovementTrail::new(shared.points.clone())));
        let focus = self.pad.clone();
        div()
            .track_focus(&self.pad)
            // A press elsewhere lets go of the pad, as in a browser.
            .on_mouse_down_out(move |_, window, cx| {
                if focus.contains_focused(window, cx) {
                    window.blur(cx);
                }
            })
            .child(pad)
    }

    fn wheel(&self, cx: &mut Context<Self>) -> Div {
        let mut items = directions();
        for (item, pinned) in items.iter_mut().zip(self.pins) {
            item.pinned = pinned;
        }
        let index = self.slot - 1;
        let current: SharedString = items[index].id.clone();
        let find =
            |items: &[WheelItem], id: &SharedString| items.iter().position(|it| it.id == *id);
        let wheel = WheelSelector::new("direction", "Idea direction", current, items).on_change(
            edit(cx, move |home: &mut Self, id: SharedString| {
                if let Some(index) = find(&directions(), &id) {
                    home.slot = index + 1;
                }
            }),
        );
        let slot = Stepper::new("slot", "Slot", self.slot as f64)
            .range(1, 8)
            .on_change(edit(cx, |home: &mut Self, slot: f64| {
                home.slot = slot as usize;
            }));
        let pin = OptionRow::new("pin", "PIN", self.pins[index])
            .width(62.0)
            .on_change(edit(cx, move |home: &mut Self, on| home.pins[index] = on));
        stack()
            .items_center()
            .child(wheel)
            .child(line().child(slot).child(pin))
    }

    fn spectrum(&self, cx: &mut Context<Self>) -> Div {
        let mut spectra = self.machine.spectra(self.shared.read(cx).gain).into_iter();
        let newest = spectra.next().unwrap_or_default();
        let tuned = self.machine.tuned();
        let spectrum = Spectrum::new(newest)
            .height(29.0)
            .span((110.0, 142.0))
            .cursor(tuned)
            .om(SpectrumOm::new().waterfall(spectra));
        let tag = |text: String, state| FrequencyTag::new(text).state(state);
        stack().child(spectrum).child(
            spread()
                .child(tag("134.95".into(), FrequencyTagState::Idle))
                .child(tag(format!("{tuned:.2}"), FrequencyTagState::Live).id("tuned")),
        )
    }

    fn values(&self, cx: &mut Context<Self>) -> Div {
        let shared = self.shared.read(cx);
        let level = |gain: &f64| round(gain * shared.output / 100.0);
        let history: Vec<f64> = shared.samples.iter().map(level).collect();
        let items = KNOBS.iter().zip(self.machine.knobs);
        let status = Status::new(items.map(|(name, value)| StatusItem::new(*name, value)))
            .treatment(Treatment::Accent)
            .id("parameters");
        stack().child(Panel::new("LEVELS").child(status)).child(
            Sparkline::new(history)
                .range(0, 100)
                .plot(Plot::Stepped)
                .om(SparklineOm::none()),
        )
    }

    fn stereo(&self, cx: &mut Context<Self>) -> Div {
        let sides = [("L", "Left", Tone::Green), ("R", "Right", Tone::Pink)];
        let levels = self.machine.stereo(self.shared.read(cx).output);
        let rows = sides
            .into_iter()
            .zip(levels)
            .map(|((side, name, tone), level)| {
                let meter = Meter::new(level)
                    .fill(MeterFill::Segmented)
                    .om(MeterOm::none())
                    .id(name)
                    .aria_label(name);
                line()
                    .child(Label::new(side).tone(tone))
                    .child(tinted(tone, meter, cx))
            });
        stack().children(rows)
    }

    fn pads(&self, cx: &mut Context<Self>) -> Div {
        let pads = keys().into_iter().enumerate().map(|(voice, key)| {
            let pad = TriggerPad::new(ACTIONS[voice], ACTIONS[voice]).on_hit(cx.listener(
                move |home, _, _, cx| {
                    home.machine.hit(voice);
                    cx.notify();
                },
            ));
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(2.0))
                .child(pad)
                .child(Binding::key(key.key).face(key.face))
        });
        div().flex().children(pads)
    }

    fn readings(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let om = HeaderOm::new()
            .keys(FaceKeys::new(keys()))
            .status("CH 01 – 04")
            .readouts(HeaderReadouts::new(4, self.clock.fps(cx).hz()));
        let header = Header::new(format!("MIX / {}", BANKS[self.machine.bank])).om(om);
        let theme = Theme {
            gap: px(4.0),
            ..(*Theme::of(cx)).clone()
        };
        ThemeScope::new(theme).child(header)
    }

    fn output(&self, cx: &mut Context<Self>) -> Div {
        let output = self.shared.read(cx).output;
        let fader = Fader::new("output", "OUT", output)
            .on_change(self.share(|shared, output, _| shared.output = output))
            .om(FaderOm::new().label(true).value(true));
        let meter = Meter::new(output)
            .fill(MeterFill::Segmented)
            .om(MeterOm::none());
        stack().child(fader).child(meter)
    }

    fn note(&self, cx: &mut Context<Self>) -> Div {
        let add = cx.listener(|home: &mut Self, _: &ClickEvent, _, cx| {
            home.add_note();
            cx.notify();
        });
        let field = TextInput::new("note", "Note", self.message.clone())
            .placeholder("NOTE")
            .max_length(18)
            .on_change(edit(cx, |home: &mut Self, text| home.message = text))
            .on_submit(edit(cx, |home: &mut Self, _: SharedString| home.add_note()));
        let last =
            ChatOutput::new([ChatRun::new(self.machine.last.clone()).highlight(Face::Green)])
                .size(ChatSize::Compact)
                .highlight(ChatHighlight::Ink)
                .width(175.0)
                .id("last");
        let set = Button::new("set", "SET")
            .disabled(self.message.trim().is_empty())
            .on_click(add);
        stack()
            .w(px(249.0))
            .child(field)
            .child(spread().child(last).child(set))
    }

    fn field(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let machine = &self.machine;
        let timing = Callout::new(
            format!("STEP {}", machine.playhead.floor()),
            format!("IN {}", machine.range.start),
        )
        .third(format!("OUT {}", machine.range.end))
        .accent(CalloutAccent::Secondary)
        .om(totemui::CalloutOm::new().third(true));
        let radar = self
            .sweeping
            .watch(cx, |home: &mut Self| &mut home.sweeping);
        let pad = self.tracing.watch(cx, |home: &mut Self| &mut home.tracing);
        let playing = self.playing.watch(cx, |home: &mut Self| &mut home.playing);
        let pulsing = self.pulsing.watch(cx, |home: &mut Self| &mut home.pulsing);
        div()
            .relative()
            .flex_none()
            .w(px(FIELD.0))
            .h(px(FIELD.1))
            .child(playing)
            .child(pulsing)
            .child(section("Levels", 0.0, 0.0, self.levels(cx)))
            .child(section("Sequence", 188.0, 0.0, self.sequence()))
            .child(section("Playback controls", 394.0, 0.0, self.playback(cx)))
            .child(section("Mixer", 580.0, 0.0, self.mixer(cx)))
            .child(section("Parameters", 0.0, 161.0, self.knobs(cx)))
            .child(section("Scope", 188.0, 133.0, self.radar(cx).child(radar)))
            .child(section(
                "Position pad",
                448.0,
                144.0,
                div().child(self.position(cx)).child(pad),
            ))
            .child(section("Idea wheel", 180.0, 267.0, self.wheel(cx)))
            .child(section("Spectrum", 5.0, 262.0, self.spectrum(cx)))
            .child(section("Parameter readings", 0.0, 390.0, self.values(cx)))
            .child(section("Stereo levels", 421.0, 279.0, self.stereo(cx)))
            .child(place(626.0, 247.0).child(timing))
            .child(section("Triggers", 460.0, 309.0, self.pads(cx)))
            .child(place(478.0, 398.0).child(self.readings(cx)))
            .child(section("Output", 0.0, 332.0, self.output(cx)))
            .child(section("Notes", 462.0, 440.0, self.note(cx)))
    }
}

impl Render for Home {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.animate(window, cx);
        let theme = Theme::of(cx);
        let panel = div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(FIELD.0))
            .pt(px(8.0))
            .pb(px(8.0))
            .child(self.header(cx))
            .child(self.field(cx));
        let page = div()
            .id("home")
            .flex()
            .flex_col()
            .items_center()
            .size_full()
            .overflow_y_scroll()
            .bg(theme.ink)
            .child(panel)
            .child(self.consoles.clone());
        let keys = keys().into_iter().enumerate();
        keys.fold(
            Bindings::new("pads").whole_window().size_full(),
            |scope, (voice, key)| {
                let hit = cx.listener(move |home, _, _, cx| {
                    home.machine.hit(voice);
                    cx.notify();
                });
                scope.on(&key.key, hit)
            },
        )
        .child(page)
    }
}

fn line() -> Div {
    div().flex().items_center().gap(px(4.0))
}

fn spread() -> Div {
    line().justify_between().w_full()
}

fn stack() -> Div {
    div().flex().flex_col().items_start().gap(px(2.0))
}

fn place(left: f32, top: f32) -> Div {
    div().absolute().left(px(left)).top(px(top))
}

/// A named part of the panel.
fn section(name: &'static str, left: f32, top: f32, content: Div) -> impl IntoElement {
    place(left, top)
        .id(name)
        .role(Role::Region)
        .aria_label(name)
        .child(content)
}

/// A meter in another color.
fn tinted(tone: Tone, meter: Meter, cx: &App) -> AnyElement {
    let theme = Theme::of(cx);
    let theme = Theme {
        blue: theme.tone(tone),
        ..(*theme).clone()
    };
    ThemeScope::new(theme).child(meter).into_any_element()
}

fn link(name: &'static str, cx: &App) -> gpui::Stateful<Div> {
    let blue = Theme::of(cx).blue;
    div()
        .id(name)
        .role(Role::Link)
        .aria_label(name)
        .focusable()
        .tab_stop(true)
        .cursor_pointer()
        .hover(|link| link.text_color(blue))
        .focus_visible(|link| link.text_color(blue))
        .child(letters(name))
}
