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
use super::settings;
use super::sql;
use super::state::{App, Tab};

pub fn body(s: &App, k: &Kit) -> El {
    let gap = if s.compact { 10.0 } else { 16.0 };
    let mut pane = col().key("pane").w_full().h_full().gap(gap);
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
        Tab::Settings => settings::body(s, k),
    })
}
