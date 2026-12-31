//! Detail pane dispatch: one body per sidebar tab.

use rune::{El, col, text};
use rune_kit::Kit;

use super::calendar;
use super::dossier;
use super::events;
use super::health;
use super::inbox;
use super::ontology;
use super::plan;
use super::sql;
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
        Tab::Events => events::body(s, k),
        Tab::Sql => sql::body(s, k),
        Tab::Ontology => ontology::body(s, k),
        Tab::Dossier => dossier::body(s, k),
        Tab::Calendar => calendar::body(s, k),
        Tab::Health => health::body(s, k),
        Tab::Settings => hint("Settings is moving to the Rust frontend.", k),
    })
}
