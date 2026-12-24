//! What the templates do, and that they work from the keyboard and for assistive technology.

use gpui::{
    AnyView, AppContext, Context, IntoElement, ParentElement, Render, Styled, TestAppContext,
    VisualTestContext, Window, div, px, size,
};
use totemui::Tone;

use super::highlight::highlight;
use super::{Page, Template};
use crate::shared::Shared;
use crate::views::bench::Page as _;

mod logic;
mod sound;

struct Stage(AnyView);

impl Render for Stage {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.0.clone())
    }
}

/// Open the templates in a window of this size, as the gallery does for a route.
fn open<'a>(
    path: &str,
    width: f32,
    height: f32,
    cx: &'a mut TestAppContext,
) -> &'a mut VisualTestContext {
    let page = Page::parse(path).unwrap();
    cx.update(crate::prepare);
    let shared = cx.new(|cx| Shared::new(cx));
    let (_, cx) = cx.add_window_view(|_, cx| Stage(page.build(&shared, cx)));
    cx.simulate_resize(size(px(width), px(height)));
    cx.update(|window, _| window.activate_window());
    cx.simulate_accessibility_activation();
    cx.run_until_parked();
    cx
}

/// Open a template with all of it in view.
fn whole<'a>(path: &str, cx: &'a mut TestAppContext) -> &'a mut VisualTestContext {
    open(path, 896.0, 2400.0, cx)
}

/// Someone who asked for less motion. Nothing moves on its own.
fn still(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
}

/// Whether anything on screen holds this text.
fn says(cx: &mut VisualTestContext, text: &str) -> bool {
    cx.nodes().iter().any(|node| {
        ["label", "value", "description"]
            .iter()
            .any(|key| node[*key].as_str().is_some_and(|said| said.contains(text)))
    })
}

/// Let time pass in steps no longer than a frame, as it does in a window.
fn pass(cx: &mut VisualTestContext, ms: u64) {
    for _ in 0..ms.div_ceil(20) {
        cx.wait(20);
    }
}

#[test]
fn a_path_names_a_template_and_its_source() {
    let page = |template, source| Some(Page { template, source });
    assert_eq!(
        Page::parse("template/launch"),
        page(Template::Launch, false)
    );
    assert_eq!(
        Page::parse("template/synth/source"),
        page(Template::Synth, true)
    );
    assert_eq!(Page::parse("template/other"), None);
    assert_eq!(Page::parse("monitor"), None);
}

#[test]
fn source_lists_every_file_of_a_template() {
    for (template, count) in Template::ALL.into_iter().zip([2, 4, 2, 2]) {
        let files = template.files();
        assert_eq!(files.len(), count);
        assert!(files.iter().all(|(_, code)| code.starts_with("//!")));
    }
}

/// Templates are copied into other apps, where nothing of the gallery is around.
#[test]
fn templates_only_use_their_own_files() {
    for (name, code) in Template::ALL.into_iter().flat_map(Template::files) {
        for foreign in ["crate::", "gallery", "super::super::super"] {
            assert!(!code.contains(foreign), "{name} has {foreign}");
        }
    }
}

