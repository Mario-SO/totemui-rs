use gpui::{TestAppContext, VisualTestContext};
use totemui::{Tree, TreeNode};

use crate::support::{Hands, Log, mount};

fn nodes() -> [TreeNode; 3] {
    [
        TreeNode::new("src", "SRC").children([
            TreeNode::new("lib", "LIB").children([TreeNode::new("core", "CORE").note(4)]),
            TreeNode::new("app", "APP"),
        ]),
        TreeNode::new("docs", "DOCS").children([]),
        TreeNode::new("readme", "README"),
    ]
}

fn shown(cx: &mut VisualTestContext) -> Vec<&'static str> {
    let all = ["SRC", "LIB", "CORE", "APP", "DOCS", "README"];
    all.into_iter().filter(|label| cx.has(label)).collect()
}

#[gpui::test]
fn walks_in_and_out_and_by_letter(cx: &mut TestAppContext) {
    let files = Log::new();
    let log = files.clone();
    let cx = mount(cx, move |_, _| {
        Tree::new("files", "Files", nodes()).on_selected_change(log.listener())
    });
    assert_eq!(cx.aria("Files")["role"], "Tree");
    assert_eq!(shown(cx), ["SRC", "DOCS", "README"]);
    cx.keys("tab right");
    assert_eq!(shown(cx), ["SRC", "LIB", "APP", "DOCS", "README"]);
    assert_eq!(cx.focused().as_deref(), Some("SRC"));
    cx.keys("right right right");
    assert_eq!(cx.focused().as_deref(), Some("CORE"));
    let core = cx.aria("CORE");
    assert_eq!(core["role"], "TreeItem");
    assert_eq!(core["level"], 3);
    assert_eq!(cx.aria("DOCS")["expanded"], false);
    cx.keys("left");
    assert_eq!(cx.focused().as_deref(), Some("LIB"));
    cx.keys("r");
    assert_eq!(cx.focused().as_deref(), Some("README"));
    cx.keys("down enter");
    assert_eq!(files.take(), ["readme"]);
    // An empty branch opens too, and there is nothing to go into.
    cx.keys("up right right");
    assert_eq!(cx.focused().as_deref(), Some("DOCS"));
    assert_eq!(cx.aria("DOCS")["expanded"], true);
    cx.keys("home left end");
    assert_eq!(shown(cx), ["SRC", "DOCS", "README"]);
    assert_eq!(cx.focused().as_deref(), Some("README"));
    // Focus comes back to the row that had it, and to none beside it.
    cx.keys("tab");
    assert_eq!(cx.focused().as_deref(), Some("README"));
}

#[gpui::test]
fn a_click_picks_and_opens(cx: &mut TestAppContext) {
    let changes = Log::new();
    let log = changes.clone();
    let cx = mount(cx, move |_, _| {
        Tree::new("files", "Files", nodes())
            .selected("app")
            .expanded(["src"])
            .on_expanded_change(log.listener())
    });
    assert_eq!(cx.aria("APP")["selected"], true);
    cx.click(30.0, 8.0);
    assert_eq!(cx.aria("SRC")["selected"], true);
    cx.click(30.0, 17.0 + 8.0);
    // The caller keeps the branches as they are.
    let open: Vec<Vec<gpui::SharedString>> = vec![vec![], vec!["src".into(), "lib".into()]];
    assert_eq!(changes.take(), open);
    assert_eq!(shown(cx), ["SRC", "LIB", "APP", "DOCS", "README"]);
}

#[gpui::test]
fn disabled_it_ignores_everything(cx: &mut TestAppContext) {
    let cx = mount(cx, |_, _| {
        Tree::new("files", "Files", nodes()).disabled(true)
    });
    cx.keys("tab right");
    cx.click(30.0, 8.0);
    assert_eq!(cx.focused(), None);
    assert_eq!(cx.aria("SRC")["selected"], false);
    assert_eq!(shown(cx), ["SRC", "DOCS", "README"]);
}
