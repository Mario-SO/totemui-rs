use gpui::{TestAppContext, VisualTestContext};
use serde_json::Value as Json;

use crate::views::View;
use crate::views::bench::{Page, open};

fn number(cx: &mut VisualTestContext, name: &str) -> f64 {
    cx.aria(name)["numeric_value"].as_f64().unwrap()
}

#[gpui::test]
fn the_fader_and_the_encoder_share_a_gain(cx: &mut TestAppContext) {
    let (cx, _) = open(View::Recipes, cx);
    cx.using("Channel gain", "right");
    assert_eq!(number(cx, "Channel gain"), 71.0);
    assert_eq!(number(cx, "Gain encoder"), 71.0);
    cx.using("Gain encoder", "home");
    assert_eq!(number(cx, "Channel gain"), 0.0);
}

#[gpui::test]
fn the_output_fader_drives_the_meter(cx: &mut TestAppContext) {
    let (cx, _) = open(View::Recipes, cx);
    assert_eq!(number(cx, "Channel output"), 50.0);
    cx.using("OUTPUT", "end");
    assert_eq!(number(cx, "Channel output"), 100.0);
}

#[gpui::test]
fn the_stepper_spends_the_budget(cx: &mut TestAppContext) {
    let (cx, _) = open(View::Recipes, cx);
    let used = |cx: &mut VisualTestContext| -> Vec<Json> {
        let nodes = cx.nodes().into_iter();
        let meters = nodes.filter(|node| node["label"] == "Budget used");
        meters.map(|node| node["numeric_value"].clone()).collect()
    };
    assert_eq!(used(cx), [70.0, 90.0]);
    cx.using("Increase Tokens", "space");
    assert_eq!(used(cx), [80.0, 90.0]);
}

#[gpui::test]
fn the_sample_plays_around_its_loop(cx: &mut TestAppContext) {
    let (cx, _) = open(View::Recipes, cx);
    cx.using("Forward", "space");
    assert_eq!(number(cx, "SEEK"), 25.0);
    cx.using("Play", "space");
    cx.wait(5_000);
    let position = number(cx, "SEEK");
    assert!((29.9..30.1).contains(&position), "{position}");
    cx.wait(8_000);
    let position = number(cx, "SEEK");
    assert!((13.9..14.1).contains(&position), "{position}");

    // Without the loop it stops at the end.
    cx.using("LOOP", "space");
    cx.wait(60_000);
    assert_eq!(number(cx, "SEEK"), 60.0);
    assert!(cx.has("Play"));
    cx.using("Stop", "space");
    assert_eq!(number(cx, "SEEK"), 0.0);
}

#[gpui::test]
fn a_message_waits_until_it_is_applied(cx: &mut TestAppContext) {
    let (cx, _) = open(View::Recipes, cx);
    // The answer ends with this, once all of it is there.
    let answered = |cx: &mut VisualTestContext| {
        let nodes = cx.nodes();
        let labels = nodes.iter().filter_map(|node| node["label"].as_str());
        labels
            .into_iter()
            .any(|label| label.contains("200\u{a0}Hz"))
    };
    assert!(answered(cx));
    cx.using("SEND", "space");
    assert!(cx.has("APPLY") && !cx.has("SEND"));
    cx.using("Message", "a enter");
    assert!(cx.has("APPLY"), "a second message has to wait");
    cx.wait(2_000);
    cx.using("APPLY", "space");
    assert!(cx.has("SEND"));
    assert!(!answered(cx));
    cx.wait(3_000);
    assert!(answered(cx));
}

#[gpui::test]
fn an_empty_message_is_not_sent(cx: &mut TestAppContext) {
    let (cx, _) = open(View::Recipes, cx);
    cx.using("Message", "end");
    for _ in 0.."Use shorter steps.".len() {
        cx.keys("backspace");
    }
    cx.keys("enter");
    assert!(cx.has("SEND"));
    cx.keys("a enter");
    assert!(cx.has("APPLY"));
}

#[gpui::test]
fn large_text_takes_the_whole_row(cx: &mut TestAppContext) {
    let (cx, _) = open(View::Recipes, cx);
    cx.using("LG Large text", "space");
    assert_eq!(cx.aria("SM Large text")["toggled"], "True");
}

#[gpui::test]
fn every_switch_and_choice_redraws(cx: &mut TestAppContext) {
    let (cx, _) = open(View::Recipes, cx);
    for name in ["SPARSE", "GRID", "SOLID", "CONTENT", "THIRD", "MONITOR"] {
        let before = cx.aria(name)["toggled"].clone();
        cx.using(name, "space");
        assert_ne!(cx.aria(name)["toggled"], before, "{name}");
    }
    cx.using("MOVEMENT TRAIL", "space");
    cx.using("XY", "right");
    assert_eq!(cx.focused().as_deref(), Some("POLAR"));
    cx.using("BOTH", "left");
    assert_eq!(cx.focused().as_deref(), Some("PAIR"));
}
