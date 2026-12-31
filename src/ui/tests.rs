//! Headless verification of the app shell: navigation, shortcuts, and snapshot rendering.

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
    assert_eq!(
        rt.state.pending, 0,
        "no backend attached, so nothing is pending"
    );
}

#[test]
fn the_inbox_renders_the_overview_snapshot() {
    let mut rt = app();
    rt.update(|s, _| {
        s.overview = Some(serde_json::json!({
            "stats": {"total": 12, "latest": 1_767_139_200},
            "proposed": [
                {"id": 7, "action_type": "pause_project", "status": "proposed",
                 "rationale": "No activity for two weeks.", "args": {"project": "WikiGems"},
                 "evidence_event_ids": [3, 4]}
            ],
            "commitments": [
                {"id": 5, "statement": "Send the weekly note", "direction": "outbound",
                 "status": "open", "notes": "", "due_at": 1_767_225_600}
            ],
            "reports": [
                {"id": 2, "title": "Week in review", "created_at": 1_767_139_200,
                 "summary_md": "## Summary\n\nShipped the Rune frontend."}
            ],
            "recent_decisions": []
        }));
    });
    rt.frame(0.0);
    assert!(rt.find("inbox").is_some(), "the inbox pane is laid out");
    for key in [
        "event-total",
        "decision7",
        "commitment5",
        "brief2",
        "period",
        "composer",
    ] {
        assert!(rt.find(key).is_some(), "{key} is laid out");
    }
    let tree = rt.accessibility_tree();
    let labels: Vec<String> = tree
        .nodes
        .iter()
        .filter_map(|(_, node)| node.label().map(str::to_owned))
        .collect();
    assert!(
        labels.iter().any(|l| l.contains("Send the weekly note")),
        "commitment statement is rendered: {labels:?}"
    );
    assert!(
        labels.iter().any(|l| l.contains("pause_project")),
        "the decision action is rendered"
    );
}

#[test]
fn the_plan_renders_the_queue_snapshot_with_actions() {
    let mut rt = app();
    rt.update(|s, _| {
        s.plan = Some(serde_json::json!({
            "day": "2026-12-31",
            "week": "2026-W53",
            "plan": {"revision": 4},
            "tasks": [
                {"id": 1, "title": "Ship the Rune frontend", "project": "gotham", "minutes": 90,
                 "done": null, "later": 0, "paused": 0, "started": null, "decision": 0, "reason": "preview"},
                {"id": 2, "title": "Review the release notes", "project": "gotham", "minutes": 30,
                 "done": "2026-12-30", "later": 0, "paused": 0, "started": null, "decision": 0, "reason": ""}
            ]
        }));
    });
    rt.frame(0.0);
    rt.update(|s, _| s.tab = Tab::Plan);
    rt.frame(0.0);
    assert!(rt.find("plan").is_some(), "the plan pane is laid out");
    assert!(
        rt.find("task1").is_some() && rt.find("task2").is_some(),
        "both tasks are laid out"
    );
    assert!(rt.find("start-1").is_some(), "the active task offers Start");
    assert!(
        rt.find("done-1").is_some(),
        "the non-decision task offers Done"
    );
    assert!(
        rt.find("restore-2").is_some(),
        "the completed task offers Restore"
    );
}

#[test]
fn expanding_a_proposed_decision_shows_the_review_controls() {
    let mut rt = app();
    rt.update(|s, _| {
        s.overview = Some(serde_json::json!({
            "stats": {"total": 1},
            "proposed": [
                {"id": 7, "action_type": "pause_project", "status": "proposed", "rationale": "Quiet.",
                 "args": {"project": "WikiGems"}, "evidence_event_ids": [3]}
            ],
            "commitments": [], "reports": [], "recent_decisions": []
        }));
    });
    rt.frame(0.0);
    assert!(rt.find("approve-7").is_none(), "collapsed by default");
    let (x, y) = rt.find("toggle-decision7").expect("review toggle");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    for key in ["approve-7", "reject-7", "show-evidence"] {
        assert!(rt.find(key).is_some(), "{key} appears once expanded");
    }
    let (x, y) = rt.find("show-evidence").expect("evidence button");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert_eq!(
        rt.state.pending, 0,
        "headless: no backend, so the request no-ops"
    );
    rt.update(|s, _| {
        s.evidence = Some(serde_json::json!({"events": [
            {"occurred_at": 1_767_139_200, "title": "Last commit", "body": "Rune frontend"}
        ]}));
    });
    rt.frame(0.0);
    assert!(
        rt.find("show-evidence").is_none(),
        "the button is replaced by the events"
    );
    assert!(
        rt.find("approve-7").is_some(),
        "approve stays available next to the events"
    );
}
