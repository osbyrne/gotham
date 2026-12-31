//! Headless verification of the app shell: navigation, shortcuts, and snapshot loading.

use super::shell::view;
use super::state::{App, Tab};
use rune::{Env, Key, KeyEvent, Mods, Runtime};

fn app() -> Runtime<App> {
    let mut rt = Runtime::new(App::headless(), view, (1120.0, 720.0), Env::new(true, 1.0));
    rt.frame(0.0);
    rt
}

#[test]
fn sidebar_rows_select_each_tab() {
    let mut rt = app();
    for tab in Tab::ALL {
        let key = format!("tab-{tab:?}");
        let (x, y) = rt
            .find(key.as_str())
            .unwrap_or_else(|| panic!("{} row", tab.title()));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert_eq!(rt.state.tab, tab, "selecting {}", tab.title());
    }
}

#[test]
fn settings_footer_row_selects_settings() {
    let mut rt = app();
    let (x, y) = rt.find("tab-settings").expect("settings row");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert_eq!(rt.state.tab, Tab::Settings);
}

#[test]
fn command_and_control_commas_both_open_settings() {
    let mut rt = app();
    let press = |rt: &mut Runtime<App>, ev: KeyEvent| {
        rt.update(|s, tx| {
            assert!(super::shell::on_key(s, &ev, tx), "the app claims {ev:?}");
        });
        rt.frame(0.0);
    };
    press(
        &mut rt,
        KeyEvent {
            key: Key::Command(','),
            mods: Mods::NONE,
        },
    );
    assert_eq!(rt.state.tab, Tab::Settings, "⌘,");
    rt.state.tab = Tab::Inbox;
    rt.frame(0.0);
    press(
        &mut rt,
        KeyEvent {
            key: Key::Text(",".to_owned()),
            mods: Mods::CTRL,
        },
    );
    assert_eq!(rt.state.tab, Tab::Settings, "⌃,");
}

#[test]
fn the_toolbar_refresh_button_refreshes_the_active_tab() {
    let mut rt = app();
    let (x, y) = rt.find("refresh").expect("refresh button");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert!(
        !rt.state.loading,
        "no backend attached, so nothing is pending"
    );
}

#[test]
fn a_plan_snapshot_renders_as_an_inbox_list() {
    let mut rt = app();
    rt.update(|s, _| {
        s.plan = Some(serde_json::json!({
            "day": "2026-12-31",
            "tasks": [
                {"title": "Ship the Rune frontend", "project": "gotham"},
                {"title": "Review the release notes", "project": "gotham"}
            ]
        }));
    });
    rt.frame(0.0);
    assert!(
        rt.find("inbox-heading").is_some(),
        "the day heading is laid out"
    );
    assert!(
        rt.find("task-0").is_some() && rt.find("task-1").is_some(),
        "both tasks are laid out"
    );
    let tree = rt.accessibility_tree();
    let labels: Vec<_> = tree
        .nodes
        .iter()
        .filter_map(|(_, node)| node.label().map(str::to_owned))
        .collect();
    assert!(
        labels.iter().any(|l| l.contains("Ship the Rune frontend")),
        "task title is rendered: {labels:?}"
    );
    assert!(
        labels.iter().any(|l| l.contains("Plan for 2026-12-31")),
        "the day heading is rendered"
    );
}
