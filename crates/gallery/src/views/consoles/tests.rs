use gpui::{TestAppContext, VisualTestContext};

use crate::app::Route;
use crate::views::View;
use crate::views::bench::{Page, launch, number};

const HEIGHT: f32 = 2100.0;

#[gpui::test]
fn the_receiver_follows_its_controls(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let cx = launch(Route::View(View::Consoles), HEIGHT, cx);
    let strength = number(cx, "RSSI meter");
    cx.using("GAIN", "home");
    assert!(number(cx, "RSSI meter") < strength);

    cx.using("FREQ / FILTER", "4 3 5 . 0 5 enter");
    assert!(cx.has("435.050"));
    cx.using("FREQ / FILTER", "s s b enter");
    assert_eq!(cx.aria("SSB")["toggled"], "True");

    cx.using("LOCK", "space");
    let coarse = cx.aria("COARSE");
    assert!(coarse["on_action"].is_null(), "{coarse}");
    cx.using("CAPTURE", "space");
    assert!(cx.has("held") && !cx.has("live"));
    // The shortcut works from anywhere in the console, and from nowhere else.
    cx.keys("q");
    assert!(cx.has("live"));
    cx.using("ISSUE", "q");
    assert!(cx.has("live"));
}

#[gpui::test]
fn the_sector_clears_the_selected_aircraft(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let cx = launch(Route::View(View::Consoles), HEIGHT, cx);
    cx.using("Select KR07", "space");
    assert_eq!(cx.aria("Select KR07 strip")["toggled"], "True");
    cx.using("ISSUE", "space");
    let sent = cx.nodes().into_iter().any(|node| {
        let label = node["label"].as_str();
        label.is_some_and(|label| label.contains("KR07 CLB FL320"))
    });
    assert!(sent);
    cx.using("Sector cursor E", "end");
    assert_eq!(number(cx, "Sector cursor E"), 64.0);
    assert!(!cx.has("LOCK 64 / -12") && cx.has("FREE"));
    cx.using("VECTOR", "space");
    assert!(!cx.has("FREE"));
    cx.keys("a");
    assert_eq!(cx.aria("Select VL22")["toggled"], "True");
}

#[gpui::test]
fn the_sequencer_writes_and_steps(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let cx = launch(Route::View(View::Consoles), HEIGHT, cx);
    // The arrows lead around the grid.
    cx.using("KICK step 1", "down down down right space");
    assert_eq!(cx.aria("BASS step 2")["toggled"], "True");
    cx.using("BYPASS", "space");
    assert_eq!(cx.aria("VCF")["value"], "BYP");
    cx.using("REC", "space");
    assert_eq!(cx.aria("KICK step 1")["toggled"], "True");
    cx.keys("z");
    assert_eq!(cx.aria("KICK step 1")["toggled"], "False");
    cx.using("Pause", "space");
    assert!(cx.has("Play"));
    for step in ["05/16", "09/16"] {
        cx.using("Forward", "space");
        assert_eq!(cx.aria("STEP")["value"], step);
    }
}

#[gpui::test]
fn every_console_moves_only_on_screen(cx: &mut TestAppContext) {
    let cx = launch(Route::View(View::Consoles), 640.0, cx);
    let state = |cx: &mut VisualTestContext| {
        cx.wait(3_000);
        let mut nodes = cx.nodes().into_iter();
        let is_sector = |label: &str| label.starts_with("scope, ");
        let sector = nodes.find(|node| node["label"].as_str().is_some_and(is_sector));
        (sector.unwrap(), number(cx, "Pattern position"))
    };
    let seen = cx.nodes().len();
    let first = state(cx);
    assert_eq!(first, state(cx), "the lower consoles wait");
    assert!(cx.nodes().len() > seen, "the receiver logs what it hears");

    let cx = launch(Route::View(View::Consoles), HEIGHT, cx);
    let first = state(cx);
    let second = state(cx);
    assert_ne!(first.0, second.0);
    assert_ne!(first.1, second.1);
}
