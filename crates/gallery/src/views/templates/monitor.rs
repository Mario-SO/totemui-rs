//! Watch services, read their history and act on one that misbehaves.

use std::time::{SystemTime, UNIX_EPOCH};

use gpui::{
    AnyElement, Context, Div, InteractiveElement, IntoElement, ParentElement, Render, SharedString,
    StatefulInteractiveElement, Styled, Subscription, Window, div, px,
};
use totemui::{
    Alert, Binding, Bindings, Button, ButtonOm, Chart, ChartOm, ChartSeries, Clock, ColumnAlign,
    Command, CommandMenu, Dialog, DialogTone, Dropdown, DropdownOm, DropdownOption, Face, Fader,
    FaderOm, Globe, GlobeBlip, GlobeOm, GlobeRoute, Heatmap, HeatmapOm, HeatmapRow, Label,
    LampState, Live, LiveState, Log, LogEntry, LogLevel, Part, Plot, Scale, StateLamp, StateLampOm,
    Stepper, StepperOm, Switch, SwitchOm, TabItem, Table, TableColumn, TableOm, TableRow, Tabs,
    Tone, Tree, TreeNode, Value, ValueOm,
};

use super::layout::{FRAME, GAP, WIDE, bar, panel, panels, row, screen, stack, ticker};

const GROUPS: [(&str, &[&str]); 3] = [
    ("EDGE", &["GATEWAY", "CDN"]),
    ("CORE", &["API", "AUTH", "JOBS"]),
    ("DATA", &["POSTGRES", "CACHE"]),
];
const DAYS: [&str; 7] = ["MON", "TUE", "WED", "THU", "FRI", "SAT", "SUN"];
const VIEWS: [(&str, &str); 4] = [
    ("overview", "OVERVIEW"),
    ("map", "MAP"),
    ("hosts", "HOSTS"),
    ("rules", "RULES"),
];

