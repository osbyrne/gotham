//! The Inbox: workload overview, decisions awaiting review, commitments, and briefs.

use rune::{El, col, row, text};
use rune_kit::{
    Button, ButtonVariant, Card, ControlSize, Field, Kit, Markdown, SegmentedControl, TextInput,
};
use rune_theme_opencode::icons;
use serde_json::Value;

use super::state::{App, DIRECTIONS, PERIODS};
use super::widgets::{self, Status};

fn rows(snapshot: &Value, key: &str) -> Vec<Value> {
    snapshot[key].as_array().cloned().unwrap_or_default()
}

fn field(item: &Value, key: &str) -> String {
    item[key].as_str().unwrap_or_default().to_owned()
}

fn number(item: &Value, key: &str) -> i64 {
    item[key].as_i64().unwrap_or(0)
}

/// Overview: total events, sync, brief period, and the create-brief action.
fn overview_bar(s: &App, k: &Kit) -> El {
    let stats = s
        .overview
        .as_ref()
        .map(|o| o["stats"].clone())
        .unwrap_or_default();
    let total = number(&stats, "total");
    let latest = widgets::fmt_ts(number(&stats, "latest"));
    let labels: Vec<String> = PERIODS
        .iter()
        .map(|d| {
            if *d == 1 {
                "1d".into()
            } else {
                format!("{d}d")
            }
        })
        .collect();
    Card::new()
        .title("Workspace", None)
        .child(
            col()
                .w_full()
                .gap(10.0)
                .child(
                    row()
                        .w_full()
                        .gap(10.0)
                        .center_y()
                        .child(
                            text(total.to_string())
                                .font(k.ty.body_medium)
                                .color(k.c.text_base)
                                .key("event-total"),
                        )
                        .child(text("events").font(k.ty.small).color(k.c.text_muted))
                        .child(
                            text(if latest.is_empty() {
                                String::new()
                            } else {
                                format!("Latest · {latest}")
                            })
                            .font(k.ty.small)
                            .color(k.c.text_faint),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .child(
                            Button::new("Sync local data")
                                .variant(ButtonVariant::Neutral)
                                .control_size(ControlSize::Small)
                                .disabled(s.busy())
                                .on_press(|s: &mut App| s.sync_local())
                                .build(k)
                                .key("sync"),
                        )
                        .child(
                            SegmentedControl::new(&labels, Some(s.period))
                                .fit()
                                .on_pick(|s: &mut App, i: usize, _| s.period = i)
                                .build(k)
                                .key("period"),
                        )
                        .child(
                            Button::new("Create brief")
                                .variant(ButtonVariant::Submit)
                                .control_size(ControlSize::Small)
                                .disabled(s.busy())
                                .on_press(|s: &mut App| s.create_brief())
                                .build(k)
                                .key("create-brief"),
                        ),
                ),
        )
        .build(k)
}

/// One decision card: pending decisions offer approve/reject; executed ones offer undo.
fn decision_card(s: &App, decision: &Value, pending: bool, k: &Kit) -> El {
    let id = number(decision, "id");
    let key = format!("decision{id}");
    let status = field(decision, "status");
    let open = s.expanded.as_deref() == Some(key.as_str());
    let tint = match status.as_str() {
        "proposed" => Status::Proposed,
        "executed" | "approved" => Status::Ok,
        "rejected" => Status::Rejected,
        _ => Status::Neutral,
    };
    let mut card = col().w_full().gap(8.0).child(
        row()
            .w_full()
            .gap(8.0)
            .center_y()
            .child(
                text(field(decision, "action_type"))
                    .font(k.ty.ui_medium)
                    .color(k.c.text_base)
                    .label(field(decision, "action_type")),
            )
            .child(widgets::status_badge(&status, tint.color(k), k))
            .child(col().grow(1.0))
            .child(
                Button::new(if open { "Close" } else { "Review" })
                    .variant(ButtonVariant::Neutral)
                    .control_size(ControlSize::Small)
                    .on_press(move |s: &mut App| s.toggle_expanded(&format!("decision{id}")))
                    .build(k)
                    .key(format!("toggle-{key}")),
            ),
    );
    let rationale = field(decision, "rationale");
    if !rationale.is_empty() {
        card = card.child(
            text(rationale)
                .font(k.ty.small)
                .color(k.c.text_muted)
                .wrap(),
        );
    }
    if open {
        let args = serde_json::to_string_pretty(&decision["args"]).unwrap_or_default();
        if !args.is_empty() && args != "null" {
            card = card.child(
                col()
                    .w_full()
                    .padding(10.0)
                    .radius(k.radius.sm)
                    .fill(k.c.layer_01)
                    .child(
                        text(args)
                            .font(k.ty.small.mono())
                            .color(k.c.text_muted)
                            .wrap(),
                    ),
            );
        }
        let feedback = field(decision, "feedback");
        if !feedback.is_empty() {
            card = card.child(
                text(format!("Feedback: {feedback}"))
                    .font(k.ty.small)
                    .color(k.c.text_muted)
                    .wrap(),
            );
        }
        let evidence_ids: Vec<i64> =
            serde_json::from_value(decision["evidence_event_ids"].clone()).unwrap_or_default();
        if !evidence_ids.is_empty() {
            card = card.child(evidence_section(s, evidence_ids, k));
        }
        if pending {
            card = card
                .child(
                    Field::new()
                        .label("Optional feedback")
                        .control(
                            TextInput::new(&s.feedback)
                                .placeholder("Optional feedback")
                                .on_edit(|s: &mut App| &mut s.feedback)
                                .build(k),
                        )
                        .build(k),
                )
                .child(
                    row()
                        .gap(8.0)
                        .child(
                            Button::new("Approve")
                                .variant(ButtonVariant::Submit)
                                .control_size(ControlSize::Small)
                                .disabled(s.busy())
                                .on_press(move |s: &mut App| s.decision_action("approve", id))
                                .build(k)
                                .key(format!("approve-{id}")),
                        )
                        .child(
                            Button::new("Reject")
                                .variant(ButtonVariant::Danger)
                                .control_size(ControlSize::Small)
                                .disabled(s.busy())
                                .on_press(move |s: &mut App| s.decision_action("reject", id))
                                .build(k)
                                .key(format!("reject-{id}")),
                        ),
                );
        } else if status == "executed" {
            card = card.child(
                Button::new("Undo")
                    .variant(ButtonVariant::Neutral)
                    .control_size(ControlSize::Small)
                    .disabled(s.busy())
                    .on_press(move |s: &mut App| s.decision_action("undo", id))
                    .build(k)
                    .key(format!("undo-{id}")),
            );
        }
    }
    Card::new().child(card).build(k).key(key)
}

fn evidence_section(s: &App, ids: Vec<i64>, k: &Kit) -> El {
    match &s.evidence {
        None => Button::new("Show evidence")
            .variant(ButtonVariant::Neutral)
            .control_size(ControlSize::Small)
            .disabled(s.busy())
            .on_press(move |s: &mut App| s.load_evidence(ids.clone()))
            .build(k)
            .key("show-evidence"),
        Some(evidence) => {
            let events = rows(evidence, "events");
            let mut list = col().w_full().gap(6.0).child(
                text(format!("Evidence ({})", events.len()))
                    .font(k.ty.small)
                    .color(k.c.text_base),
            );
            for event in &events {
                list = list.child(
                    col()
                        .w_full()
                        .gap(2.0)
                        .padding(10.0)
                        .radius(k.radius.sm)
                        .fill(k.c.layer_01)
                        .child(
                            text(widgets::fmt_ts(number(event, "occurred_at")))
                                .font(k.ty.small)
                                .color(k.c.text_faint),
                        )
                        .child(
                            text(field(event, "title"))
                                .font(k.ty.small)
                                .color(k.c.text_base)
                                .wrap(),
                        )
                        .child(
                            text(field(event, "body"))
                                .font(k.ty.small)
                                .color(k.c.text_muted)
                                .wrap(),
                        ),
                );
            }
            list
        }
    }
}

/// The commitment composer: statement, direction, optional notes.
fn composer(s: &App, k: &Kit) -> El {
    let mut body = col().w_full().gap(10.0).child(
        row()
            .w_full()
            .gap(8.0)
            .center_y()
            .child(
                TextInput::new(&s.statement)
                    .placeholder("New commitment…")
                    .on_edit(|s: &mut App| &mut s.statement)
                    .build(k)
                    .grow(1.0)
                    .key("statement"),
            )
            .child(
                Button::new("Add")
                    .variant(ButtonVariant::Submit)
                    .control_size(ControlSize::Small)
                    .disabled(s.busy())
                    .on_press(|s: &mut App| s.submit_commitment())
                    .build(k)
                    .key("add-commitment"),
            ),
    );
    if !s.statement.text.is_empty() {
        let direction_labels: Vec<String> = DIRECTIONS
            .iter()
            .map(|d| {
                let mut c = d.chars();
                match c.next() {
                    Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                    None => String::new(),
                }
            })
            .collect();
        body = body.child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    SegmentedControl::new(&direction_labels, Some(s.direction))
                        .fit()
                        .on_pick(|s: &mut App, i: usize, _| s.direction = i)
                        .build(k)
                        .key("direction"),
                )
                .child(
                    TextInput::new(&s.notes)
                        .placeholder("Notes (optional)")
                        .on_edit(|s: &mut App| &mut s.notes)
                        .build(k)
                        .grow(1.0)
                        .key("notes"),
                ),
        );
    }
    Card::new()
        .title("Record commitment", Some(&icons::CHECKLIST))
        .child(body)
        .build(k)
        .key("composer")
}

