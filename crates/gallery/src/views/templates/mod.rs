//! Complete screens to start an app from, each in a file that only needs GPUI, TOTEMui and
//! `layout.rs`. The gallery shows them, and their source.

use gpui::{
    AnyView, App, AppContext, Context, Div, Entity, IntoElement, ParentElement, Render,
    SharedString, Styled, Window, div, prelude::FluentBuilder, px,
};
use totemui::{Clock, Label, LabelOm, Selector, SelectorOption, TabItem, Tabs, Tone};

use self::source::{File, Source};
use crate::shared::Shared;

mod agent;
mod highlight;
mod launch;
mod layout;
mod monitor;
mod source;
mod synth;
#[cfg(test)]
mod tests;

/// One of the screens.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Template {
    #[default]
    Monitor,
    Synth,
    Agent,
    Launch,
}

const LAYOUT: File = ("layout.rs", include_str!("layout.rs"));

impl Template {
    const ALL: [Self; 4] = [Self::Monitor, Self::Synth, Self::Agent, Self::Launch];

    fn id(self) -> &'static str {
        match self {
            Self::Monitor => "monitor",
            Self::Synth => "synth",
            Self::Agent => "agent",
            Self::Launch => "launch",
        }
    }

    fn find(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|template| template.id() == id)
    }

    fn about(self) -> &'static str {
        match self {
            Self::Monitor => {
                "Watch services, compare their history and act on one that misbehaves. Try ⌘K or \
                 Ctrl K."
            }
            Self::Synth => {
                "A playable synth with real sound. Use the mouse, the A to K keys or the sequencer."
            }
            Self::Agent => {
                "Talk to a coding agent, follow each step and approve the risky one. The replies \
                 are scripted."
            }
            Self::Launch => "Poll the stations, run the count and follow the flight.",
        }
    }

    /// The files to copy.
    fn files(self) -> Vec<File> {
        match self {
            Self::Monitor => vec![("monitor.rs", include_str!("monitor.rs")), LAYOUT],
            Self::Synth => vec![
                ("synth/mod.rs", include_str!("synth/mod.rs")),
                ("synth/dsp.rs", include_str!("synth/dsp.rs")),
                ("synth/audio.rs", include_str!("synth/audio.rs")),
                LAYOUT,
            ],
            Self::Agent => vec![("agent.rs", include_str!("agent.rs")), LAYOUT],
            Self::Launch => vec![("launch.rs", include_str!("launch.rs")), LAYOUT],
        }
    }

    fn build(self, clock: &Clock, window: &mut Window, cx: &mut Context<Templates>) -> AnyView {
        match self {
            Self::Monitor => cx.new(|cx| monitor::Monitor::new(clock, cx)).into(),
            Self::Synth => {
                let synth = cx.new(|cx| synth::Synth::new(clock, window, cx));
                // Its keys play at once, unless something else has focus.
                let player = synth.clone();
                window.defer(cx, move |window, cx| {
                    if window.focused(cx).is_none() {
                        player.update(cx, |synth, cx| synth.focus(window, cx));
                    }
                });
                synth.into()
            }
            Self::Agent => cx.new(|cx| agent::Agent::new(clock, cx)).into(),
            Self::Launch => cx.new(|_| launch::Launch::new(clock)).into(),
        }
    }
}

/// A template, or the source of one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Page {
    template: Template,
    source: bool,
}

impl Page {
    /// Read `template/synth`, or `template/synth/source`.
    pub fn parse(path: &str) -> Option<Self> {
        let path = path.strip_prefix("template/")?;
        let (id, source) = match path.strip_suffix("/source") {
            Some(id) => (id, true),
            None => (path, false),
        };
        let template = Template::find(id)?;
        Some(Self { template, source })
    }

    pub fn build(self, shared: &Entity<Shared>, cx: &mut App) -> AnyView {
        let clock = shared.read(cx).clock.clone();
        cx.new(|_| Templates::new(self, clock)).into()
    }
}

pub struct Templates {
    clock: Clock,
    page: Page,
    /// The template at work, or its source. Made when it is first drawn.
    stage: Option<AnyView>,
}

impl Templates {
    fn new(page: Page, clock: Clock) -> Self {
        Self {
            clock,
            page,
            stage: None,
        }
    }

    fn open(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        // The shortcuts of a template work once focus is off the tab. Someone at the keyboard
        // still needs it there, to go on to the next one.
        if !window.last_input_was_keyboard() {
            window.blur(cx);
        }
        self.page = page;
        self.stage = None;
        cx.notify();
    }

    fn stage(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyView {
        if let Some(stage) = &self.stage {
            return stage.clone();
        }
        let Page { template, source } = self.page;
        let stage = if source {
            cx.new(|cx| Source::new(template.files(), cx)).into()
        } else {
            template.build(&self.clock, window, cx)
        };
        self.stage = Some(stage.clone());
        stage
    }

    /// What the template is about, and the choice between it and its source.
    fn about(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let views = [
            SelectorOption::new("preview", "PREVIEW"),
            SelectorOption::new("source", "SOURCE"),
        ];
        let view = if self.page.source {
            "source"
        } else {
            "preview"
        };
        let view = Selector::new("view", "View", view, views).on_change(cx.listener(
            |templates, view: &SharedString, window, cx| {
                let source = view.as_ref() == "source";
                let page = Page {
                    source,
                    ..templates.page
                };
                templates.open(page, window, cx);
            },
        ));
        // Tabs are as wide as their view, and this one should reach across the page.
        div()
            .w(px(2000.0))
            .max_w_full()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(16.0))
            .mt(px(4.0))
            .child(prose(self.page.template.about()))
            .child(view)
    }
}

/// Muted text, no wider than is comfortable to read.
fn prose(text: &'static str) -> Div {
    let text = Label::new(text).tone(Tone::Muted).tracking(1.0).wrap(true);
    div().flex_1().min_w_0().max_w(px(546.0)).child(text)
}

impl Render for Templates {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Page { template, source } = self.page;
        let tabs =
            Template::ALL.map(|template| TabItem::new(template.id(), template.id().to_uppercase()));
        let picker = Tabs::new("picker", "Templates", template.id(), tabs)
            .on_change(cx.listener(|templates, id: &SharedString, window, cx| {
                let template = Template::find(id).expect("every tab is a template");
                let source = templates.page.source;
                templates.open(Page { template, source }, window, cx);
            }))
            .child(self.about(cx));
        let title = Label::new("TEMPLATES").tone(Tone::Green);
        let intro = "Complete screens to start from. Each one is a single file that imports only \
                     gpui and totemui, plus one small shared file. The synth adds two for its sound.";
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(title.om(LabelOm::new().rule(true)))
            .child(div().flex().mt(px(8.0)).mb(px(16.0)).child(prose(intro)))
            .child(picker)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .when(source, |stage| stage.mt(px(8.0)))
                    .when(!source, |stage| stage.mt(px(14.0)))
                    .child(self.stage(window, cx)),
            )
    }
}
