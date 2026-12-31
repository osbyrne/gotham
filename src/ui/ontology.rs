//! The Ontology tab: search entities, add or update one, and open dossiers.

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

fn search_bar(s: &App, k: &Kit) -> El {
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
                            Field::new()
                                .label("Query")
                                .control(
                                    TextInput::new(&s.ont_query)
                                        .placeholder("Search entities…")
                                        .on_edit(|s: &mut App| &mut s.ont_query)
                                        .build(k)
                                        .grow(1.0),
                                )
                                .build(k),
                        )
                        .child(
                            Field::new()
                                .label("Kind")
                                .control(
                                    TextInput::new(&s.ont_kind)
                                        .placeholder("person, project…")
                                        .on_edit(|s: &mut App| &mut s.ont_kind)
                                        .build(k)
                                        .w(160.0),
                                )
                                .build(k),
                        )
                        .child(
                            Button::new("Search")
                                .variant(ButtonVariant::Submit)
                                .control_size(ControlSize::Small)
                                .disabled(s.busy())
                                .on_press(|s: &mut App| s.search_entities())
                                .build(k)
                                .key("run-entity-search"),
                        )
                        .child(
                            Button::new(if s.ont_adding {
                                "Close"
                            } else {
                                "Add or update"
                            })
                            .variant(ButtonVariant::Neutral)
                            .control_size(ControlSize::Small)
                            .on_press(|s: &mut App| s.ont_adding = !s.ont_adding)
                            .build(k)
                            .key("toggle-entity-form"),
                        ),
                )
                .children(s.ont_adding.then(|| add_form(s, k))),
        )
        .build(k)
        .key("entity-search")
}

fn add_form(s: &App, k: &Kit) -> El {
    Card::new()
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(
                    Field::new()
                        .label("Kind")
                        .control(
                            TextInput::new(&s.ent_kind)
                                .placeholder("person, project…")
                                .on_edit(|s: &mut App| &mut s.ent_kind)
                                .build(k)
                                .w(150.0),
                        )
                        .build(k),
                )
                .child(
                    Field::new()
                        .label("Name")
                        .control(
                            TextInput::new(&s.ent_name)
                                .placeholder("Name")
                                .on_edit(|s: &mut App| &mut s.ent_name)
                                .build(k)
                                .grow(1.0),
                        )
                        .build(k),
                )
                .child(
                    Field::new()
                        .label("Summary")
                        .control(
                            TextInput::new(&s.ent_summary)
                                .placeholder("Summary (optional)")
                                .on_edit(|s: &mut App| &mut s.ent_summary)
                                .build(k)
                                .grow(1.0),
                        )
                        .build(k),
                )
                .child(
                    Button::new("Save")
                        .variant(ButtonVariant::Submit)
                        .control_size(ControlSize::Small)
                        .disabled(s.busy())
                        .on_press(|s: &mut App| s.save_entity())
                        .build(k)
                        .key("save-entity"),
                ),
        )
        .build(k)
        .key("entity-form")
}

pub fn body(s: &App, k: &Kit) -> El {
    let Some(result) = &s.ont_entities else {
        return widgets::empty_state(
            if s.busy() {
                "Searching…"
            } else {
                "Search your entities."
            },
            k,
        );
    };
    let entities = result["entities"].as_array().cloned().unwrap_or_default();
    col()
        .key("ontology")
        .w_full()
        .h_full()
        .gap(16.0)
        .child(search_bar(s, k))
        .child(widgets::section_header("Entities", entities.len(), k))
        .children(if entities.is_empty() {
            vec![widgets::empty_state("No entities match.", k)]
        } else {
            entities
                .iter()
                .map(|item| {
                    let id = number(item, "id");
                    let summary = field(item, "summary");
                    let mut card = col().w_full().gap(6.0).child(
                        row()
                            .w_full()
                            .gap(8.0)
                            .center_y()
                            .child(
                                text(field(item, "name"))
                                    .font(k.ty.ui_medium)
                                    .color(k.c.text_base)
                                    .wrap()
                                    .label(field(item, "name")),
                            )
                            .child(widgets::status_badge(
                                &field(item, "kind"),
                                Status::Active.color(k),
                                k,
                            ))
                            .child(col().grow(1.0))
                            .child(
                                Button::new("Open")
                                    .variant(ButtonVariant::Neutral)
                                    .control_size(ControlSize::Small)
                                    .on_press(move |s: &mut App| s.open_entity(&id.to_string()))
                                    .build(k)
                                    .key(format!("open-{id}")),
                            ),
                    );
                    if !summary.is_empty() {
                        card =
                            card.child(text(summary).font(k.ty.small).color(k.c.text_muted).wrap());
                    }
                    Card::new().child(card).build(k).key(format!("entity{id}"))
                })
                .collect::<Vec<_>>()
        })
}
