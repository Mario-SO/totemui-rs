//! Talk to a coding agent, follow what it does and approve the risky step.

use gpui::{
    AnyElement, Context, Div, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent,
    ParentElement, Render, Role, ScrollHandle, SharedString, StatefulInteractiveElement, Styled,
    Subscription, Window, div, point, px,
};
use totemui::{
    Alert, Button, ChatHighlight, ChatOutput, ChatOutputOm, ChatRun, ChatSize, Clock, Dropdown,
    DropdownOption, Face, Label, LampState, Log, LogEntry, LogLevel, LogOm, Meter, MeterFill,
    MeterOm, OptionRow, Selector, SelectorOption, StateLamp, StateLampOm, Status, StatusItem,
    TabItem, Tabs, TextInput, Theme, Tone, Treatment, Tree, TreeNode, Value, prelude::*,
};

use super::layout::{FRAME, GAP, WIDE, bar, panel, panels, row, screen, stack, ticker};

/// How many characters of a reply arrive in a second, and how many steps of the plan.
const TYPING: f64 = 90.0;
const PACE: f64 = 0.8;

/// The height of the conversation, and how far an arrow key scrolls it.
const CONVERSATION: f32 = 290.0;
const LINE: f32 = 40.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    pub text: &'static str,
    /// The file it is about.
    pub file: Option<&'static str>,
}

const fn step(text: &'static str, file: Option<&'static str>) -> Step {
    Step { text, file }
}

pub const PLAN: [Step; 4] = [
    step("READ RETRY.TS", Some("retry.ts")),
    step("READ RETRY.TEST.TS", Some("retry.test.ts")),
    step("EDIT RETRY.TS", Some("retry.ts")),
    step("RUN 42 TESTS", None),
];

/// How many steps it takes until the file is edited.
const EDITED: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// For permission.
    Waiting,
    Working,
    Done,
    /// Permission was denied, or the result was read.
    Idle,
}

/// The agent's work on its plan. Replace [`Job::advance`] with the events of your agent.
#[derive(Debug, PartialEq)]
pub struct Job {
    pub phase: Phase,
    /// Steps done, and the part of the next one.
    progress: f64,
}

impl Job {
    pub fn new() -> Self {
        Self {
            phase: Phase::Waiting,
            progress: 0.0,
        }
    }

    /// How many steps are done.
    pub fn done(&self) -> usize {
        (self.progress as usize).min(PLAN.len())
    }

    /// Let time pass while it works. Returns the steps that were finished.
    pub fn advance(&mut self, seconds: f64) -> &'static [Step] {
        if self.phase != Phase::Working {
            return &[];
        }
        let before = self.done();
        self.progress += seconds * PACE;
        let after = self.done();
        if after == PLAN.len() {
            self.phase = Phase::Done;
        }
        &PLAN[before..after]
    }

    pub fn finish(&mut self) {
        self.progress = PLAN.len() as f64;
        self.phase = Phase::Done;
    }
}

/// A question, and as much of the reply as has arrived.
pub struct Turn {
    ask: SharedString,
    reply: Vec<ChatRun>,
    /// Characters of the reply that are on screen.
    shown: f64,
}

impl Turn {
    /// A turn whose reply is still to come.
    pub fn new(ask: impl Into<SharedString>, reply: Vec<ChatRun>) -> Self {
        Self {
            ask: ask.into(),
            reply,
            shown: 0.0,
        }
    }

    /// Show the whole reply at once.
    pub fn complete(mut self) -> Self {
        self.shown = f64::INFINITY;
        self
    }

    pub fn is_streaming(&self) -> bool {
        let length: usize = self.reply.iter().map(|run| run.text.chars().count()).sum();
        self.shown < length as f64
    }

    pub fn advance(&mut self, seconds: f64) {
        self.shown += seconds * TYPING;
    }

    /// The part of the reply that has arrived.
    pub fn arrived(&self) -> Vec<ChatRun> {
        let mut left = self.shown as usize;
        let cut = |run: &ChatRun| {
            let text: String = run.text.chars().take(left).collect();
            left -= text.chars().count();
            ChatRun {
                text: text.into(),
                ..run.clone()
            }
        };
        let runs = self.reply.iter().map(cut);
        runs.filter(|run| !run.text.is_empty()).collect()
    }
}

fn first() -> Turn {
    Turn::new(
        "Why do failed jobs pile up overnight?",
        vec![
            ChatRun::new("Every job that fails is retried "),
            ChatRun::new("at the same moment").highlight(Face::Red),
            ChatRun::new(", so the queue never drains.\n\nI can add "),
            ChatRun::new("exponential backoff with jitter").highlight(Face::Green),
            ChatRun::new(" in retry.ts. That spreads the load and keeps the order."),
        ],
    )
    .complete()
}

