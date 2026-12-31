//! The Health tab: sleep schedule and sessions, today's nutrition, and meals.

use rune::{El, col, row, text};
use rune_kit::{Badge, Card, Kit};
use serde_json::Value;

use super::state::App;
use super::widgets;

fn field(item: &Value, key: &str) -> String {
    item[key].as_str().unwrap_or_default().to_owned()
}

fn number(item: &Value, key: &str) -> i64 {
    item[key].as_i64().unwrap_or(0)
}

fn sleep(schedule: &Value, sessions: &[Value], k: &Kit) -> Vec<El> {
    let mut out = Vec::new();
    if number(schedule, "sample_count") > 0 {
        out.push(
            Card::new()
                .child(
                    row()
                        .w_full()
                        .gap(24.0)
                        .center_y()
                        .child(
                            col()
                                .gap(2.0)
                                .child(text("Typical sleep").font(k.ty.small).color(k.c.text_muted))
                                .child(
                                    text(format!(
                                        "{} – {}",
                                        field(schedule, "typical_bedtime"),
                                        field(schedule, "typical_wake_time")
                                    ))
                                    .font(k.ty.ui_medium)
                                    .color(k.c.text_base),
                                ),
                        )
                        .child(col().grow(1.0))
                        .child(
                            col()
                                .gap(2.0)
                                .child(
                                    text("Average duration")
                                        .font(k.ty.small)
                                        .color(k.c.text_muted),
                                )
                                .child(
                                    text(widgets::fmt_duration(number(
                                        schedule,
                                        "avg_duration_minutes",
                                    )))
                                    .font(k.ty.ui_medium)
                                    .color(k.c.text_base),
                                ),
                        ),
                )
                .build(k)
                .key("sleep-schedule"),
        );
    }
    out.push(widgets::section_header("Sleep sessions", sessions.len(), k));
    if sessions.is_empty() {
        out.push(widgets::empty_state("No sleep sessions recorded.", k));
        return out;
    }
    for item in sessions {
        let bpm = field(item, "avg_breathing_bpm");
        let notes = field(item, "notes");
        let mut card = col()
            .w_full()
            .gap(6.0)
            .child(
                row()
                    .w_full()
                    .gap(8.0)
                    .center_y()
                    .child(
                        text(widgets::fmt_duration(number(item, "duration_minutes")))
                            .font(k.ty.ui_medium)
                            .color(k.c.text_base),
                    )
                    .child(col().grow(1.0))
                    .children((!bpm.is_empty()).then(|| {
                        Badge::new(format!("{bpm} breaths/min"))
                            .build(k)
                            .key(format!("bpm{}", number(item, "id")))
                    })),
            )
            .child(
                text(format!(
                    "{}  –  {}",
                    field(item, "started_at"),
                    field(item, "ended_at")
                ))
                .font(k.ty.small)
                .color(k.c.text_faint),
            );
        if !notes.is_empty() {
            card = card.child(text(notes).font(k.ty.small).color(k.c.text_muted).wrap());
        }
        out.push(
            Card::new()
                .child(card)
                .build(k)
                .key(format!("sleep{}", number(item, "id"))),
        );
    }
    out
}

fn macro_pill(label: &str, value: &str, k: &Kit) -> El {
    col()
        .gap(2.0)
        .padding(8.0)
        .px(12.0)
        .radius(k.radius.md)
        .fill(k.c.layer_02)
        .child(
            text(label.to_owned())
                .font(k.ty.small)
                .color(k.c.text_muted),
        )
        .child(
            text(format!("{value} g"))
                .font(k.ty.ui)
                .color(k.c.text_base),
        )
        .key(format!("macro-{label}"))
}

fn meals(totals: &Value, meals: &[Value], k: &Kit) -> Vec<El> {
    let kcal = number(totals, "calories_kcal");
    let mut out = vec![
        Card::new()
            .child(
                row()
                    .w_full()
                    .gap(16.0)
                    .center_y()
                    .child(
                        col()
                            .gap(2.0)
                            .child(text("Today").font(k.ty.small).color(k.c.text_muted))
                            .child(
                                row()
                                    .gap(6.0)
                                    .center_y()
                                    .child(
                                        text(kcal.to_string())
                                            .font(k.ty.ui_medium)
                                            .color(k.c.text_base)
                                            .key("kcal"),
                                    )
                                    .child(text("kcal").font(k.ty.small).color(k.c.text_muted)),
                            ),
                    )
                    .child(col().grow(1.0))
                    .child(macro_pill("Protein", &field(totals, "protein_g"), k))
                    .child(macro_pill("Carbs", &field(totals, "carbs_g"), k))
                    .child(macro_pill("Fat", &field(totals, "fat_g"), k)),
            )
            .build(k)
            .key("nutrition-today"),
        widgets::section_header("Recent meals", meals.len(), k),
    ];
    if meals.is_empty() {
        out.push(widgets::empty_state("No meals recorded yet.", k));
        return out;
    }
    for item in meals {
        let energy = field(item, "calories_kcal");
        let summary = field(item, "summary");
        let note = field(item, "note");
        let error = field(item, "error");
        let mut card = col().w_full().gap(6.0).child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    text(field(item, "eaten_at"))
                        .font(k.ty.small)
                        .color(k.c.text_faint),
                )
                .child(widgets::status_badge(
                    &field(item, "status"),
                    k.c.icon_faint,
                    k,
                ))
                .child(col().grow(1.0))
                .children((!energy.is_empty()).then(|| {
                    text(format!("{energy} kcal"))
                        .font(k.ty.ui)
                        .color(k.c.text_base)
                })),
        );
        if !summary.is_empty() {
            card = card.child(text(summary).font(k.ty.ui).color(k.c.text_base).wrap());
        }
        if !note.is_empty() {
            card = card.child(text(note).font(k.ty.small).color(k.c.text_muted).wrap());
        }
        if !error.is_empty() {
            card = card.child(text(error).font(k.ty.small).color(k.c.danger.fg).wrap());
        }
        out.push(
            Card::new()
                .child(card)
                .build(k)
                .key(format!("meal{}", number(item, "id"))),
        );
    }
    out
}

pub fn body(s: &App, k: &Kit) -> El {
    let Some(records) = &s.health else {
        return widgets::empty_state(
            if s.busy() {
                "Loading health…"
            } else {
                "No health data loaded"
            },
            k,
        );
    };
    let mut pane = col().key("health").w_full().h_full().gap(16.0);
    for child in sleep(
        &records["sleep_schedule"],
        &records["sleep_sessions"]
            .as_array()
            .cloned()
            .unwrap_or_default(),
        k,
    ) {
        pane = pane.child(child);
    }
    for child in meals(
        &records["today_nutrition"],
        &records["meals"].as_array().cloned().unwrap_or_default(),
        k,
    ) {
        pane = pane.child(child);
    }
    pane
}
