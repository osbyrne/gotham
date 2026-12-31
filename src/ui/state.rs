//! Desktop app state: tab selection plus snapshots loaded off the UI thread through `Latest`.

use gotham::{Workspace, intel};
use rune::{Latest, TextEdit, Waker};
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
    pub const ALL: [Tab; 8] = [
        Tab::Inbox,
        Tab::Plan,
        Tab::Events,
        Tab::Sql,
        Tab::Ontology,
        Tab::Dossier,
        Tab::Calendar,
        Tab::Health,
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

/// Commitment directions, as the worker accepts them.
pub const DIRECTIONS: [&str; 3] = ["outbound", "inbound", "mutual"];
/// Brief periods, in days.
pub const PERIODS: [i64; 3] = [1, 7, 30];

pub struct App {
    /// The workspace backend. Absent in headless tests, which inject snapshots directly.
    pub ws: Option<Workspace>,
    pub sidebar: PaneState,
    pub tab: Tab,
    /// Requests in flight; the composer and action buttons disable while any is pending.
    pub pending: usize,
    pub error: Option<String>,
    /// The inbox: `stats`, `proposed`, `commitments`, `reports`, `recent_decisions`.
    pub overview: Option<serde_json::Value>,
    /// The plan: `day`, `week`, `plan`, `projects`, `tasks`, `reviews`, `progress`, `proposals`.
    pub plan: Option<serde_json::Value>,
    /// Evidence events for the expanded decision.
    pub evidence: Option<serde_json::Value>,
    /// Which card is expanded (`brief12`, `decision34`).
    pub expanded: Option<String>,
    pub statement: TextEdit,
    pub notes: TextEdit,
    pub direction: usize,
    pub feedback: TextEdit,
    pub period: usize,
    pub task_title: TextEdit,
    pub task_project: TextEdit,
    pub task_minutes: TextEdit,
    latest: Latest<(&'static str, Result<serde_json::Value, String>)>,
}

impl App {
    /// A bare state with no backend: what headless tests and the pre-init placeholder build.
    pub fn headless() -> Self {
        Self {
            ws: None,
            sidebar: PaneState::new(240.0).range(190.0, 360.0),
            tab: Tab::Inbox,
            pending: 0,
            error: None,
            overview: None,
            plan: None,
            evidence: None,
            expanded: None,
            statement: TextEdit::new(""),
            notes: TextEdit::new(""),
            direction: 0,
            feedback: TextEdit::new(""),
            period: 0,
            task_title: TextEdit::new(""),
            task_project: TextEdit::new(""),
            task_minutes: TextEdit::new(""),
            latest: Latest::default(),
        }
    }

    pub fn with_workspace(ws: Workspace, _services: bool, _capture: bool) -> Self {
        let mut app = Self {
            ws: Some(ws),
            ..Self::headless()
        };
        app.refresh_tab();
        app
    }

    pub fn attach_waker(&self, waker: Waker) {
        self.latest.set_waker(waker);
    }

    pub fn busy(&self) -> bool {
        self.pending > 0
    }

    fn intel(&mut self, tag: &'static str, cmd: intel::IntelCommand) {
        let Some(ws) = self.ws.clone() else { return };
        self.pending += 1;
        self.latest.request(tag, move |tag| {
            (tag, intel::handle(&ws, cmd).map_err(|e| e.to_string()))
        });
    }

    fn plan_req(&mut self, tag: &'static str, request: serde_json::Value) {
        let Some(ws) = self.ws.clone() else { return };
        self.pending += 1;
        self.latest.request(tag, move |_| {
            let reply = serde_json::from_value::<gotham::store::Request>(request)
                .map_err(|e| e.to_string())
                .and_then(|request| ws.plan(request).map_err(|e| e.message().to_owned()));
            ("plan", reply)
        });
    }

    /// The current plan revision, required by every plan write.
    fn plan_revision(&self) -> Option<i64> {
        self.plan.as_ref()?["plan"]["revision"].as_i64()
    }

    /// Refreshes the snapshot the active tab shows.
    pub fn refresh_tab(&mut self) {
        match self.tab {
            Tab::Inbox => self.refresh_overview(),
            Tab::Plan => self.refresh_plan(),
            _ => {}
        }
    }

    pub fn refresh_overview(&mut self) {
        self.intel("overview", intel::IntelCommand::Overview);
    }

    pub fn refresh_plan(&mut self) {
        self.plan_req("plan", serde_json::json!({"op": "read"}));
    }

    /// The toolbar's refresh action: also reloads evidence for an expanded card.
    pub fn refresh(&mut self) {
        self.evidence = None;
        self.refresh_tab();
    }

    /// Records a commitment from the composer, then reloads the inbox.
    pub fn submit_commitment(&mut self) {
        let statement = self.statement.text.trim().to_owned();
        if statement.is_empty() {
            return;
        }
        let notes = self.notes.text.trim().to_owned();
        let direction = DIRECTIONS[self.direction % DIRECTIONS.len()].to_owned();
        self.statement = TextEdit::new("");
        self.notes = TextEdit::new("");
        self.intel(
            "mutate",
            intel::IntelCommand::RecordCommitment {
                statement,
                direction: Some(direction),
                counterparty_entity_id: None,
                project_entity_id: None,
                due_at: None,
                notes: (!notes.is_empty()).then_some(notes),
            },
        );
    }

    pub fn decision_action(&mut self, op: &'static str, id: i64) {
        let feedback = self.feedback.text.trim().to_owned();
        self.feedback = TextEdit::new("");
        self.expanded = None;
        let cmd = match op {
            "approve" => intel::IntelCommand::ApproveDecision {
                id,
                feedback: (!feedback.is_empty()).then_some(feedback),
            },
            "reject" => intel::IntelCommand::RejectDecision {
                id,
                feedback: (!feedback.is_empty()).then_some(feedback),
            },
            _ => intel::IntelCommand::UndoDecision { id, feedback: None },
        };
        self.intel("mutate", cmd);
    }

    pub fn update_commitment(&mut self, id: i64, status: &str) {
        self.intel(
            "mutate",
            intel::IntelCommand::UpdateCommitment {
                id,
                status: status.to_owned(),
                notes: None,
            },
        );
    }

    pub fn load_evidence(&mut self, ids: Vec<i64>) {
        self.intel("evidence", intel::IntelCommand::GetEvents { ids });
    }

    pub fn sync_local(&mut self) {
        self.intel(
            "mutate",
            intel::IntelCommand::Sync {
                source: None,
                bootstrap_ontology: None,
            },
        );
    }

    pub fn create_brief(&mut self) {
        let period_days = PERIODS[self.period % PERIODS.len()];
        self.intel(
            "brief",
            intel::IntelCommand::Brief {
                period_days: Some(period_days),
                persist: Some(true),
            },
        );
    }

    /// One plan task action (`start`, `pause`, `later`, `restore`, `done`, `delete`).
    pub fn task_action(&mut self, id: i64, action: &str) {
        let Some(revision) = self.plan_revision() else {
            return;
        };
        self.plan_req(
            "plan-write",
            serde_json::json!({"op": "action", "id": id, "action": action, "revision": revision}),
        );
    }

    /// Saves a new task from the plan composer.
    pub fn submit_task(&mut self) {
        let title = self.task_title.text.trim().to_owned();
        if title.is_empty() {
            return;
        }
        let Some(revision) = self.plan_revision() else {
            return;
        };
        let project = {
            let p = self.task_project.text.trim().to_owned();
            if p.is_empty() {
                "General".to_owned()
            } else {
                p
            }
        };
        let minutes = self
            .task_minutes
            .text
            .trim()
            .parse::<i64>()
            .unwrap_or(30)
            .max(1);
        self.task_title = TextEdit::new("");
        self.task_minutes = TextEdit::new("");
        self.plan_req(
            "plan-write",
            serde_json::json!({
                "op": "save",
                "revision": revision,
                "task": {
                    "id": null, "title": title, "project": project, "notes": "",
                    "minutes": minutes, "due": null, "priority": false,
                    "decision": false, "external_id": null, "source": "Local",
                }
            }),
        );
    }

    pub fn toggle_expanded(&mut self, key: &str) {
        self.expanded = if self.expanded.as_deref() == Some(key) {
            None
        } else {
            Some(key.to_owned())
        };
        if self.expanded.is_none() {
            self.evidence = None;
        }
    }

    /// Drains one landed answer. Returns true when visible state changed.
    pub fn poll(&mut self, tx: &mut rune::Tx) -> bool {
        let Some((tag, reply)) = self.latest.take() else {
            return false;
        };
        self.pending = self.pending.saturating_sub(1);
        let mut changed = true;
        match (tag, reply) {
            ("overview", Ok(value)) => self.overview = Some(value),
            ("plan", Ok(value)) | ("plan-write", Ok(value)) => self.plan = Some(value),
            ("evidence", Ok(value)) => self.evidence = Some(value),
            ("brief", Ok(_)) | ("mutate", Ok(_)) => {
                // A mutation or generated brief: reload what the active tab shows.
                self.refresh_tab();
            }
            (_, Err(message)) => self.error = Some(message),
            _ => changed = false,
        }
        tx.instant();
        changed
    }
}
