//! Detail pane bodies, one per sidebar tab.

use rune::{El, col, row, text};
use rune_kit::Kit;

use super::state::{App, Tab};

fn hint(message: &str, k: &Kit) -> El {
    col().w_full().h_full().center().child(
        text(message.to_owned())
            .font(k.ty.ui)
            .color(k.c.text_muted)
            .wrap(),
    )
}

fn inbox(s: &App, k: &Kit) -> El {
    let Some(plan) = &s.plan else {
        let message = if s.loading {
            "Loading plan…"
        } else {
            "No plan loaded"
        };
        return hint(message, k);
    };
    let day = plan["day"].as_str().unwrap_or("");
    let mut list = col().w_full().gap(6.0);
    if let Some(tasks) = plan["tasks"].as_array() {
        for (i, task) in tasks.iter().enumerate() {
            let title = task["title"].as_str().unwrap_or("").to_owned();
            let project = task["project"].as_str().unwrap_or("").to_owned();
            list = list.child(
                row()
                    .w_full()
                    .gap(10.0)
                    .center_y()
                    .key(format!("task-{i}"))
                    .child(
                        col().grow(1.0).child(
                            text(title.clone())
                                .font(k.ty.ui)
                                .color(k.c.text_base)
                                .wrap()
                                .label(title),
                        ),
                    )
                    .child(
                        text(project.clone())
                            .font(k.ty.small)
                            .color(k.c.text_muted)
                            .label(project),
                    ),
            );
        }
    }
    col()
        .w_full()
        .h_full()
        .gap(12.0)
        .child(
            text(format!("Plan for {day}"))
                .font(k.ty.body_medium)
                .color(k.c.text_base)
                .key("inbox-heading")
                .label(format!("Plan for {day}")),
        )
        .child(list)
}

pub fn body(s: &App, k: &Kit) -> El {
    let mut pane = col().key("pane").w_full().h_full().padding(24.0).gap(12.0);
    if let Some(error) = &s.error {
        pane = pane.child(
            text(error.clone())
                .font(k.ty.small)
                .color(k.c.text_muted)
                .wrap()
                .key("error"),
        );
    }
    pane.child(match s.tab {
        Tab::Inbox => inbox(s, k),
        _ => hint(
            &format!("{} is moving to the Rust frontend.", s.tab.title()),
            k,
        ),
    })
}
