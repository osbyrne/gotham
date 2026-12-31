//! Desktop app state: tab selection and snapshots loaded off the UI thread through `Latest`.

use gotham::Workspace;
use rune::{Latest, Waker};
use rune_kit::shell::PaneState;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    Inbox,
    Plan,
    Events,
    Sql,
    Ontology,
    Dossier,
    Calendar,
    Health,
    Settings,
}

impl Tab {
    pub const ALL: [Tab; 9] = [
        Tab::Inbox,
        Tab::Plan,
        Tab::Events,
        Tab::Sql,
        Tab::Ontology,
        Tab::Dossier,
        Tab::Calendar,
        Tab::Health,
        Tab::Settings,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Tab::Inbox => "Inbox",
            Tab::Plan => "Plan",
            Tab::Events => "Events",
            Tab::Sql => "SQL",
            Tab::Ontology => "Ontology",
            Tab::Dossier => "Dossier",
            Tab::Calendar => "Calendar",
            Tab::Health => "Health",
            Tab::Settings => "Settings",
        }
    }
}

pub struct App {
    /// The workspace backend. Absent in headless tests, which inject snapshots directly.
    pub ws: Option<Workspace>,
    pub sidebar: PaneState,
    pub tab: Tab,
    pub loading: bool,
    pub error: Option<String>,
    /// Snapshot of the plan read reply (`day`, `week`, `projects`, `tasks`, ...).
    pub plan: Option<serde_json::Value>,
    latest: Latest<(&'static str, Result<serde_json::Value, String>)>,
}

impl App {
    /// A bare state with no backend: what headless tests and the pre-init placeholder build.
    pub fn headless() -> Self {
        Self {
            ws: None,
            sidebar: PaneState::new(240.0).range(190.0, 360.0),
            tab: Tab::Inbox,
            loading: false,
            error: None,
            plan: None,
            latest: Latest::default(),
        }
    }

    pub fn with_workspace(ws: Workspace, _services: bool, _capture: bool) -> Self {
        let mut app = Self {
            ws: Some(ws),
            ..Self::headless()
        };
        app.refresh_plan();
        app
    }

    pub fn attach_waker(&self, waker: Waker) {
        self.latest.set_waker(waker);
    }

    /// Requests a fresh plan snapshot on the task pool; `poll` applies the answer.
    pub fn refresh_plan(&mut self) {
        let Some(ws) = self.ws.clone() else { return };
        self.loading = true;
        self.error = None;
        self.latest.request("plan", move |_| {
            let reply = serde_json::from_str::<gotham::store::Request>(r#"{"op":"read"}"#)
                .map_err(|e| e.to_string())
                .and_then(|request| ws.plan(request).map_err(|e| e.message().to_owned()));
            ("plan", reply)
        });
    }

    /// Refreshes everything the current tab shows.
    pub fn refresh(&mut self) {
        match self.tab {
            Tab::Inbox | Tab::Plan => self.refresh_plan(),
            _ => {}
        }
    }

    /// Drains one landed answer. Returns true when visible state changed.
    pub fn poll(&mut self, tx: &mut rune::Tx) -> bool {
        let Some((tag, reply)) = self.latest.take() else {
            return false;
        };
        self.loading = false;
        match (tag, reply) {
            ("plan", Ok(value)) => {
                self.plan = Some(value);
                tx.instant();
                true
            }
            (_, Err(message)) => {
                self.error = Some(message);
                true
            }
            _ => false,
        }
    }
}
