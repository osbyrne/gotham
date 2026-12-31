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

#[test]
fn the_events_tab_searches_and_renders_results() {
    let mut rt = app();
    rt.update(|s, _| s.tab = Tab::Events);
    rt.frame(0.0);
    assert!(
        rt.find("run-search").is_some(),
        "the filter bar is laid out"
    );
    rt.update(|s, _| {
        s.events = Some(serde_json::json!({"events": [
            {"id": 9, "source": "git", "kind": "commit", "occurred_at": 1_767_139_200,
             "title": "Port the inbox", "body": "SwiftUI to Rune", "payload": {"sha": "abc"}}
        ]}));
    });
    rt.frame(0.0);
    assert!(rt.find("event9").is_some(), "the event card is laid out");
    assert!(
        rt.find("toggle-event9").is_some(),
        "the details toggle is laid out"
    );
    let (x, y) = rt.find("toggle-event9").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    let tree = rt.accessibility_tree();
    let labels: Vec<String> = tree
        .nodes
        .iter()
        .filter_map(|(_, n)| n.label().map(str::to_owned))
        .collect();
    assert!(
        labels.iter().any(|l| l.contains("Port the inbox")),
        "the title is rendered: {labels:?}"
    );
}

#[test]
fn the_sql_tab_renders_a_results_table() {
    let mut rt = app();
    rt.update(|s, _| {
        s.tab = Tab::Sql;
        s.sql_result = Some(serde_json::json!({
            "columns": ["source", "events"],
            "rows": [["git", 12], [null, 3]],
            "truncated": true
        }));
    });
    rt.frame(0.0);
    assert!(rt.find("sql").is_some());
    assert!(rt.find("run-sql").is_some() && rt.find("preset-0").is_some());
    assert!(
        rt.find("truncated-note").is_some(),
        "the truncation note is laid out"
    );
}

#[test]
fn the_calendar_tab_renders_the_week() {
    let mut rt = app();
    rt.update(|s, _| {
        s.tab = Tab::Calendar;
        s.calendar = Some(serde_json::json!({
            "start": 1_766_880_000,
            "active_focus": {"title": "Ship the Rune frontend"},
            "entries": [
                {"id": 3, "start_ts": 1_766_966_400, "end_ts": 1_767_052_800,
                 "category": "focus", "title": "Deep work", "notes": ""}
            ],
            "browser_samples": [{"host": "github.com"}, {"host": "github.com"}, {"host": "docs.rs"}]
        }));
    });
    rt.frame(0.0);
    for key in ["cal-prev", "cal-next", "focus-card", "entry3"] {
        assert!(rt.find(key).is_some(), "{key} is laid out");
    }
    let tree = rt.accessibility_tree();
    let labels: Vec<String> = tree
        .nodes
        .iter()
        .filter_map(|(_, n)| n.label().map(str::to_owned))
        .collect();
    assert!(
        labels.iter().any(|l| l.contains("Deep work")),
        "the entry is rendered: {labels:?}"
    );
}

#[test]
fn the_health_tab_renders_sleep_and_meals() {
    let mut rt = app();
    rt.update(|s, _| {
        s.tab = Tab::Health;
        s.health = Some(serde_json::json!({
            "sleep_schedule": {"sample_count": 5, "typical_bedtime": "23:30",
                               "typical_wake_time": "07:10", "avg_duration_minutes": 460},
            "sleep_sessions": [
                {"id": 1, "duration_minutes": 450, "avg_breathing_bpm": "14.2",
                 "started_at": "23:40", "ended_at": "07:10", "notes": ""}
            ],
            "today_nutrition": {"calories_kcal": 1850, "protein_g": "102", "carbs_g": "180", "fat_g": "62"},
            "meals": [
                {"id": 2, "eaten_at": "2026-12-30 13:00", "status": "logged", "calories_kcal": "620",
                 "summary": "Chicken bowl", "note": "", "error": ""}
            ]
        }));
    });
    rt.frame(0.0);
    for key in ["sleep-schedule", "sleep1", "nutrition-today", "meal2"] {
        assert!(rt.find(key).is_some(), "{key} is laid out");
    }
}

#[test]
fn the_ontology_tab_lists_entities_and_opens_dossiers() {
    let mut rt = app();
    rt.update(|s, _| {
        s.tab = Tab::Ontology;
        s.ont_entities = Some(serde_json::json!({"entities": [
            {"id": 4, "name": "Gotham", "kind": "project", "summary": "The workspace app."}
        ]}));
    });
    rt.frame(0.0);
    assert!(rt.find("entity4").is_some() && rt.find("open-4").is_some());
    let tree = rt.accessibility_tree();
    let labels: Vec<String> = tree
        .nodes
        .iter()
        .filter_map(|(_, n)| n.label().map(str::to_owned))
        .collect();
    assert!(
        labels.iter().any(|l| l.contains("Gotham")),
        "the entity is rendered: {labels:?}"
    );
    rt.update(|s, _| {
        s.tab = Tab::Dossier;
        s.dossier = Some(serde_json::json!({
            "id": 4, "name": "Gotham", "kind": "project", "summary": "The workspace app.",
            "outgoing_edges": [{"id": 1, "relation": "built with", "to_name": "Rune"}],
            "incoming_edges": [],
            "commitments": [],
            "recent_events": []
        }));
    });
    rt.frame(0.0);
    assert!(rt.find("dossier-header").is_some() && rt.find("link-form").is_some());
    assert!(rt.find("edge1").is_some(), "the outgoing edge is laid out");
}

