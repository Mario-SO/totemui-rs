//! 02: a controller's view of one sector.

use gpui::{
    Context, FocusHandle, IntoElement, ParentElement, Render, SharedString, Styled, Window, div, px,
};
use totemui::{
    Binding, BlipKind, Channel, ChatHighlight, ChatOutput, ChatOutputOm, ChatRun, ChatSize, Clock,
    ColumnAlign, Counter, DataTag, DataTagState, Delta, DeltaOm, Face, FaceKey, FaceKeys,
    FaceKeysLayout, Grid, GridOm, GridQuadrants, GridSystem, Header, HeaderOm, HeaderReadouts,
    Label, Marker, MarkerShape, Meter, MeterOm, OptionRow, OptionRowOm, Orientation, Part, Point,
    Scale, ScaleOm, Scope, ScopeBlip, ScopeOm, ScopeSweep, Selector, SelectorOption, Status,
    StatusItem, Table, TableColumn, TableRow, Tone, Treatment, TriggerPad, TriggerPadOm, ValueOm,
    WheelItem, WheelSelector, WheelSelectorOm, WheelSlot, WheelSlotState, XYPad, XYPadOm,
    prelude::*,
};

use super::motion::{Motion, round};
use super::{column, console, deck, deck_width, edit, inside, is_wide, letters, panel, row, text};

mod airspace;
mod plot;

use airspace::{Airspace, Clearance, bearing, degrees};
use plot::{level, overlay};

/// The classes of aircraft: an id, what it is called, and its mark.
const CLASSES: [(&str, Option<(BlipKind, MarkerShape)>); 5] = [
    ("ALL", None),
    ("HVY", Some((BlipKind::Diamond, MarkerShape::Diamond))),
    ("MED", Some((BlipKind::Plus, MarkerShape::Plus))),
    ("LGT", Some((BlipKind::Dot, MarkerShape::Dot))),
    ("VFR", Some((BlipKind::Tick, MarkerShape::Tick))),
];

fn keys() -> [FaceKey; 4] {
    [
        FaceKey::new("A", "NEXT", Face::Blue),
        FaceKey::new("S", "PREV", Face::Green),
        FaceKey::new("D", "ISSUE", Face::Red),
        FaceKey::new("F", "HDOF", Face::Pink),
    ]
}

pub struct Traffic {
    airspace: Airspace,
    clock: Clock,
    motion: Motion,
    focus: FocusHandle,
}

impl Traffic {
    pub fn new(clock: &Clock, cx: &mut Context<Self>) -> Self {
        Self {
            airspace: Airspace::default(),
            clock: clock.clone(),
            motion: Motion::new(Channel::Motion, clock),
            focus: cx.focus_handle(),
        }
    }

    fn press(&mut self, index: usize, _: &mut Context<Self>) {
        match index {
            0 => self.airspace.step(1),
            1 => self.airspace.step(-1),
            2 => self.airspace.issue(),
            _ => {
                self.airspace.clear = Clearance::HandOff;
                self.airspace.issue();
            }
        }
    }
}

impl Render for Traffic {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.motion.follow(true, cx, |console, ms, _| {
            console.airspace.advance(ms / 1000.0);
        });
        let wide = is_wide(window);
        let airspace = &self.airspace;
        let current = airspace.current();
        let cursor = airspace.cursor;
        let conflicts = airspace.conflicts();
        let conflicted: Vec<&str> = conflicts.iter().flat_map(|(a, b)| [a.id, b.id]).collect();
        let count = airspace.targets.len();
        let in_sector = airspace.in_sector();
        let select = || {
            edit(cx, |it: &mut Self, id: SharedString| {
                it.airspace.select(&id)
            })
        };

        // The map.
        let blips: Vec<ScopeBlip> = airspace
            .targets
            .iter()
            .map(|target| {
                let blip = ScopeBlip::new(target.id, target.at, target.kind);
                if target.id == current.id {
                    blip.tone(Tone::Pink)
                } else if airspace.dimmed(target) {
                    blip.tone(Tone::Muted)
                } else if conflicted.contains(&target.id) {
                    blip.tone(Tone::Red)
                } else {
                    blip
                }
            })
            .collect();
        let trail = current.trail.clone();
        let grid = Part::with(move |grid: Grid| {
            let quadrants = GridQuadrants::default()
                .upper_left("N W")
                .upper_right("N E")
                .lower_left("S W")
                .lower_right("S E");
            grid.system(GridSystem::Cartesian)
                .trail(trail)
                .om(GridOm::new()
                    .center(false)
                    .quadrants(Part::with(move |_| quadrants)))
        });
        let shown = airspace.clone();
        let map = Scope::new("sector", blips)
            .size(if wide { 384.0 } else { 256.0 })
            .sweep(ScopeSweep::Off)
            .selected(current.id)
            .on_change(select())
            .overlay(move |plot, _, cx| overlay(&shown, plot, cx))
            .om(ScopeOm::new().range_grid(grid));
        let miles = |miles: f64| {
            let unit = if miles == 128.0 { "NM" } else { "" };
            format!("{miles}{unit}")
        };
        let prefixed =
            |prefix, value: f64| text(value.to_string()).om(ValueOm::new().prefix(prefix));
        let (word, tone) = if airspace.vector {
            ("LOCK", Tone::Blue)
        } else {
            ("FREE", Tone::Muted)
        };
        let scale = Scale::new(0, 128)
            .ticks([0.0, 64.0, 128.0])
            .format(miles)
            .om(ScaleOm::new().labels(true));
        let radar = panel("SECTOR 12").child(map).child(
            row()
                .child(scale)
                .child(prefixed("TRK", count as f64))
                .child(prefixed("X", cursor.x))
                .child(prefixed("Y", cursor.y))
                .child(Label::new(word).tone(tone).id("lock")),
        );