/// Stands in for your model. Replace it with a request that streams.
pub fn answer(ask: &SharedString) -> Vec<ChatRun> {
    vec![
        ChatRun::new("You asked: "),
        ChatRun::new(ask).highlight(Face::Blue),
        ChatRun::new(
            "\n\nThis page has no model behind it, so here is a written reply. In your app, \
             stream text into ",
        ),
        ChatRun::new("ChatOutput").highlight(Face::Pink),
        ChatRun::new(" and add each tool call to the "),
        ChatRun::new("Log").highlight(Face::Pink),
        ChatRun::new("."),
    ]
}

/// The files of the project. The one the agent works on is marked once it is edited.
fn files(edited: bool) -> [TreeNode; 3] {
    let retry = TreeNode::new("retry.ts", "RETRY.TS");
    let retry = if edited {
        retry.tone(Tone::Green).note("+9 −2")
    } else {
        retry
    };
    [
        TreeNode::new("src", "SRC").children([
            TreeNode::new("queue.ts", "QUEUE.TS"),
            retry,
            TreeNode::new("worker.ts", "WORKER.TS"),
        ]),
        TreeNode::new("test", "TEST").children([TreeNode::new("retry.test.ts", "RETRY.TEST.TS")]),
        TreeNode::new("readme.md", "README.MD"),
    ]
}

pub struct Agent {
    clock: Clock,
    /// Runs while a reply streams in or the agent works.
    ticker: Option<Subscription>,
    turns: Vec<Turn>,
    draft: SharedString,
    job: Job,
    file: SharedString,
    expanded: Vec<SharedString>,
    view: SharedString,
    mode: SharedString,
    model: SharedString,
    entries: Vec<LogEntry>,
    conversation: FocusHandle,
    scroll: ScrollHandle,
}

impl Agent {
    pub fn new(clock: &Clock, cx: &mut Context<Self>) -> Self {
        let mut agent = Self {
            clock: clock.clone(),
            ticker: None,
            turns: vec![first()],
            draft: SharedString::default(),
            job: Job::new(),
            file: "retry.ts".into(),
            expanded: vec!["src".into(), "test".into()],
            view: "chat".into(),
            mode: "ask".into(),
            model: "large".into(),
            entries: Vec::new(),
            conversation: cx.focus_handle().tab_stop(true),
            scroll: ScrollHandle::new(),
        };
        agent.write("SEARCH \"RETRY\"", LogLevel::Info);
        agent.write("3 FILES FOUND", LogLevel::Good);
        agent
    }

    fn write(&mut self, text: &'static str, level: LogLevel) {
        let entry = LogEntry::new(self.entries.len(), text)
            .source("TOOL")
            .level(level);
        self.entries.push(entry);
    }

    fn is_streaming(&self) -> bool {
        self.turns.last().is_some_and(Turn::is_streaming)
    }

    fn is_busy(&self) -> bool {
        self.is_streaming() || self.job.phase == Phase::Working
    }

    /// Start or stop the ticker, whichever there is a reason for.
    fn follow(&mut self, cx: &mut Context<Self>) {
        if !self.is_busy() {
            self.ticker = None;
        } else if self.ticker.is_none() {
            self.ticker = ticker(&self.clock, cx, Self::tick);
        }
        cx.notify();
    }

    fn tick(&mut self, seconds: f64, cx: &mut Context<Self>) {
        if let Some(turn) = self.turns.last_mut().filter(|turn| turn.is_streaming()) {
            turn.advance(seconds);
            self.scroll.scroll_to_bottom();
        }
        for step in self.job.advance(seconds) {
            let last = Some(step) == PLAN.last();
            let level = if last { LogLevel::Good } else { LogLevel::Info };
            self.write(step.text, level);
            if let Some(file) = step.file {
                self.file = file.into();
            }
        }
        self.follow(cx);
    }

    fn send(&mut self, cx: &mut Context<Self>) {
        let ask = SharedString::from(self.draft.trim().to_string());
        if ask.is_empty() || self.is_streaming() {
            return;
        }
        self.draft = SharedString::default();
        let turn = Turn::new(ask.clone(), answer(&ask));
        // Without motion the reply appears at once.
        let turn = if cx.reduce_motion() {
            turn.complete()
        } else {
            turn
        };
        self.turns.push(turn);
        self.scroll.scroll_to_bottom();
        self.follow(cx);
    }