/// Open commitments with done/cancel actions.
fn commitments(s: &App, k: &Kit) -> El {
    let Some(overview) = &s.overview else {
        return widgets::empty_state("No commitments recorded.", k);
    };
    let items = rows(overview, "commitments");
    widgets::stack(items.iter().map(|item| {
        let id = number(item, "id");
        let status = field(item, "status");
        let due = widgets::fmt_ts(number(item, "due_at"));
        let mut card = col().w_full().gap(6.0).child(
            text(field(item, "statement"))
                .font(k.ty.ui)
                .color(k.c.text_base)
                .wrap()
                .label(field(item, "statement")),
        );
        let notes = field(item, "notes");
        if !notes.is_empty() {
            card = card.child(text(notes).font(k.ty.small).color(k.c.text_muted).wrap());
        }
        card = card.child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(widgets::status_badge(
                    &field(item, "direction"),
                    Status::Active.color(k),
                    k,
                ))
                .child(text(due).font(k.ty.small).color(k.c.text_faint))
                .child(col().grow(1.0)),
        );
        if status == "open" {
            card = card.child(
                row()
                    .gap(8.0)
                    .child(
                        Button::new("Done")
                            .variant(ButtonVariant::Submit)
                            .control_size(ControlSize::Small)
                            .disabled(s.busy())
                            .on_press(move |s: &mut App| s.update_commitment(id, "done"))
                            .build(k)
                            .key(format!("commit-done-{id}")),
                    )
                    .child(
                        Button::new("Cancel")
                            .variant(ButtonVariant::Neutral)
                            .control_size(ControlSize::Small)
                            .disabled(s.busy())
                            .on_press(move |s: &mut App| s.update_commitment(id, "cancelled"))
                            .build(k)
                            .key(format!("commit-cancel-{id}")),
                    ),
            );
        } else {
            card = card.child(widgets::status_badge(
                &status,
                if status == "done" {
                    Status::Ok.color(k)
                } else {
                    Status::Neutral.color(k)
                },
                k,
            ));
        }
        Card::new()
            .child(card)
            .build(k)
            .key(format!("commitment{id}"))
    }))
}