        // The selected aircraft.
        let idle =
            |title, value: SharedString| DataTag::new(title).value(value).state(DataTagState::Idle);
        let squawk = if current.squawk == "1200" {
            DataTagState::Pinned
        } else {
            DataTagState::Idle
        };
        let sector = if current.handed { "13" } else { "12" };
        let tags = column()
            .child(DataTag::new("ALT").value(level(current)))
            .child(DataTag::new("HDG").value(degrees(current.heading)))
            .child(DataTag::new("SPD").value(format!("{} KT", current.speed)))
            .child(idle("SQUAWK", current.squawk.into()).state(squawk))
            .child(DataTag::new("SECTOR").value(sector))
            .child(
                Delta::new(current.cleared_altitude, round(current.altitude))
                    .om(DeltaOm::new().current(true)),
            )
            .child(Counter::new(in_sector as f64, 8));
        let altitude = Meter::new(current.altitude)
            .range(0, 400)
            .orientation(Orientation::Vertical)
            .om(MeterOm::new()
                .threshold(current.cleared_altitude)
                .scale(false))
            .id("altitude")
            .aria_label("Altitude");
        let altitude = row()
            .items_start()
            .child(
                Scale::new(0, 400)
                    .orientation(Orientation::Vertical)
                    .ticks([0.0, 100.0, 200.0, 300.0, 400.0])
                    .om(ScaleOm::new().labels(true)),
            )
            .child(altitude);
        let telemetry = panel(format!("TELEMETRY / {}", current.id))
            .child(tags)
            .child(altitude);

        // The cursor.
        let width = if wide { 214.0 } else { deck_width(window) };
        let pad = XYPad::new("cursor", "Sector cursor", cursor)
            .size(172.0)
            .x_label("E")
            .y_label("N")
            .on_change(edit(cx, |it: &mut Self, at: Point| it.airspace.cursor = at))
            .om(XYPadOm::new().axis_labels(true).coordinates(true));
        let heading = text(degrees(bearing(current.at, cursor)))
            .treatment(Treatment::Accent)
            .om(ValueOm::new().prefix("BRG").unit("DEG"));
        let status = Status::new([
            StatusItem::new("TFC", in_sector),
            StatusItem::new("CONF", conflicts.len()),
            StatusItem::new("HDOF", count - in_sector),
            StatusItem::new("CLR", airspace.clear.name()),
        ])
        .treatment(Treatment::Accent)
        .min_width(inside(width));
        let pointer = panel("CURSOR").child(pad).child(heading).child(status);

        // What the map shows.
        let on = |on| if on { "ON" } else { "OFF" };
        let option = |id, name, selected, set: fn(&mut Airspace, bool)| {
            OptionRow::new(id, name, selected).on_change(edit(cx, move |it: &mut Self, on| {
                set(&mut it.airspace, on);
            }))
        };
        let fact =
            |label: &'static str, value: &'static str| OptionRowOm::new().metadata((label, value));
        let certainty = (conflicts.len() as f64 * 50.0).min(100.0);
        let locked = if airspace.vector { current.id } else { "--" };
        let options = column()
            .child(
                option("xpdr", "XPDR", airspace.transponder, |it, on| {
                    it.transponder = on;
                })
                .om(fact("TAG", on(airspace.transponder))),
            )
            .child(
                option("vector", "VECTOR", airspace.vector, |it, on| it.vector = on)
                    .om(fact("LCK", locked)),
            )
            .child(
                option("corridor", "CORRIDOR", airspace.corridor, |it, on| {
                    it.corridor = on;
                })
                .om(fact("J41", on(airspace.corridor))),
            )
            .child(
                option("alerts", "ALERTS", airspace.alerts, |it, on| it.alerts = on)
                    .om(OptionRowOm::new().confidence(certainty)),
            );
        let class = CLASSES
            .iter()
            .find(|(_, class)| class.map(|(kind, _)| kind) == airspace.filter);
        let class = class.map_or("ALL", |(name, _)| name);
        let classes = CLASSES.map(|(name, _)| SelectorOption::new(name, name));
        let classes = Selector::new("class", "CLASS", class, classes)
            .columns(5)
            .option(|option, on, _, _| {
                let class = CLASSES.iter().find(|(name, _)| *name == option.id.as_ref());
                let mark = class.and_then(|(_, class)| class.map(|(_, shape)| shape));
                let tone = match (on, mark) {
                    (false, _) => Tone::Muted,
                    (true, None) => Tone::Paper,
                    (true, Some(_)) => Tone::Pink,
                };
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(Marker::new(mark.unwrap_or(MarkerShape::Outline)).tone(tone))
                    .child(letters(&option.label).mt(px(1.0)))
            })
            .on_change(edit(cx, |it: &mut Self, name: SharedString| {
                let class = CLASSES.iter().find(|(id, _)| *id == name.as_ref());
                it.airspace.filter = class.and_then(|(_, class)| class.map(|(kind, _)| kind));
            }));
        let filters = panel("FILTER").child(options).child(classes);