/// An edge, its city and place, the country, and how many milliseconds it is from [`HOME`].
type Edge = (&'static str, &'static str, (f64, f64), &'static str, u32);

/// Where requests come in.
const EDGES: [Edge; 5] = [
    ("SFO", "San Francisco", (37.8, -122.4), "USA", 138),
    ("GRU", "São Paulo", (-23.5, -46.6), "BRA", 184),
    ("FRA", "Frankfurt", (50.1, 8.7), "DEU", 24),
    ("BOM", "Mumbai", (19.1, 72.9), "IND", 126),
    ("NRT", "Tokyo", (35.8, 140.4), "JPN", 211),
];
const HOME: (&str, &str, (f64, f64)) = ("DUB", "Dublin", (53.3, -6.3));

/// How many seconds of history there are.
const POINTS: usize = 60;

/// How many seconds a restart takes.
const RESTART: u32 = 5;

/// Repeatable noise from 0 to 1, so that a window always opens on the same picture.
fn noise(seed: f64) -> f64 {
    let n = (seed * 127.1).sin() * 43758.5453;
    n - n.floor()
}

fn sample(name: &str, service: usize, time: usize) -> f64 {
    let (service, seconds) = (service as f64, time as f64);
    let wave = 16.0 * (seconds / 9.0 + service).sin();
    let load = 34.0 + service * 5.0 + wave + 10.0 * noise(seconds + service * 100.0);
    // JOBS spikes every so often.
    let spike = if name == "JOBS" && time % 90 > 66 {
        34.0
    } else {
        0.0
    };
    f64::min(99.0, load + spike)
}

fn latency(load: f64) -> f64 {
    20.0 + load * 2.2
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Health {
    Healthy,
    OverLimit,
    Restarting,
}

pub struct Service {
    pub name: &'static str,
    /// The last seconds of load in percent, oldest first.
    pub load: Vec<f64>,
    /// The same for the slowest responses, in milliseconds.
    pub latency: Vec<f64>,
    /// How many seconds a restart still takes.
    pub down: u32,
}

impl Service {
    pub fn latest(&self) -> f64 {
        self.load.last().copied().unwrap_or_default()
    }

    pub fn health(&self, limit: f64) -> Health {
        if self.down > 0 {
            Health::Restarting
        } else if self.latest() > limit {
            Health::OverLimit
        } else {
            Health::Healthy
        }
    }
}

/// Stands in for your metrics. Replace [`Fleet::advance`] with what your servers report.
pub struct Fleet {
    pub services: Vec<Service>,
    time: usize,
}

impl Fleet {
    pub fn new() -> Self {
        let names = GROUPS.iter().flat_map(|(_, names)| names.iter().copied());
        let services = names.enumerate().map(|(index, name)| {
            let load: Vec<f64> = (0..POINTS).map(|time| sample(name, index, time)).collect();
            Service {
                name,
                latency: load.iter().copied().map(latency).collect(),
                load,
                down: 0,
            }
        });
        Self {
            services: services.collect(),
            time: POINTS,
        }
    }

    /// Let a second pass. Returns the services that finished restarting.
    pub fn advance(&mut self) -> Vec<&'static str> {
        let mut back = Vec::new();
        for (index, service) in self.services.iter_mut().enumerate() {
            let (load, slowest) = if service.down > 0 {
                (0.0, 0.0)
            } else {
                let load = sample(service.name, index, self.time);
                (load, latency(load))
            };
            service.load.remove(0);
            service.load.push(load);
            service.latency.remove(0);
            service.latency.push(slowest);
            if service.down == 1 {
                back.push(service.name);
            }
            service.down = service.down.saturating_sub(1);
        }
        self.time += 1;
        back
    }

    fn position(&self, name: &str) -> usize {
        let place = self.services.iter().position(|item| item.name == name);
        place.expect("only names of services are picked")
    }
}

/// How many requests came in, by day and hour.
fn requests() -> impl Iterator<Item = HeatmapRow> {
    DAYS.iter().enumerate().map(|(day, label)| {
        let peak = if day > 4 { 45.0 } else { 88.0 };
        let count = |hour: usize| {
            let wave = peak * ((hour as f64 - 5.0) / 6.2).sin();
            let count = wave + 18.0 * noise((day * 24 + hour) as f64);
            count.max(2.0).round()
        };
        HeatmapRow::new(*label, *label, (0..24).map(count).collect::<Vec<_>>())
    })
}

/// The time of day in UTC, as in `13:02:10`.
pub fn time_of_day(at: SystemTime) -> String {
    let seconds = at.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() % 86_400;
    let (hours, minutes) = (seconds / 3600, seconds / 60 % 60);
    format!("{hours:02}:{minutes:02}:{:02}", seconds % 60)
}

pub struct Monitor {
    clock: Clock,
    ticker: Option<Subscription>,
    /// The part of a second since the last sample.
    pending: f64,
    fleet: Fleet,
    live: bool,
    selected: &'static str,
    expanded: Vec<SharedString>,
    view: SharedString,
    /// The country of the edge that is picked.
    region: SharedString,
    /// The sample that both charts read out.
    cursor: Option<usize>,
    limit: f64,
    minutes: f64,
    channel: SharedString,
    paging: bool,
    /// The service whose alert was dismissed.
    quiet: Option<&'static str>,
    asking: bool,
    palette: bool,
    entries: Vec<LogEntry>,
    written: usize,
}

impl Monitor {
    pub fn new(clock: &Clock, cx: &mut Context<Self>) -> Self {
        let entries = vec![
            LogEntry::new(0, "API 4.12.0 ROLLED OUT")
                .time("13:02:10")
                .source("DEPLOY")
                .level(LogLevel::Good),
            LogEntry::new(1, "EVICTIONS ABOVE NORMAL")
                .time("13:03:44")
                .source("CACHE")
                .level(LogLevel::Warn),
        ];
        let mut monitor = Self {
            clock: clock.clone(),
            ticker: None,
            pending: 0.0,
            fleet: Fleet::new(),
            live: true,
            selected: "API",
            expanded: GROUPS.map(|(group, _)| group.into()).into(),
            view: "overview".into(),
            region: "BRA".into(),
            cursor: None,
            limit: 85.0,
            minutes: 5.0,
            channel: "page".into(),
            paging: true,
            quiet: None,
            asking: false,
            palette: false,
            written: entries.len(),
            entries,
        };
        monitor.set_live(true, cx);
        monitor
    }

    fn set_live(&mut self, live: bool, cx: &mut Context<Self>) {
        self.live = live;
        self.ticker = live.then(|| ticker(&self.clock, cx, Self::tick)).flatten();
        cx.notify();
    }

    fn tick(&mut self, seconds: f64, cx: &mut Context<Self>) {
        self.pending += seconds;
        if self.pending < 1.0 {
            return;
        }
        self.pending = 0.0;
        for name in self.fleet.advance() {
            self.write(name, "BACK UP", LogLevel::Good);
        }
        cx.notify();
    }

    fn write(&mut self, source: &'static str, text: impl Into<SharedString>, level: LogLevel) {
        // The last sixty lines are enough to scroll through.
        self.entries.drain(..self.entries.len().saturating_sub(60));
        self.entries.push(
            LogEntry::new(self.written, text)
                .time(time_of_day(SystemTime::now()))
                .source(source)
                .level(level),
        );
        self.written += 1;
    }

    fn select(&mut self, name: &str) {
        // A group in the tree is not a service.
        if let Some(service) = self.fleet.services.iter().find(|item| item.name == name) {
            self.selected = service.name;
        }
    }

    fn restart(&mut self, cx: &mut Context<Self>) {
        self.asking = false;
        let index = self.fleet.position(self.selected);
        self.fleet.services[index].down = RESTART;
        self.write(self.selected, "RESTARTING", LogLevel::Warn);
        cx.notify();
    }

    /// Do what was picked in the command menu.
    fn run(&mut self, command: &str, cx: &mut Context<Self>) {
        self.palette = false;
        match command.split_once(' ') {
            Some(("view", view)) => self.view = view.to_string().into(),
            Some(("open", service)) => self.select(service),
            _ if command == "restart" => self.asking = true,
            _ => self.set_live(!self.live, cx),
        }
        cx.notify();
    }

    fn commands(&self) -> Vec<Command> {
        let live = if self.live {
            "PAUSE UPDATES"
        } else {
            "RESUME UPDATES"
        };
        let mut commands = vec![
            Command::new("restart", format!("RESTART {}", self.selected))
                .group("ACTIONS")
                .keywords("reboot"),
            Command::new("live", live)
                .group("ACTIONS")
                .keys(["P"])
                .face(Face::Green),
        ];
        commands.extend(VIEWS.map(|(id, label)| {
            Command::new(format!("view {id}"), format!("SHOW {label}")).group("VIEWS")
        }));
        commands.extend(self.fleet.services.iter().map(|service| {
            Command::new(format!("open {}", service.name), service.name).group("SERVICES")
        }));
        commands
    }

    fn header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let live = if self.live {
            LiveState::Live
        } else {
            LiveState::Held
        };
        let modifier = if cfg!(target_os = "macos") {
            "⌘"
        } else {
            "CTRL"
        };
        let pause = Button::new("pause", if self.live { "PAUSE" } else { "RESUME" })
            .on_click(cx.listener(|monitor, _, _, cx| monitor.set_live(!monitor.live, cx)));
        let commands = Button::new("commands", "COMMANDS")
            .om(ButtonOm::new().binding(Binding::chord([modifier, "K"])))
            .on_click(cx.listener(|monitor, _, _, cx| {
                monitor.palette = true;
                cx.notify();
            }));
        bar()
            .mb(px(8.0))
            .child(
                row()
                    .child(Value::new("PROD / EU-WEST"))
                    .child(Live::new(live)),
            )
            .child(row().child(pause).child(commands))
    }

    /// Say which service is over the limit, unless that was dismissed.
    fn alert(&self, width: f32, cx: &mut Context<Self>) -> Option<AnyElement> {
        let hot = self.fleet.services.iter().find(|service| {
            service.health(self.limit) == Health::OverLimit && self.quiet != Some(service.name)
        });
        let name = hot?.name;
        let open = Button::new("open", "OPEN").on_click(cx.listener(move |monitor, _, _, cx| {
            monitor.selected = name;
            monitor.view = "overview".into();
            cx.notify();
        }));
        let alert = Alert::new("hot", format!("{name} ABOVE {}%", self.limit))
            .level(LogLevel::Error)
            .message("Load has crossed the limit you set.")
            .width(width)
            .action(open)
            .on_dismiss(cx.listener(move |monitor, _, _, cx| {
                monitor.quiet = Some(name);
                cx.notify();
            }));
        Some(div().mb(px(GAP)).child(alert).into_any_element())
    }

    fn tree(&self, width: f32, cx: &mut Context<Self>) -> impl IntoElement {
        let leaf = |name: &&'static str| {
            let service = &self.fleet.services[self.fleet.position(name)];
            let node = TreeNode::new(*name, *name);
            match service.health(self.limit) {
                Health::Healthy => node.note(format!("{:.0}%", service.latest())),
                Health::OverLimit => {
                    let note = format!("{:.0}%", service.latest());
                    node.tone(Tone::Red).note(note)
                }
                Health::Restarting => node.tone(Tone::Red).note("DOWN"),
            }
        };
        let nodes = GROUPS
            .map(|(group, names)| TreeNode::new(group, group).children(names.iter().map(leaf)));
        Tree::new("services", "Services", nodes)
            .width(width)
            .selected(self.selected)
            .expanded(self.expanded.clone())
            .on_selected_change(cx.listener(|monitor, id: &SharedString, _, cx| {
                monitor.select(id);
                cx.notify();
            }))
            .on_expanded_change(cx.listener(|monitor, expanded: &Vec<_>, _, cx| {
                monitor.expanded.clone_from(expanded);
                cx.notify();
            }))
    }

    fn service(&self) -> &Service {
        &self.fleet.services[self.fleet.position(self.selected)]
    }

    /// How the picked service is doing.
    fn summary(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let service = self.service();
        let (lamp, word, tone) = match service.health(self.limit) {
            Health::Healthy => (LampState::On, "HEALTHY", Tone::Green),
            Health::OverLimit => (LampState::Pending, "OVER LIMIT", Tone::Red),
            Health::Restarting => (LampState::Off, "RESTARTING", Tone::Red),
        };
        let restart = Button::new("restart", "RESTART")
            .disabled(service.down > 0)
            .on_click(cx.listener(|monitor, _, _, cx| {
                monitor.asking = true;
                cx.notify();
            }));
        bar()
            .child(
                row()
                    .child(StateLamp::new(lamp).om(StateLampOm::none()))
                    .child(Label::new(word).tone(tone)),
            )
            .child(restart)
    }

    fn views(&self, width: f32, cx: &mut Context<Self>) -> impl IntoElement {
        let tabs = VIEWS.map(|(id, label)| {
            let tab = TabItem::new(id, label);
            if id == "hosts" { tab.count(4) } else { tab }
        });
        let view = match self.view.as_ref() {
            "map" => self.map(width, cx).into_any_element(),
            "hosts" => self.hosts().into_any_element(),
            "rules" => self.rules(cx).into_any_element(),
            _ => self.overview(width, cx).into_any_element(),
        };
        Tabs::new("views", "Service views", self.view.clone(), tabs)
            .on_change(cx.listener(|monitor, view: &SharedString, _, cx| {
                monitor.view = view.clone();
                cx.notify();
            }))
            .child(div().w(px(width)).child(view))
    }

    fn overview(&self, width: f32, cx: &mut Context<Self>) -> impl IntoElement {
        let service = self.service();
        // One cursor reads both charts.
        let point =
            |monitor: &mut Self, cursor: &Option<usize>, _: &mut Window, cx: &mut Context<Self>| {
                monitor.cursor = *cursor;
                cx.notify();
            };
        let plot = |chart: Chart| {
            chart
                .width((width.min(900.0) - 60.0).max(160.0))
                .height(90.0)
                .span((-(POINTS as f64), 0.0))
                .cursor(self.cursor)
                .format(|value| format!("{value:.0}"))
        };
        let load = ChartSeries::new("load", "LOAD %", service.load.clone());
        let load = plot(Chart::new("load", "Load", [load]))
            .plot(Plot::Filled)
            .on_cursor_change(cx.listener(point))
            .om(ChartOm::new()
                .scale(Part::with(|scale: Scale| scale.ticks([0.0, 50.0, 100.0])))
                .threshold(self.limit));

        let half: Vec<f64> = service.latency.iter().map(|ms| ms * 0.5).collect();
        let latency = [
            ChartSeries::new("p50", "P50 MS", half).tone(Tone::Green),
            ChartSeries::new("p99", "P99 MS", service.latency.clone()).tone(Tone::Pink),
        ];
        let latency = plot(Chart::new("latency", "Latency", latency))
            .range(0, 300)
            .on_cursor_change(cx.listener(point))
            .om(ChartOm::new()
                .scale(Part::with(|scale: Scale| scale.ticks([0.0, 150.0, 300.0])))
                .axis(Part::with(|axis: Scale| axis.ticks([-60.0, -30.0, 0.0]))));

        let hours = (0..24).map(|hour| format!("{hour:02}"));
        let heatmap = Heatmap::new("Requests by hour", requests(), hours)
            .tone(Face::Green)
            .cell(((width - 40.0) / 24.0).floor().clamp(8.0, 20.0))
            .om(HeatmapOm::new().columns(4).key(true));
        stack()
            .child(load)
            .child(latency)
            .child(Label::new("REQUESTS BY HOUR").tone(Tone::Muted))
            .child(
                div()
                    .id("requests")
                    .max_w_full()
                    .overflow_x_scroll()
                    .child(heatmap),
            )
    }

    /// Where the edges are, and how far away.
    fn map(&self, width: f32, cx: &mut Context<Self>) -> impl IntoElement {
        // The globe and the table share a region.
        let pick =
            |monitor: &mut Self, region: &SharedString, _: &mut Window, cx: &mut Context<Self>| {
                monitor.region = region.clone();
                cx.notify();
            };
        let (home, city, place) = HOME;
        let home = GlobeBlip::new(home, place)
            .tag(home)
            .label(city)
            .tone(Tone::Pink);
        let edges =
            EDGES.map(|(edge, city, place, ..)| GlobeBlip::new(edge, place).tag(edge).label(city));
        let blips: Vec<GlobeBlip> = [home].into_iter().chain(edges).collect();
        let globe = Globe::new("edges")
            .label("Edge locations")
            .size((width.min(900.0) - 100.0).clamp(160.0, 400.0))
            .height(270.0)
            .drag(true)
            .region(Some(&self.region))
            .on_region_change(cx.listener(pick))
            .regions(EDGES.map(|(.., region, _)| region))
            .blips(blips)
            .routes(EDGES.map(|(edge, ..)| GlobeRoute::new(HOME.0, edge)))
            .om(GlobeOm::new().dial(true).pin(false));
        let columns = [
            TableColumn::new("edge", "EDGE"),
            TableColumn::new("city", "CITY"),
            TableColumn::new("latency", "MS").align(ColumnAlign::End),
        ];
        let rows = EDGES.map(|(edge, city, _, region, latency)| {
            TableRow::new(region)
                .cell("edge", edge)
                .cell("city", city.to_uppercase())
                .cell("latency", latency)
        });
        let table = Table::new("latencies", "Edges", columns, rows)
            .selected(Some(&self.region))
            .on_change(cx.listener(pick));
        row().gap(px(32.0)).child(globe).child(
            div()
                .id("latencies")
                .max_w_full()
                .overflow_x_scroll()
                .child(table),
        )
    }

    fn hosts(&self) -> impl IntoElement {
        let service = self.service();
        let index = self.fleet.position(self.selected);
        let columns = [
            TableColumn::new("host", "HOST"),
            TableColumn::new("zone", "ZONE"),
            TableColumn::new("cpu", "CPU").align(ColumnAlign::End),
            TableColumn::new("mem", "MEM").align(ColumnAlign::End),
            TableColumn::new("up", "UP").align(ColumnAlign::End),
        ];
        let rows: Vec<TableRow> = ["A", "A", "B", "C"]
            .iter()
            .enumerate()
            .map(|(host, zone)| {
                let cpu = service.latest() * (0.8 + host as f64 * 0.08);
                let memory = 40.0 + (noise((index * 9 + host) as f64) * 40.0).round();
                let days = if service.down > 0 { 0 } else { 12 + host * 7 };
                TableRow::new(host.to_string())
                    .cell("host", format!("{}-0{}", service.name, host + 1))
                    .cell("zone", format!("EUW1-{zone}"))
                    .cell("cpu", format!("{cpu:.0}%"))
                    .cell("mem", format!("{memory}%"))
                    .cell("up", format!("{days} D"))
            })
            .collect();
        div()
            .id("hosts")
            .max_w_full()
            .overflow_x_scroll()
            .child(Table::new("table", "Hosts", columns, rows).om(TableOm::new().rules(true)))
    }

    fn rules(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let limit = Fader::new("limit", "ALERT ABOVE", self.limit)
            .default_value(85)
            .on_change(cx.listener(|monitor, limit: &f64, _, cx| {
                monitor.limit = *limit;
                cx.notify();
            }))
            .om(FaderOm::new()
                .label(true)
                .value(Part::with(|value: Value| {
                    value.om(ValueOm::new().unit("%"))
                }))
                .scale(true));
        let minutes = Stepper::new("minutes", "FOR AT LEAST", self.minutes)
            .range(1, 30)
            .format(|minutes| format!("{minutes} MIN"))
            .on_change(cx.listener(|monitor, minutes: &f64, _, cx| {
                monitor.minutes = *minutes;
                cx.notify();
            }))
            .om(StepperOm::new().label(true));
        let options = [
            DropdownOption::new("page", "ON-CALL PAGER"),
            DropdownOption::new("chat", "TEAM CHAT"),
            DropdownOption::new("mail", "EMAIL"),
        ];
        let channel = Dropdown::new("channel", "SEND TO", self.channel.clone(), options)
            .on_change(cx.listener(|monitor, channel: &SharedString, _, cx| {
                monitor.channel = channel.clone();
                cx.notify();
            }))
            .om(DropdownOm::new().label(true));
        let enabled = Switch::new("enabled", "ENABLED", self.paging)
            .on_change(cx.listener(|monitor, enabled: &bool, _, cx| {
                monitor.paging = *enabled;
                cx.notify();
            }))
            .om(SwitchOm::new().label(true).state(true));
        let save = Button::new("save", "SAVE RULE").on_click(cx.listener(|monitor, _, _, cx| {
            let state = if monitor.paging { "ON" } else { "OFF" };
            let (limit, minutes) = (monitor.limit, monitor.minutes);
            let rule = format!("LOAD ABOVE {limit}% FOR {minutes} MIN {state}");
            monitor.write("RULES", rule, LogLevel::Good);
            cx.notify();
        }));
        stack()
            .child(limit)
            .child(minutes)
            .child(channel)
            .child(enabled)
            .child(save)
    }

    fn dialogs(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let cancel = Button::new("cancel", "CANCEL").on_click(cx.listener(|monitor, _, _, cx| {
            monitor.asking = false;
            cx.notify();
        }));
        let confirm = Button::new("confirm", "RESTART")
            .on_click(cx.listener(|monitor, _, _, cx| monitor.restart(cx)));
        let restart = Dialog::new("ask", format!("RESTART {}", self.selected), self.asking)
            .tone(DialogTone::Danger)
            .message("Requests in flight will be dropped. It takes about five seconds.")
            .on_change(cx.listener(|monitor, open: &bool, _, cx| {
                monitor.asking = *open;
                cx.notify();
            }))
            .action(cancel)
            .action(confirm);
        let menu = CommandMenu::new("menu", "Commands", self.commands())
            .width(318.0)
            .auto_focus(true)
            .on_select(cx.listener(|monitor, id: &SharedString, _, cx| monitor.run(id, cx)));
        let palette = Dialog::new("palette", "COMMANDS", self.palette)
            .width(340.0)
            .on_change(cx.listener(|monitor, open: &bool, _, cx| {
                monitor.palette = *open;
                cx.notify();
            }))
            .child(menu);
        div().child(restart).child(palette)
    }

    fn content(&self, width: f32, cx: &mut Context<Self>) -> Div {
        let wide = width >= WIDE;
        let (side, main) = if wide {
            (210.0, width - 210.0 - GAP)
        } else {
            (width, width)
        };
        let service = div()
            .child(self.summary(cx))
            .child(self.views(main - FRAME, cx));
        let events = Log::new("events", "Events", self.entries.clone())
            .lines(5)
            .width(width - FRAME);
        div()
            .child(self.header(cx))
            .children(self.alert(width, cx))
            .child(
                panels(wide)
                    .mb(px(GAP))
                    .child(panel(
                        "SERVICES",
                        side,
                        div().child(self.tree(side - FRAME, cx)),
                    ))
                    .child(panel(self.selected, main, service)),
            )
            .child(panel("EVENTS", width, div().child(events)))
            .child(self.dialogs(cx))
    }
}

impl Render for Monitor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let open = cx.listener(|monitor, _, _, cx| {
            monitor.palette = true;
            cx.notify();
        });
        let pause = cx.listener(|monitor, _, _, cx| monitor.set_live(!monitor.live, cx));
        Bindings::new("monitor")
            .whole_window()
            .size_full()
            .on("Mod+K", open)
            .on("P", pause)
            .child(screen("Service monitor", cx, |monitor, width, _, cx| {
                monitor.content(width, cx)
            }))
    }
}
