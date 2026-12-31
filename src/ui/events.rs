//! The Events tab: full-text search over captured events.

use rune::{El, col, row, text};
use rune_kit::{Button, ButtonVariant, Card, ControlSize, Field, Kit, TextInput};
use serde_json::Value;

use super::state::App;
use super::widgets;

fn field(item: &Value, key: &str) -> String {
    item[key].as_str().unwrap_or_default().to_owned()
}

fn number(item: &Value, key: &str) -> i64 {
    item[key].as_i64().unwrap_or(0)
}

fn filter_bar(s: &App, k: &Kit) -> El {
    Card::new()
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(
                    Field::new()
                        .label("Search")
                        .control(
                            TextInput::new(&s.ev_query)
                                .placeholder("Full-text search…")
                                .on_edit(|s: &mut App| &mut s.ev_query)
                                .build(k)
                                .grow(1.0),
                        )
                        .build(k),
                )
                .child(
                    Field::new()
                        .label("Source")
                        .control(
                            TextInput::new(&s.ev_source)
                                .placeholder("Source")
                                .on_edit(|s: &mut App| &mut s.ev_source)
                                .build(k)
                                .w(130.0),
                        )
                        .build(k),
                )
                .child(
                    Field::new()
                        .label("Kind")
                        .control(
                            TextInput::new(&s.ev_kind)
                                .placeholder("Kind")
                                .on_edit(|s: &mut App| &mut s.ev_kind)
                                .build(k)
                                .w(120.0),
                        )
                        .build(k),
                )
                .child(
                    Field::new()
                        .label("Days")
                        .control(
                            TextInput::new(&s.ev_days)
                                .placeholder("Days")
                                .on_edit(|s: &mut App| &mut s.ev_days)
                                .build(k)
                                .w(80.0),
                        )
                        .build(k),
                )
                .child(
                    Button::new("Search")
                        .variant(ButtonVariant::Submit)
                        .control_size(ControlSize::Small)
                        .disabled(s.busy())
                        .on_press(|s: &mut App| s.search_events())
                        .build(k)
                        .key("run-search"),
                ),
        )
        .build(k)
        .key("event-filters")
}

/// One event card with an expandable body and payload.
pub fn event_card(s: &App, item: &Value, k: &Kit) -> El {
    let id = number(item, "id");
    let key = format!("event{id}");
    let open = s.expanded.as_deref() == Some(key.as_str());
    let mut card = col().w_full().gap(6.0).child(
        row()
            .w_full()
            .gap(8.0)
            .center_y()
            .child(
                text(format!("#{id}"))
                    .font(k.ty.small)
                    .color(k.c.text_faint),
            )
            .child(widgets::status_badge(
                &field(item, "source"),
                k.c.bg_accent,
                k,
            ))
            .child(
                text(field(item, "kind"))
                    .font(k.ty.small)
                    .color(k.c.text_muted),
            )
            .child(col().grow(1.0))
            .child(
                text(widgets::fmt_ts(number(item, "occurred_at")))
                    .font(k.ty.small)
                    .color(k.c.text_faint),
            )
            .child(
                Button::new(if open { "Hide" } else { "Details" })
                    .variant(ButtonVariant::Neutral)
                    .control_size(ControlSize::Small)
                    .on_press(move |s: &mut App| s.toggle_expanded(&format!("event{id}")))
                    .build(k)
                    .key(format!("toggle-{key}")),
            ),
    );
    let title = field(item, "title");
    if !title.is_empty() {
        card = card.child(
            text(title)
                .font(k.ty.ui)
                .color(k.c.text_base)
                .wrap()
                .label(field(item, "title")),
        );
    }
    if open {
        let body_text = field(item, "body");
        if !body_text.is_empty() {
            card = card.child(
                text(body_text)
                    .font(k.ty.small)
                    .color(k.c.text_muted)
                    .wrap(),
            );
        }
        let payload = serde_json::to_string_pretty(&item["payload"]).unwrap_or_default();
        if !payload.is_empty() && payload != "null" {
            card = card.child(
                col()
                    .w_full()
                    .padding(10.0)
                    .radius(k.radius.sm)
                    .fill(k.c.layer_01)
                    .child(
                        text(payload)
                            .font(k.ty.small.mono())
                            .color(k.c.text_muted)
                            .wrap(),
                    ),
            );
        }
    }
    Card::new().child(card).build(k).key(key)
}

pub fn body(s: &App, k: &Kit) -> El {
    let mut pane = col()
        .key("events")
        .w_full()
        .h_full()
        .gap(16.0)
        .child(filter_bar(s, k));
    let Some(result) = &s.events else {
        return pane.child(widgets::empty_state(
            if s.busy() {
                "Searching…"
            } else {
                "Search your events."
            },
            k,
        ));
    };
    let events = result["events"].as_array().cloned().unwrap_or_default();
    pane = pane
        .child(widgets::section_header("Events", events.len(), k))
        .children(if events.is_empty() {
            vec![widgets::empty_state("No matching events.", k)]
        } else {
            events.iter().map(|e| event_card(s, e, k)).collect()
        });
    pane
}
