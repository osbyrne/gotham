//! The Calendar tab: one week of entries, focus, and browser minutes.

use rune::{El, col, row, text};
use rune_kit::{Button, ButtonVariant, Card, ControlSize, Kit};
use serde_json::Value;

use super::state::App;
use super::widgets;

fn field(item: &Value, key: &str) -> String {
    item[key].as_str().unwrap_or_default().to_owned()
}

fn number(item: &Value, key: &str) -> i64 {
    item[key].as_i64().unwrap_or(0)
}

fn week_bar(s: &App, start: i64, k: &Kit) -> El {
    let first = widgets::fmt_ts(start);
    let last = widgets::fmt_ts(start + 604_800);
    Card::new()
        .child(
            row()
                .w_full()
                .gap(12.0)
                .center_y()
                .child(
                    Button::new("‹ Previous")
                        .variant(ButtonVariant::Neutral)
                        .control_size(ControlSize::Small)
                        .disabled(s.busy())
                        .on_press(|s: &mut App| s.shift_calendar(-7))
                        .build(k)
                        .key("cal-prev"),
                )
                .child(col().grow(1.0))
                .child(
                    text(if first.is_empty() {
                        "Current week".to_owned()
                    } else {
                        format!("{first}  –  {last}")
                    })
                    .font(k.ty.ui_medium)
                    .color(k.c.text_base)
                    .key("cal-range"),
                )
                .child(col().grow(1.0))
                .child(
                    Button::new("Next ›")
                        .variant(ButtonVariant::Neutral)
                        .control_size(ControlSize::Small)
                        .disabled(s.busy())
                        .on_press(|s: &mut App| s.shift_calendar(7))
                        .build(k)
                        .key("cal-next"),
                ),
        )
        .build(k)
        .key("cal-bar")
}

/// Host minutes from browser samples, tallest first.
fn host_minutes(samples: &[Value]) -> Vec<(String, i64)> {
    let mut counts: std::collections::HashMap<String, i64> = std::collections::HashMap::new();
    for sample in samples {
        let host = field(sample, "host");
        if !host.is_empty() {
            *counts.entry(host).or_default() += 1;
        }
    }
    let mut list: Vec<(String, i64)> = counts.into_iter().collect();
    list.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    list
}

fn browser_minutes(samples: &[Value], k: &Kit) -> El {
    let hosts = host_minutes(samples);
    if hosts.is_empty() {
        return widgets::empty_state("No browser activity samples in this range.", k);
    }
    let max = hosts.first().map(|(_, m)| *m).unwrap_or(1).max(1);
    let accent = k.c.bg_accent;
    widgets::stack(hosts.iter().map(|(host, minutes)| {
        let ratio = f32::from(*minutes as u16) / max as f32;
        col().w_full().gap(4.0).child(
            row()
                .w_full()
                .center_y()
                .child(text(host.clone()).font(k.ty.small).color(k.c.text_base))
                .child(col().grow(1.0))
                .child(
                    text(widgets::fmt_duration(*minutes))
                        .font(k.ty.small)
                        .color(k.c.text_faint),
                )
                .child(
                    row().w(160.0).h(6.0).radius(3.0).fill(k.c.layer_02).child(
                        row()
                            .w((160.0 * ratio).max(6.0))
                            .h(6.0)
                            .radius(3.0)
                            .fill(accent),
                    ),
                ),
        )
    }))
}

pub fn body(s: &App, k: &Kit) -> El {
    let Some(result) = &s.calendar else {
        return widgets::empty_state(
            if s.busy() {
                "Loading calendar…"
            } else {
                "No calendar loaded"
            },
            k,
        );
    };
    let entries = result["entries"].as_array().cloned().unwrap_or_default();
    let samples = result["browser_samples"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let focus = &result["active_focus"];
    let start = number(result, "start").max(0);
    let mut pane = col()
        .key("calendar")
        .w_full()
        .h_full()
        .gap(16.0)
        .child(week_bar(s, start, k));
    if !focus.is_null() {
        pane = pane.child(
            Card::new()
                .title("In focus", None)
                .description(field(focus, "title"))
                .build(k)
                .key("focus-card"),
        );
    }
    pane = pane
        .child(widgets::section_header(
            "Calendar entries",
            entries.len(),
            k,
        ))
        .children(if entries.is_empty() {
            vec![widgets::empty_state(
                "No calendar entries in this range.",
                k,
            )]
        } else {
            entries
                .iter()
                .map(|item| {
                    let begin = widgets::fmt_ts(number(item, "start_ts"));
                    let end = widgets::fmt_ts(number(item, "end_ts"));
                    let category = field(item, "category");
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
                                    text(format!("{begin}  –  {end}"))
                                        .font(k.ty.small)
                                        .color(k.c.text_faint),
                                )
                                .child(col().grow(1.0))
                                .child(widgets::status_badge(&category, k.c.bg_accent, k)),
                        )
                        .child(
                            text(field(item, "title"))
                                .font(k.ty.ui_medium)
                                .color(k.c.text_base)
                                .wrap()
                                .label(field(item, "title")),
                        );
                    if !notes.is_empty() {
                        card =
                            card.child(text(notes).font(k.ty.small).color(k.c.text_muted).wrap());
                    }
                    Card::new()
                        .child(card)
                        .build(k)
                        .key(format!("entry{}", number(item, "id")))
                })
                .collect::<Vec<_>>()
        })
        .child(widgets::section_header("Browser minutes", samples.len(), k))
        .child(browser_minutes(&samples, k));
    pane
}