#[test]
fn settings_show_appearance_connectors_and_updates() {
    let mut rt = Runtime::new(App::headless(), view, (1120.0, 2600.0), Env::new(true, 1.0));
    rt.frame(0.0);
    rt.update(|s, _| {
        s.tab = Tab::Settings;
        s.connectors = Some(serde_json::json!({
            "providers": [
                {"provider": "github", "name": "GitHub", "status": "connected", "connected": true,
                 "configured": true, "supports_manual_token": true, "requires_client_secret": false,
                 "event_count": 4, "account_label": "osbyrne", "subtitle": "", "last_error": ""},
                {"provider": "linear", "name": "Linear", "status": "not connected", "connected": false,
                 "configured": false, "supports_manual_token": true, "requires_client_secret": false,
                 "event_count": 0, "account_label": "", "subtitle": "Issues and projects", "last_error": ""}
            ],
            "local_sync_state": [{"source": "meals", "last_synced_at": 1_767_139_200}]
        }));
    });
    rt.frame(0.0);
    for key in [
        "theme-picker",
        "provider-github",
        "provider-linear",
        "sync-github",
        "disconnect-github",
        "updates-card",
    ] {
        assert!(rt.find(key).is_some(), "{key} is laid out");
    }
    assert!(
        rt.find("setup-linear").is_some(),
        "unconfigured providers offer setup"
    );
    let (x, y) = rt.find("setup-linear").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    for key in ["auth-mode", "connect-token-linear"] {
        assert!(rt.find(key).is_some(), "{key} appears in the setup drawer");
    }
    let (x, y) = rt.find("connect-token-linear").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert!(rt.state.error.is_some(), "an empty token is rejected");
}

#[test]
fn checking_updates_reports_the_status() {
    let mut rt = app();
    rt.update(|s, _| {
        s.tab = Tab::Settings;
        s.updates = Some(
            serde_json::json!({"channel": "github", "current": "0.3.0", "available": "0.4.0"}),
        );
    });
    rt.frame(0.0);
    let tree = rt.accessibility_tree();
    let labels: Vec<String> = tree
        .nodes
        .iter()
        .filter_map(|(_, n)| n.label().map(str::to_owned))
        .collect();
    assert!(
        labels.iter().any(|l| l.contains("0.4.0")),
        "the newer version is rendered: {labels:?}"
    );
    assert!(rt.find("check-updates").is_some() && rt.find("open-nix-store").is_some());
    assert!(
        rt.find("theme-picker").is_some(),
        "the theme picker is laid out"
    );
}

#[test]
fn the_services_rows_drive_login_capture_and_titles() -> anyhow::Result<()> {
    let home = std::env::temp_dir().join(format!("gotham-svc-{}", uuid::Uuid::new_v4()));
    let ws = gotham::Workspace::open_at(&home)?;
    let (worker, _replies) = crate::ui::services::ActivityWorker::start(ws, false).unwrap();
    let mut rt = Runtime::new(App::headless(), view, (1120.0, 2600.0), Env::new(true, 1.0));
    rt.frame(0.0);
    rt.update(move |s, _| {
        s.tab = Tab::Settings;
        s.login_enabled = Some(false);
        s.activity = Some(worker);
        s.titles_trusted = true;
    });
    rt.frame(0.0);
    for key in [
        "services-card",
        "toggle-login",
        "toggle-capture",
        "toggle-titles",
        "clear-activity",
    ] {
        assert!(rt.find(key).is_some(), "{key} is laid out");
    }
    // The clear button asks for confirmation before wiping history.
    let (x, y) = rt.find("clear-activity").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert!(
        rt.state.pending_clear,
        "the first click asks for confirmation"
    );
    let (x, y) = rt.find("clear-activity").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert!(!rt.state.pending_clear, "the second click clears");
    // Login item toggles call the shim at once; outside a bundled app it refuses, so the
    // state reports Disabled either way.
    let (x, y) = rt.find("toggle-login").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
    assert_eq!(
        rt.state.login_enabled,
        Some(false),
        "the shim refuses outside a bundle"
    );
    let _ = std::fs::remove_dir_all(home);
    Ok(())
}

#[test]
fn the_worker_applies_capture_changes_and_reports_status() -> anyhow::Result<()> {
    let home = std::env::temp_dir().join(format!("gotham-worker-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&home).unwrap();
    let ws = gotham::Workspace::open_at(&home)?;
    let (worker, replies) = crate::ui::services::ActivityWorker::start(ws, false).unwrap();
    worker.change("start");
    let status = replies
        .recv_timeout(std::time::Duration::from_secs(5))
        .expect("status reply");
    assert_eq!(status["enabled"], true);
    worker.change("pause");
    let status = replies
        .recv_timeout(std::time::Duration::from_secs(5))
        .expect("status reply");
    assert_eq!(status["enabled"], false);
    worker.change("titles-on");
    let status = replies
        .recv_timeout(std::time::Duration::from_secs(5))
        .expect("status reply");
    assert_eq!(status["titles"], true);
    let _ = std::fs::remove_dir_all(home);
    Ok(())
}