        // The clearances.
        let items = Clearance::ALL.map(|clear| WheelItem::new(clear.name(), clear.name()));
        let wheel = WheelSelector::new("clearance", "Clearance", airspace.clear.name(), items)
            .on_change(edit(cx, |it: &mut Self, name: SharedString| {
                if let Some(clear) = Clearance::parse(&name) {
                    it.airspace.clear = clear;
                }
            }))
            .om(WheelSelectorOm::new().slots(true));
        let issue = TriggerPad::new("issue", "ISSUE")
            .width(72.0)
            .on_hit(cx.listener(|console, _, _, cx| {
                console.airspace.issue();
                cx.notify();
            }))
            .om(TriggerPadOm::new().binding(Binding::key("D").face(Face::Red)));
        let issue = column()
            .w_auto()
            .child(WheelSlot::new(airspace.clear.name()).state(WheelSlotState::Selected))
            .child(issue)
            .child(Label::new(current.id).tone(Tone::Pink).id("cleared"));
        let clear = panel("CLEAR").child(row().items_start().child(wheel).child(issue));

        // The radio.
        let from = airspace.messages.len().saturating_sub(4);
        let recent = &airspace.messages[from..];
        let runs: Vec<ChatRun> = recent
            .iter()
            .enumerate()
            .map(|(index, message)| {
                let last = index + 1 == recent.len();
                let rest = if last { "" } else { "  /  " };
                ChatRun::new(format!("{}{rest}", message.text)).highlight(message.highlight)
            })
            .collect();
        let radio = ChatOutput::new(runs)
            .size(ChatSize::Compact)
            .highlight(ChatHighlight::Ink)
            .width(if wide { 420.0 } else { 280.0 })
            .om(ChatOutputOm::new()
                .header("S12 / 128.40")
                .time(f64::from(airspace.issued)))
            .id("radio");
        let comms = panel("COMMS").child(
            column()
                .child(radio)
                .child(FaceKeys::new(keys()).layout(FaceKeysLayout::Inline)),
        );

        // The strips.
        let end = |id, label| TableColumn::new(id, label).align(ColumnAlign::End);
        let columns = [
            TableColumn::new("id", "TRK"),
            end("alt", "FL"),
            end("hdg", "HDG"),
            end("spd", "KT"),
            TableColumn::new("state", "STATE"),
        ];
        let rows: Vec<TableRow> = airspace
            .targets
            .iter()
            .map(|target| {
                let conflicted = conflicted.contains(&target.id);
                let state = if target.handed {
                    "HDOF"
                } else if target.holds {
                    "HOLD"
                } else if conflicted {
                    "CNF"
                } else {
                    "S12"
                };
                let strip = TableRow::new(target.id)
                    .label(format!("{} strip", target.id))
                    .cell("id", target.id)
                    .cell("alt", round(target.altitude))
                    .cell("hdg", degrees(target.heading))
                    .cell("spd", target.speed)
                    .cell("state", state);
                if conflicted {
                    strip.tone(Tone::Red)
                } else if airspace.dimmed(target) {
                    strip.tone(Tone::Muted)
                } else {
                    strip
                }
            })
            .collect();
        let strips = Table::new("strips", "Flight strips", columns, rows)
            .selected(Some(current.id))
            .on_change(select());
        let strips = panel("STRIPS").child(strips);

        let fps = self.clock.fps(cx).hz();
        let (close, issued) = (conflicts.len(), airspace.issued);
        let header = Header::new("SECTOR 12").om(HeaderOm::new()
            .keys(FaceKeys::new(keys()))
            .status(format!("{in_sector} TRK  /  {close} CNF  /  {issued} CLR"))
            .readouts(HeaderReadouts::new(15, fps)));
        let deck = deck(
            wide,
            [
                &[
                    ("radar", Some(392.0)),
                    ("telemetry", Some(176.0)),
                    ("cursor", Some(214.0)),
                    ("filters", None),
                ],
                &[
                    ("strips", Some(392.0)),
                    ("clear", Some(391.0)),
                    ("comms", None),
                ],
            ],
            [
                radar.at("radar"),
                telemetry.at("telemetry"),
                pointer.at("cursor"),
                filters.at("filters"),
                clear.at("clear"),
                comms.at("comms"),
                strips.at("strips"),
            ],
        );
        let name = ["traffic", "02", "SECTOR TRAFFIC / TELEMETRY"];
        console(name, header, deck, &self.focus, (&keys(), Self::press), cx)
            .child(self.motion.watch(cx, |console| &mut console.motion))
    }
}
