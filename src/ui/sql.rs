//! The SQL tab: read-only queries with preset buttons and a results table.

use rune::{El, col, row, text};
use rune_kit::{Button, ButtonVariant, Card, ControlSize, Kit, TextArea};
use serde_json::Value;

use super::state::App;
use super::widgets;

/// One-click queries, as the previous frontend offered.
pub const PRESETS: [(&str, &str); 4] = [
    (
        "Events by source",
        "SELECT source, count(*) AS events FROM event GROUP BY source ORDER BY events DESC",
    ),
    (
        "Top entities",
        "SELECT e.kind, e.name, count(DISTINCT l.event_id) AS events FROM entity e LEFT JOIN event_entity l ON l.entity_id=e.id GROUP BY e.id ORDER BY events DESC, e.name LIMIT 50",
    ),
    (
        "Open commitments",
        "SELECT direction, statement, datetime(due_at,'unixepoch','localtime') AS due FROM commitment WHERE status='open' ORDER BY due_at NULLS LAST",
    ),
    (
        "Decision audit",
        "SELECT id, action_type, autonomy_tier, status, actor, policy_version, rationale FROM decision_action ORDER BY created_at DESC LIMIT 40",
    ),
];

fn editor(s: &App, k: &Kit) -> El {
    let mut presets = row().gap(6.0);
    for (i, (label, sql)) in PRESETS.iter().enumerate() {
        presets = presets.child(
            Button::new((*label).to_owned())
                .variant(ButtonVariant::Neutral)
                .control_size(ControlSize::Small)
                .disabled(s.busy())
                .on_press(move |s: &mut App| {
                    s.sql = rune::TextEdit::new((*sql).to_owned());
                })
                .build(k)
                .key(format!("preset-{i}")),
        );
    }
    Card::new()
        .child(
            col()
                .w_full()
                .gap(10.0)
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .child(
                            TextArea::new(&s.sql)
                                .placeholder("SELECT …")
                                .on_edit(|s: &mut App| &mut s.sql)
                                .auto_grow(2, 6)
                                .build(k)
                                .grow(1.0)
                                .key("sql-editor"),
                        )
                        .child(
                            Button::new("Run")
                                .variant(ButtonVariant::Submit)
                                .control_size(ControlSize::Small)
                                .disabled(s.busy())
                                .on_press(|s: &mut App| s.run_sql())
                                .build(k)
                                .key("run-sql"),
                        ),
                )
                .child(presets),
        )
        .build(k)
        .key("sql-editor-card")
}

fn cell(value: &Value, k: &Kit) -> El {
    let label = if value.is_null() {
        "null".to_owned()
    } else if let Some(s) = value.as_str() {
        s.to_owned()
    } else {
        value.to_string()
    };
    text(label)
        .font(k.ty.small.mono())
        .color(if value.is_null() {
            k.c.text_faint
        } else {
            k.c.text_base
        })
        .wrap()
}

pub fn body(s: &App, k: &Kit) -> El {
    let Some(result) = &s.sql_result else {
        return col()
            .key("sql")
            .w_full()
            .h_full()
            .gap(16.0)
            .child(editor(s, k))
            .child(widgets::empty_state("Run a query to see results.", k));
    };
    let columns: Vec<String> = result["columns"]
        .as_array()
        .map(|c| {
            c.iter()
                .map(|v| v.as_str().unwrap_or_default().to_owned())
                .collect()
        })
        .unwrap_or_default();
    let rows: Vec<Vec<Value>> = result["rows"]
        .as_array()
        .map(|r| {
            r.iter()
                .map(|row| row.as_array().cloned().unwrap_or_default())
                .collect()
        })
        .unwrap_or_default();
    let truncated = result["truncated"].as_bool().unwrap_or(false);
    let mut table = col()
        .w_full()
        .radius(k.radius.md)
        .border(1.0, k.c.border_weak);
    table = table.child(
        row().w_full().fill(k.c.layer_01).child(
            col()
                .w_full()
                .child(row().w_full().gap(14.0).padding(10.0).px(14.0).children(
                    columns.iter().map(|c| {
                        text(c.clone())
                            .font(k.ty.small.mono())
                            .color(k.c.text_muted)
                    }),
                )),
        ),
    );
    for (i, r) in rows.iter().enumerate() {
        table = table.child(
            row()
                .w_full()
                .gap(14.0)
                .padding(6.0)
                .px(14.0)
                .fill(if i % 2 == 1 {
                    k.c.layer_01
                } else {
                    rune::Color::TRANSPARENT
                })
                .children(r.iter().map(|v| cell(v, k))),
        );
    }
    col()
        .key("sql")
        .w_full()
        .h_full()
        .gap(16.0)
        .child(editor(s, k))
        .child(widgets::section_header("Results", rows.len(), k))
        .children(if truncated {
            vec![widgets::empty_state("Showing the first 100 rows.", k).key("truncated-note")]
        } else {
            vec![]
        })
        .children(if rows.is_empty() {
            vec![widgets::empty_state("No rows returned.", k)]
        } else {
            vec![table]
        })
}
