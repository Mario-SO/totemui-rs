use std::cell::Cell;
use std::rc::Rc;

use gpui::TestAppContext;
use totemui::{Playback, Transport, TransportCommand};

use crate::support::{Hands, Log, mount};

#[gpui::test]
fn asks_and_leaves_the_rest_to_the_caller(cx: &mut TestAppContext) {
    let playback = Rc::new(Cell::new(Playback::Paused));
    let commands = Log::new();
    let (now, log) = (playback.clone(), commands.clone());
    let cx = mount(cx, move |_, _| {
        Transport::new("song", "Song", now.get(), 24, 60).on_command(log.listener())
    });
    assert_eq!(cx.aria("Song")["role"], "Group");
    let mut names = Vec::new();
    for _ in 0..4 {
        cx.keys("tab enter");
        names.push(cx.focused().unwrap());
    }
    assert_eq!(names, ["Back", "Play", "Stop", "Forward"]);
    use TransportCommand::{Back, Forward, Pause, Play, Stop};
    assert_eq!(commands.take(), [Back, Play, Stop, Forward]);
    playback.set(Playback::Playing);
    cx.update(|window, _| window.refresh());
    assert_eq!(cx.aria("Pause")["role"], "Button");
    cx.keys("shift-tab shift-tab space");
    assert_eq!(commands.take(), [Pause]);
}

#[gpui::test]
fn disabled_it_ignores_everything(cx: &mut TestAppContext) {
    let commands = Log::new();
    let log = commands.clone();
    let cx = mount(cx, move |_, _| {
        Transport::new("song", "Song", Playback::Stopped, 0, 0)
            .disabled(true)
            .on_command(log.listener())
    });
    cx.keys("tab space");
    for x in [15.0, 60.0, 80.0, 110.0] {
        cx.click(x, 14.0);
    }
    assert!(commands.take().is_empty());
    assert_eq!(cx.focused(), None);
}