#[test]
fn highlighting_keeps_the_text_and_colors_it() {
    for (name, code) in Template::ALL.into_iter().flat_map(Template::files) {
        let lines = highlight(code).into_iter().map(|line| {
            let line: String = line.into_iter().map(|(text, _)| text).collect();
            line
        });
        assert_eq!(lines.collect::<Vec<_>>().join("\n"), code, "{name}");
    }
    let colored = |code: &str| highlight(code).remove(0);
    let part = |text: &str, tone| (text.to_string(), tone);
    assert_eq!(
        colored("let a: Vec<'a> = 0..1.5; // x"),
        [
            part("let", Tone::Pink),
            part(" a", Tone::Paper),
            part(":", Tone::Muted),
            part(" ", Tone::Paper),
            part("Vec", Tone::Blue),
            part("<'", Tone::Muted),
            part("a", Tone::Paper),
            part(">", Tone::Muted),
            part(" ", Tone::Paper),
            part("=", Tone::Muted),
            part(" ", Tone::Paper),
            part("0", Tone::Red),
            part("..", Tone::Muted),
            part("1.5", Tone::Red),
            part(";", Tone::Muted),
            part(" ", Tone::Paper),
            part("// x", Tone::Muted),
        ]
    );
    assert_eq!(colored(r#""a \" b""#), [part(r#""a \" b""#, Tone::Green)]);
    assert_eq!(colored(r"'\''"), [part(r"'\''", Tone::Green)]);
    assert_eq!(highlight("\"a\nb\"").len(), 2);
}

#[gpui::test]
fn tabs_switch_the_template_and_its_source(cx: &mut TestAppContext) {
    still(cx);
    let cx = whole("template/monitor", cx);
    assert!(cx.has("Service monitor"));
    cx.using("MONITOR", "left");
    assert!(cx.has("Launch control"));
    assert!(!cx.has("Service monitor"));
    assert_eq!(cx.focused().as_deref(), Some("LAUNCH"));

    cx.using("PREVIEW", "right");
    assert!(!cx.has("Launch control"));
    assert_eq!(cx.aria("launch.rs")["selected"], true);
    cx.using("launch.rs", "right");
    assert_eq!(cx.aria("layout.rs")["selected"], true);
    cx.using("COPY", "enter");
    let copied = cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(copied.as_deref(), Some(include_str!("../layout.rs")));
    assert!(cx.has("COPIED"));
    cx.wait(2100);
    assert!(cx.has("COPY"));

    // The source stays open for the next template.
    cx.using("LAUNCH", "left");
    assert!(cx.has("agent.rs"));
}

#[gpui::test]
fn every_template_and_source_draws_at_any_width(cx: &mut TestAppContext) {
    still(cx);
    for template in ["monitor", "synth", "agent", "launch"] {
        for source in ["", "/source"] {
            let path = format!("template/{template}{source}");
            let cx = open(&path, 1120.0, 900.0, cx);
            for width in [390.0, 320.0, 1.0] {
                cx.simulate_resize(size(px(width), px(900.0)));
                cx.run_until_parked();
            }
        }
    }
}

#[gpui::test]
fn the_monitor_runs_commands_and_restarts(cx: &mut TestAppContext) {
    still(cx);
    let cx = whole("template/monitor", cx);
    // Nothing has focus, so the shortcut belongs to the monitor.
    cx.keys(if cfg!(target_os = "macos") {
        "cmd-k"
    } else {
        "ctrl-k"
    });
    assert_eq!(cx.focused().as_deref(), Some("Commands"));
    cx.keys("c a c h e enter");
    assert!(!cx.has("Commands"));
    assert_eq!(cx.aria("CACHE")["selected"], true);

    cx.using("RESTART", "enter");
    assert!(cx.has("RESTART CACHE"));
    cx.using("RESTART", "enter");
    assert!(!cx.has("RESTART CACHE"));
    assert!(says(cx, "RESTARTING"));
}

#[gpui::test]
fn the_monitor_shares_a_cursor_and_saves_a_rule(cx: &mut TestAppContext) {
    still(cx);
    let cx = whole("template/monitor", cx);
    cx.using("Load", "home");
    assert_eq!(cx.aria("Latency")["numeric_value"], 0.0);
    cx.using("OVERVIEW", "end");
    cx.using("SAVE RULE", "enter");
    assert!(says(cx, "LOAD ABOVE 85% FOR 5 MIN ON"));
}

#[gpui::test]
fn the_monitor_pauses(cx: &mut TestAppContext) {
    let cx = whole("template/monitor", cx);
    let before = cx.nodes();
    pass(cx, 1200);
    assert_ne!(cx.nodes(), before);
    cx.keys("p");
    assert!(cx.has("RESUME"));
    let paused = cx.nodes();
    pass(cx, 1200);
    assert_eq!(cx.nodes(), paused);
}

#[gpui::test]
fn the_monitors_map_and_table_share_a_country(cx: &mut TestAppContext) {
    still(cx);
    let cx = whole("template/monitor", cx);
    cx.using("OVERVIEW", "right");
    assert_eq!(cx.aria("Edge locations region")["value"], "Brazil");
    cx.using("Edge locations region", "end");
    assert_eq!(cx.aria("Edge locations region")["value"], "Japan");
    assert_eq!(cx.aria("Select JPN")["toggled"], "True");
}

fn output(cx: &mut VisualTestContext) -> f64 {
    cx.aria("Output")["numeric_value"].as_f64().unwrap()
}

#[gpui::test]
fn the_synth_plays_from_the_keyboard(cx: &mut TestAppContext) {
    let cx = whole("template/synth", cx);
    assert_eq!(output(cx), 0.0);
    // It has focus from the start. The key goes down, and stays down.
    cx.simulate_keystrokes("a");
    assert_eq!(cx.aria("C4")["toggled"], "True");
    pass(cx, 200);
    assert!(output(cx) > 5.0);
    cx.keys("a");
    assert_eq!(cx.aria("C4")["toggled"], "False");
    pass(cx, 2000);
    assert!(output(cx) < 1.0);
}

#[gpui::test]
fn the_synth_lets_go_of_keys_it_cannot_hear(cx: &mut TestAppContext) {
    let cx = whole("template/synth", cx);
    cx.simulate_keystrokes("a");
    // Focus leaves, so the key will come up elsewhere.
    cx.using("SYNTH", "escape");
    assert_eq!(cx.aria("C4")["toggled"], "False");
    pass(cx, 2000);
    assert!(output(cx) < 1.0);
}

#[gpui::test]
fn the_synth_plays_its_sequence(cx: &mut TestAppContext) {
    let cx = whole("template/synth", cx);
    cx.using("Play", "enter");
    pass(cx, 400);
    assert!(output(cx) > 5.0);
    cx.using("Stop", "enter");
    pass(cx, 2500);
    assert!(output(cx) < 1.0);
}

#[gpui::test]
fn the_agent_works_once_it_may_and_answers(cx: &mut TestAppContext) {
    still(cx);
    let cx = whole("template/agent", cx);
    cx.using("ALLOW", "enter");
    assert!(says(cx, "42 TESTS PASSED"));
    cx.using("Message", "h i enter");
    assert!(says(cx, "This page has no model behind it"));
}

#[gpui::test]
fn the_agent_takes_its_time(cx: &mut TestAppContext) {
    let cx = whole("template/agent", cx);
    cx.using("ALLOW", "enter");
    pass(cx, 1500);
    assert!(says(cx, "READ RETRY.TS"));
    assert!(!says(cx, "42 TESTS PASSED"));
    pass(cx, 4500);
    assert!(says(cx, "42 TESTS PASSED"));
    cx.using("Message", "h i enter");
    pass(cx, 100);
    assert!(!says(cx, "This page has no model behind it"));
    pass(cx, 3000);
    assert!(says(cx, "This page has no model behind it"));
}

#[gpui::test]
fn the_agent_takes_no_for_an_answer(cx: &mut TestAppContext) {
    let cx = whole("template/agent", cx);
    cx.using("DENY", "enter");
    assert!(says(cx, "EDIT DENIED"));
    assert!(!cx.has("ALLOW"));
}

#[gpui::test]
fn the_launch_counts_holds_and_aborts(cx: &mut TestAppContext) {
    let cx = whole("template/launch", cx);
    // A disabled button is not a stop for Tab.
    for _ in 0..40 {
        cx.keys("tab");
        assert_ne!(cx.focused().as_deref(), Some("RESUME COUNT"));
    }
    cx.using("ALL GO", "enter");
    cx.using("RESUME COUNT", "enter");
    pass(cx, 1600);
    assert!(says(cx, "INTERNAL POWER"));
    cx.using("WEATHER", "space");
    assert!(says(cx, "WAITING ON WEATHER"));
    cx.using("ABORT", "enter");
    cx.using("ABORT", "enter");
    assert!(says(cx, "Recycle to start a new count."));
}