/// Expandable brief cards rendered as Markdown.
fn briefs(s: &App, k: &Kit) -> El {
    let Some(overview) = &s.overview else {
        return widgets::empty_state("No briefs generated yet.", k);
    };
    let reports = rows(overview, "reports");
    widgets::stack(reports.iter().map(|report| {
        let id = number(report, "id");
        let key = format!("brief{id}");
        let open = s.expanded.as_deref() == Some(key.as_str());
        let title = {
            let t = field(report, "title");
            if t.is_empty() {
                format!("Brief #{id}")
            } else {
                t
            }
        };
        let mut card = col()
            .w_full()
            .gap(8.0)
            .child(
                row()
                    .w_full()
                    .gap(8.0)
                    .center_y()
                    .child(
                        text(if open { "▾" } else { "▸" })
                            .font(k.ty.small)
                            .color(k.c.text_muted),
                    )
                    .child(text(title).font(k.ty.ui_medium).color(k.c.text_base).wrap())
                    .child(col().grow(1.0))
                    .child(
                        text(widgets::fmt_ts(number(report, "created_at")))
                            .font(k.ty.small)
                            .color(k.c.text_faint),
                    ),
            )
            .on_press(move |s: &mut App| s.toggle_expanded(&format!("brief{id}")));
        if open {
            card = card.child(
                Markdown::new(field(report, "summary_md"))
                    .build(k)
                    .key(format!("{key}-body")),
            );
        }
        Card::new().child(card).build(k).key(key)
    }))
}

pub fn body(s: &App, k: &Kit) -> El {
    let Some(overview) = &s.overview else {
        return widgets::empty_state(
            if s.busy() {
                "Loading inbox…"
            } else {
                "No inbox loaded"
            },
            k,
        );
    };
    let proposed = rows(overview, "proposed");
    let recent: Vec<Value> = rows(overview, "recent_decisions")
        .into_iter()
        .filter(|d| field(d, "status") != "proposed")
        .collect();
    let commitment_rows = rows(overview, "commitments");
    let reports = rows(overview, "reports");
    col()
        .key("inbox")
        .w_full()
        .h_full()
        .gap(16.0)
        .child(overview_bar(s, k))
        .child(widgets::section_header(
            "Proposed decisions",
            proposed.len(),
            k,
        ))
        .children(if proposed.is_empty() {
            vec![widgets::empty_state(
                "No decisions waiting for approval.",
                k,
            )]
        } else {
            proposed
                .iter()
                .map(|d| decision_card(s, d, true, k))
                .collect()
        })
        .child(composer(s, k))
        .child(widgets::section_header(
            "Commitments",
            commitment_rows.len(),
            k,
        ))
        .children(if commitment_rows.is_empty() {
            vec![widgets::empty_state("No commitments recorded.", k)]
        } else {
            vec![commitments(s, k)]
        })
        .child(widgets::section_header("Briefs", reports.len(), k))
        .children(if reports.is_empty() {
            vec![widgets::empty_state("No briefs generated yet.", k)]
        } else {
            vec![briefs(s, k)]
        })
        .child(widgets::section_header("Recent decisions", recent.len(), k))
        .children(if recent.is_empty() {
            vec![widgets::empty_state("No recent decisions yet.", k)]
        } else {
            recent
                .iter()
                .map(|d| decision_card(s, d, false, k))
                .collect()
        })
}
