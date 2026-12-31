//! The Dossier tab: one entity with its edges, commitments, and recent events.

use rune::{El, col, row, text};
use rune_kit::{Button, ButtonVariant, Card, ControlSize, Field, Kit, TextInput};
use serde_json::Value;

use super::events;
use super::state::App;
use super::widgets::{self, Status};

fn field(item: &Value, key: &str) -> String {
    item[key].as_str().unwrap_or_default().to_owned()
}

fn number(item: &Value, key: &str) -> i64 {
    item[key].as_i64().unwrap_or(0)
}

fn link_form(s: &App, k: &Kit) -> El {
    Card::new()
        .title("Link another entity", None)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(
                    Field::new()
                        .label("Entity #")
                        .control(
                            TextInput::new(&s.link_to)
                                .placeholder("Entity number")
                                .on_edit(|s: &mut App| &mut s.link_to)
                                .build(k)
                                .w(140.0),
                        )
                        .build(k),
                )
                .child(
                    Field::new()
                        .label("Relation")
                        .control(
                            TextInput::new(&s.link_relation)
                                .placeholder("works with…")
                                .on_edit(|s: &mut App| &mut s.link_relation)
                                .build(k)
                                .grow(1.0),
                        )
                        .build(k),
                )
                .child(
                    Field::new()
                        .label("Notes")
                        .control(
                            TextInput::new(&s.link_notes)
                                .placeholder("Notes (optional)")
                                .on_edit(|s: &mut App| &mut s.link_notes)
                                .build(k)
                                .grow(1.0),
                        )
                        .build(k),
                )
                .child(
                    Button::new("Link")
                        .variant(ButtonVariant::Submit)
                        .control_size(ControlSize::Small)
                        .disabled(s.busy())
                        .on_press(|s: &mut App| s.link_entity())
                        .build(k)
                        .key("link-entity"),
                ),
        )
        .build(k)
        .key("link-form")
}

fn edge_section(title: &str, edges: &[Value], outgoing: bool, k: &Kit) -> El {
    let mut list = col()
        .w_full()
        .gap(16.0)
        .child(widgets::section_header(title, edges.len(), k));
    if edges.is_empty() {
        list = list.child(widgets::empty_state("No edges yet.", k));
        return list;
    }
    for edge in edges {
        let relation = field(edge, "relation");
        let target = field(edge, if outgoing { "to_name" } else { "from_name" });
        list = list.child(
            Card::new()
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .center_y()
                        .child(widgets::status_badge(&relation, Status::Active.color(k), k))
                        .child(
                            text(target)
                                .font(k.ty.ui)
                                .color(k.c.text_base)
                                .wrap()
                                .grow(1.0),
                        ),
                )
                .build(k)
                .key(format!("edge{}", number(edge, "id"))),
        );
    }
    list
}

pub fn body(s: &App, k: &Kit) -> El {
    let Some(entity) = &s.dossier else {
        return widgets::empty_state(
            if s.busy() {
                "Loading dossier…"
            } else {
                "Open an entity from the Ontology tab."
            },
            k,
        );
    };
    if entity["error"].is_string() {
        return widgets::empty_state(&field(entity, "error"), k);
    }
    let kind = field(entity, "kind");
    let mut header = row().w_full().gap(8.0).center_y().child(
        text(field(entity, "name"))
            .font(k.ty.body_medium)
            .color(k.c.text_base)
            .wrap()
            .label(field(entity, "name")),
    );
    if !kind.is_empty() {
        header = header.child(widgets::status_badge(&kind, Status::Active.color(k), k));
    }
    let mut pane = col()
        .key("dossier")
        .w_full()
        .h_full()
        .gap(16.0)
        .child(Card::new().child(header).build(k).key("dossier-header"))
        .child(link_form(s, k));
    let summary = field(entity, "summary");
    if !summary.is_empty() {
        pane = pane.child(
            Card::new()
                .description(&summary)
                .build(k)
                .key("dossier-summary"),
        );
    }
    pane = pane
        .child(edge_section(
            "Related to",
            &entity["outgoing_edges"]
                .as_array()
                .cloned()
                .unwrap_or_default(),
            true,
            k,
        ))
        .child(edge_section(
            "Related from",
            &entity["incoming_edges"]
                .as_array()
                .cloned()
                .unwrap_or_default(),
            false,
            k,
        ))
        .child(inbox_commitments(s, k))
        .child(events_section(s, k));
    pane
}

fn inbox_commitments(s: &App, k: &Kit) -> El {
    let commitments = s
        .dossier
        .as_ref()
        .map(|d| d["commitments"].as_array().cloned().unwrap_or_default())
        .unwrap_or_default();
    let mut list = col().w_full().gap(10.0).child(widgets::section_header(
        "Commitments",
        commitments.len(),
        k,
    ));
    if commitments.is_empty() {
        list = list.child(widgets::empty_state("No commitments recorded.", k));
        return list;
    }
    for item in &commitments {
        let status = field(item, "status");
        list = list.child(
            Card::new()
                .child(
                    col()
                        .w_full()
                        .gap(6.0)
                        .child(
                            text(field(item, "statement"))
                                .font(k.ty.ui)
                                .color(k.c.text_base)
                                .wrap(),
                        )
                        .child(widgets::status_badge(
                            &status,
                            if status == "done" {
                                Status::Ok.color(k)
                            } else {
                                Status::Neutral.color(k)
                            },
                            k,
                        )),
                )
                .build(k)
                .key(format!("dcommit{}", number(item, "id"))),
        );
    }
    list
}

fn events_section(s: &App, k: &Kit) -> El {
    let recent = s
        .dossier
        .as_ref()
        .map(|d| d["recent_events"].as_array().cloned().unwrap_or_default())
        .unwrap_or_default();
    let mut list =
        col()
            .w_full()
            .gap(10.0)
            .child(widgets::section_header("Recent events", recent.len(), k));
    if recent.is_empty() {
        list = list.child(widgets::empty_state("No recent events.", k));
        return list;
    }
    for event in &recent {
        list = list.child(events::event_card(s, event, k));
    }
    list
}
