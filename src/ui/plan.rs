//! The Plan: today's queue with a composer and per-task actions.

use rune::{El, col, row, text};
use rune_kit::{Button, ButtonVariant, Card, ControlSize, Field, Kit, TextInput};
use serde_json::Value;

use super::state::App;
use super::widgets::{self, Status};

fn field(item: &Value, key: &str) -> String {
    item[key].as_str().unwrap_or_default().to_owned()
}

fn number(item: &Value, key: &str) -> i64 {
    item[key].as_i64().unwrap_or(0)
}

/// Composer: title, project, minutes, and the add action.
fn composer(s: &App, k: &Kit) -> El {
    Card::new()
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    Field::new()
                        .label("New task")
                        .control(
                            TextInput::new(&s.task_title)
                                .placeholder("New task…")
                                .on_edit(|s: &mut App| &mut s.task_title)
                                .build(k)
                                .w(220.0),
                        )
                        .build(k),
                )
                .child(
                    Field::new()
                        .label("Project")
                        .control(
                            TextInput::new(&s.task_project)
                                .placeholder("Project")
                                .on_edit(|s: &mut App| &mut s.task_project)
                                .build(k)
                                .w(140.0),
                        )
                        .build(k),
                )
                .child(
                    Field::new()
                        .label("Minutes")
                        .control(
                            TextInput::new(&s.task_minutes)
                                .placeholder("Minutes")
                                .on_edit(|s: &mut App| &mut s.task_minutes)
                                .build(k)
                                .w(80.0),
                        )
                        .build(k),
                )
                .child(col().grow(1.0))
                .child(
                    Button::new("Add")
                        .variant(ButtonVariant::Submit)
                        .control_size(ControlSize::Small)
                        .disabled(s.busy())
                        .on_press(|s: &mut App| s.submit_task())
                        .build(k)
                        .key("add-task"),
                ),
        )
        .build(k)
        .key("plan-composer")
}

/// One queued task with its status badge and available actions.
fn task_card(s: &App, item: &Value, k: &Kit) -> El {
    let id = number(item, "id");
    let minutes = number(item, "minutes");
    let project = field(item, "project");
    let done = !item["done"].is_null();
    let later = number(item, "later") == 1;
    let paused = number(item, "paused") == 1;
    let started = !item["started"].is_null();
    let is_decision = number(item, "decision") != 0;

    let (badge, tint) = if done {
        ("Completed", Status::Ok)
    } else if later {
        ("Deferred", Status::Neutral)
    } else if paused {
        ("Project paused", Status::Proposed)
    } else if started {
        ("Active", Status::Active)
    } else {
        ("Queued", Status::Neutral)
    };

    let mut actions = row().gap(8.0);
    if done || later {
        actions = actions.child(
            Button::new("Restore")
                .variant(ButtonVariant::Neutral)
                .control_size(ControlSize::Small)
                .disabled(s.busy())
                .on_press(move |s: &mut App| s.task_action(id, "restore"))
                .build(k)
                .key(format!("restore-{id}")),
        );
    } else if !paused {
        actions = actions
            .child(
                Button::new(if started { "Pause" } else { "Start" })
                    .variant(ButtonVariant::Submit)
                    .control_size(ControlSize::Small)
                    .disabled(s.busy())
                    .on_press(move |s: &mut App| {
                        s.task_action(id, if started { "pause" } else { "start" })
                    })
                    .build(k)
                    .key(format!("start-{id}")),
            )
            .child(
                Button::new("Later")
                    .variant(ButtonVariant::Neutral)
                    .control_size(ControlSize::Small)
                    .disabled(s.busy())
                    .on_press(move |s: &mut App| s.task_action(id, "later"))
                    .build(k)
                    .key(format!("later-{id}")),
            );
        if !is_decision {
            actions = actions.child(
                Button::new("Done")
                    .variant(ButtonVariant::Neutral)
                    .control_size(ControlSize::Small)
                    .disabled(s.busy())
                    .on_press(move |s: &mut App| s.task_action(id, "done"))
                    .build(k)
                    .key(format!("done-{id}")),
            );
        }
    }

    let mut card = col()
        .w_full()
        .gap(6.0)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    text(field(item, "title"))
                        .font(k.ty.ui_medium)
                        .color(k.c.text_base)
                        .wrap()
                        .grow(1.0),
                )
                .child(widgets::status_badge(badge, tint.color(k), k)),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(widgets::status_badge(
                    if project.is_empty() {
                        "General"
                    } else {
                        &project
                    },
                    Status::Active.color(k),
                    k,
                ))
                .child(
                    text(widgets::fmt_duration(minutes))
                        .font(k.ty.small)
                        .color(k.c.text_faint),
                )
                .child(col().grow(1.0))
                .child(actions),
        );
    let reason = field(item, "reason");
    if !done && !reason.is_empty() {
        card = card.child(text(reason).font(k.ty.small).color(k.c.text_muted).wrap());
    }
    Card::new().child(card).build(k).key(format!("task{id}"))
}

pub fn body(s: &App, k: &Kit) -> El {
    let Some(plan) = &s.plan else {
        return widgets::empty_state(
            if s.busy() {
                "Loading plan…"
            } else {
                "No plan loaded"
            },
            k,
        );
    };
    let week = field(plan, "week");
    let tasks = plan["tasks"].as_array().cloned().unwrap_or_default();
    col()
        .key("plan")
        .w_full()
        .h_full()
        .gap(16.0)
        .child(composer(s, k))
        .child(widgets::section_header("Tasks", tasks.len(), k))
        .children(if tasks.is_empty() {
            vec![widgets::empty_state("No tasks in your plan yet.", k)]
        } else {
            tasks.iter().map(|t| task_card(s, t, k)).collect()
        })
        .child(
            text(format!("Week of {week}"))
                .font(k.ty.small)
                .color(k.c.text_faint),
        )
}