    fn approve(&mut self, cx: &mut Context<Self>) {
        if cx.reduce_motion() {
            for step in PLAN {
                self.write(step.text, LogLevel::Info);
            }
            self.job.finish();
        } else {
            self.job.phase = Phase::Working;
        }
        self.follow(cx);
    }

    fn deny(&mut self, cx: &mut Context<Self>) {
        self.job.phase = Phase::Idle;
        self.write("EDIT DENIED", LogLevel::Warn);
        cx.notify();
    }

    fn header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let lamp = if self.is_busy() {
            LampState::Pending
        } else {
            LampState::On
        };
        let word = match self.job.phase {
            Phase::Working => "WORKING",
            _ if self.is_streaming() => "REPLYING",
            Phase::Waiting => "NEEDS YOU",
            Phase::Done | Phase::Idle => "READY",
        };
        let tone = if self.job.phase == Phase::Waiting {
            Tone::Pink
        } else {
            Tone::Green
        };
        let models = [
            DropdownOption::new("large", "LARGE"),
            DropdownOption::new("fast", "FAST"),
        ];
        let model = Dropdown::new("model", "Model", self.model.clone(), models).on_change(
            cx.listener(|agent, model: &SharedString, _, cx| {
                agent.model = model.clone();
                cx.notify();
            }),
        );
        let modes = [
            SelectorOption::new("plan", "PLAN"),
            SelectorOption::new("ask", "ASK"),
            SelectorOption::new("auto", "AUTO"),
        ];
        let mode = Selector::new("mode", "Mode", self.mode.clone(), modes).on_change(cx.listener(
            |agent, mode: &SharedString, _, cx| {
                agent.mode = mode.clone();
                cx.notify();
            },
        ));
        bar()
            .mb(px(8.0))
            .child(
                row()
                    .child(Value::new("JOB-RUNNER"))
                    .child(StateLamp::new(lamp).om(StateLampOm::none()))
                    .child(Label::new(word).tone(tone)),
            )
            .child(row().child(model).child(mode))
    }

    fn tree(&self, width: f32, cx: &mut Context<Self>) -> impl IntoElement {
        Tree::new("files", "Files", files(self.job.done() >= EDITED))
            .width(width)
            .selected(self.file.clone())
            .expanded(self.expanded.clone())
            .on_selected_change(cx.listener(|agent, file: &SharedString, _, cx| {
                agent.file = file.clone();
                cx.notify();
            }))
            .on_expanded_change(cx.listener(|agent, expanded: &Vec<_>, _, cx| {
                agent.expanded.clone_from(expanded);
                cx.notify();
            }))
    }

    fn chat(&self, width: f32, cx: &mut Context<Self>) -> impl IntoElement {
        let last = self.turns.len() - 1;
        let turns = self.turns.iter().enumerate().map(|(index, turn)| {
            let streaming = index == last && turn.is_streaming();
            let ask = Label::new(turn.ask.clone())
                .tone(Tone::Muted)
                .tracking(1.0)
                .wrap(true);
            let you = Label::new("YOU").tone(Tone::Pink);
            let reply = ChatOutput::new(turn.arrived())
                .size(ChatSize::Compact)
                .highlight(ChatHighlight::Ink)
                .width(width)
                .om(ChatOutputOm::new().streaming(streaming))
                .id(("turn", index));
            stack()
                .flex_none()
                .w_full()
                .child(
                    div()
                        .w_full()
                        .flex()
                        .gap(px(8.0))
                        .child(you)
                        .child(div().flex_1().min_w_0().mt(px(-1.0)).child(ask)),
                )
                .child(reply)
        });
        let blue = Theme::of(cx).blue;
        div()
            .id("conversation")
            .role(Role::Region)
            .aria_label("Conversation")
            .track_focus(&self.conversation)
            .track_scroll(&self.scroll)
            .flex()
            .flex_col()
            .gap(px(14.0))
            .w_full()
            .h(px(CONVERSATION))
            .overflow_y_scroll()
            .border(px(1.0))
            .border_color(gpui::transparent_black())
            .focus_visible(|style| style.border_color(blue))
            .on_key_down(cx.listener(|agent, event: &KeyDownEvent, _, cx| {
                let step = match event.keystroke.key.as_str() {
                    "up" => px(LINE),
                    "down" => px(-LINE),
                    _ => return,
                };
                let end = -agent.scroll.max_offset().y;
                let y = (agent.scroll.offset().y + step).clamp(end, px(0.0));
                agent.scroll.set_offset(point(px(0.0), y));
                cx.stop_propagation();
                cx.notify();
            }))
            .children(turns)
    }

    fn session(&self, width: f32, cx: &mut Context<Self>) -> gpui::Div {
        let done = self.job.done();
        let view = if self.view == "chat" {
            self.chat(width, cx).into_any_element()
        } else {
            let steps = PLAN.iter().enumerate().map(|(index, step)| {
                OptionRow::new(step.text, step.text, index < done).disabled(true)
            });
            stack().children(steps).into_any_element()
        };
        let left = (PLAN.len() - done) as u32;
        let tabs = [
            TabItem::new("chat", "CHAT"),
            TabItem::new("plan", "PLAN").count(left),
        ];
        let tabs = Tabs::new("session", "Session", self.view.clone(), tabs)
            .on_change(cx.listener(|agent, view: &SharedString, _, cx| {
                agent.view = view.clone();
                cx.notify();
            }))
            .child(div().w(px(width)).child(view));
        let empty = self.draft.trim().is_empty();
        let message = TextInput::new("message", "Message", self.draft.clone())
            .placeholder("ASK FOR A CHANGE")
            .on_change(cx.listener(|agent, draft: &SharedString, _, cx| {
                agent.draft = draft.clone();
                cx.notify();
            }))
            .on_submit(cx.listener(|agent, _: &SharedString, _, cx| agent.send(cx)));
        let send = Button::new("send", "SEND")
            .disabled(empty || self.is_streaming())
            .on_click(cx.listener(|agent, _, _, cx| agent.send(cx)));
        div()
            .child(tabs)
            .children(self.alert(width, cx))
            .child(row().child(message).child(send))
    }

    /// Ask for permission, or say how it went.
    fn alert(&self, width: f32, cx: &mut Context<Self>) -> Option<AnyElement> {
        let alert = match self.job.phase {
            Phase::Waiting => {
                let allow = Button::new("allow", "ALLOW")
                    .on_click(cx.listener(|agent, _, _, cx| agent.approve(cx)));
                let deny = Button::new("deny", "DENY")
                    .on_click(cx.listener(|agent, _, _, cx| agent.deny(cx)));
                Alert::new("permission", "EDIT RETRY.TS AND RUN THE TESTS?")
                    .level(LogLevel::Warn)
                    .message("4 steps, 1 file changed.")
                    .action(div().flex().child(allow).child(deny))
            }
            Phase::Done => Alert::new("result", "42 TESTS PASSED")
                .level(LogLevel::Good)
                .message("retry.ts now backs off with jitter.")
                .on_dismiss(cx.listener(|agent, _, _, cx| {
                    agent.job.phase = Phase::Idle;
                    cx.notify();
                })),
            Phase::Working | Phase::Idle => return None,
        };
        Some(alert.width(width).into_any_element())
    }

    fn budget(&self) -> gpui::Div {
        let done = self.job.done();
        let context = (38 + self.turns.len() * 6 + done * 4).min(100);
        let used = Meter::new(context as f64)
            .fill(MeterFill::Segmented)
            .length(190.0)
            .om(MeterOm::new().scale(false).threshold(90.0))
            .id("context")
            .aria_label("Context used");
        let status = Status::new([
            StatusItem::new("TURNS", self.turns.len()),
            StatusItem::new("TOOL CALLS", self.entries.len()),
            StatusItem::new("FILES", usize::from(done >= EDITED)),
        ]);
        div()
            .child(Label::new(format!("CONTEXT {context}%")).tone(Tone::Muted))
            .child(used)
            .child(status.treatment(Treatment::Accent))
    }

    fn content(&self, width: f32, cx: &mut Context<Self>) -> Div {
        let wide = width >= WIDE;
        let (left, middle, right) = if wide {
            (210.0, width - 210.0 - 230.0 - 2.0 * GAP, 230.0)
        } else {
            (width, width, width)
        };
        let activity = Log::new("activity", "Activity", self.entries.clone())
            .lines(9)
            .width(right - FRAME)
            .om(LogOm::new().source(false));
        div().child(self.header(cx)).child(
            panels(wide)
                .child(panel(
                    "FILES",
                    left,
                    div().child(self.tree(left - FRAME, cx)),
                ))
                .child(panel("SESSION", middle, self.session(middle - FRAME, cx)))
                .child(
                    stack()
                        .child(panel("BUDGET", right, self.budget()))
                        .child(panel("ACTIVITY", right, div().child(activity))),
                ),
        )
    }
}

impl Render for Agent {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        screen("Agent workspace", cx, |agent, width, _, cx| {
            agent.content(width, cx)
        })
    }
}
