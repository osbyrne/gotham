//! Detail pane dispatch: one body per sidebar tab.

use rune::{El, col, text};
use rune_kit::Kit;

use super::inbox;
use super::plan;
use super::state::{App, Tab};

fn hint(message: &str, k: &Kit) -> El {
    col().w_full().h_full().center().child(
        text(message.to_owned())
            .font(k.ty.ui)
            .color(k.c.text_muted)
            .wrap(),
    )
}

pub fn body(s: &App, k: &Kit) -> El {
    let mut pane = col().key("pane").w_full().h_full().gap(12.0);
    if let Some(error) = &s.error {
        pane = pane.child(
            text(error.clone())
                .font(k.ty.small)
                .color(k.c.danger.fg)
                .wrap()
                .key("error"),
        );
    }
    pane.child(match s.tab {
        Tab::Inbox => inbox::body(s, k),
        Tab::Plan => plan::body(s, k),
        _ => hint(
            &format!("{} is moving to the Rust frontend.", s.tab.title()),
            k,
        ),
    })
}
