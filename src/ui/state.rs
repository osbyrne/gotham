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
    pub ev_query: TextEdit,
    pub ev_source: TextEdit,
    pub ev_kind: TextEdit,
    pub ev_days: TextEdit,
    pub events: Option<serde_json::Value>,
    pub sql: TextEdit,
    pub sql_result: Option<serde_json::Value>,
    pub calendar: Option<serde_json::Value>,
    pub calendar_offset: i64,
    pub health: Option<serde_json::Value>,
    pub ont_query: TextEdit,
    pub ont_kind: TextEdit,
    pub ont_entities: Option<serde_json::Value>,
    pub ont_adding: bool,
    pub ent_kind: TextEdit,
    pub ent_name: TextEdit,
    pub ent_summary: TextEdit,
    pub selected_entity: String,
    pub dossier: Option<serde_json::Value>,
    pub link_to: TextEdit,
    pub link_relation: TextEdit,
    pub link_notes: TextEdit,
    pub appearance: usize,
    pub compact: bool,
    pub connectors: Option<serde_json::Value>,
    pub expanded_provider: Option<String>,
    pub auth_token: bool,
    pub client_id: TextEdit,
    pub client_secret: TextEdit,
    pub access_token: TextEdit,
    pub account_label: TextEdit,
    pub updates: Option<serde_json::Value>,
    /// The activity recorder thread, when capture or desktop services are enabled.
    pub activity: Option<crate::ui::services::ActivityWorker>,
    pub capture_on: bool,
    pub titles_on: bool,
    pub titles_trusted: bool,
    pub capture_failed: bool,
    pub pending_clear: bool,
    pub login_enabled: Option<bool>,
    pub syncing: bool,
    /// Set when the updater helper has taken over and Gotham should quit.
    pub restart: bool,
    activity_replies: Option<std::sync::mpsc::Receiver<serde_json::Value>>,
    pending_login: Option<i64>,
    tray_ready: bool,
    last_sample: Option<std::time::Instant>,
    tray_state: (bool, bool),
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
            ev_query: TextEdit::new(""),
            ev_source: TextEdit::new(""),
            ev_kind: TextEdit::new(""),
            ev_days: TextEdit::new(""),
            events: None,
            sql: TextEdit::new(""),
            sql_result: None,
            calendar: None,
            calendar_offset: 0,
            health: None,
            ont_query: TextEdit::new(""),
            ont_kind: TextEdit::new(""),
            ont_entities: None,
            ont_adding: false,
            ent_kind: TextEdit::new(""),
            ent_name: TextEdit::new(""),
            ent_summary: TextEdit::new(""),
            selected_entity: String::new(),
            dossier: None,
            link_to: TextEdit::new(""),
            link_relation: TextEdit::new(""),
            link_notes: TextEdit::new(""),
            appearance: 0,
            compact: false,
            connectors: None,
            expanded_provider: None,
            auth_token: true,
            client_id: TextEdit::new(""),
            client_secret: TextEdit::new(""),
            access_token: TextEdit::new(""),
            account_label: TextEdit::new(""),
            updates: None,
            activity: None,
            capture_on: false,
            titles_on: false,
            titles_trusted: false,
            capture_failed: false,
            pending_clear: false,
            login_enabled: None,
            syncing: false,
            restart: false,
            activity_replies: None,
            pending_login: None,
            tray_ready: false,
            last_sample: None,
            tray_state: (false, false),
            latest: Latest::default(),
        }
    }

    pub fn with_workspace(ws: Workspace, services: bool, capture: bool) -> Self {
        let mut app = Self {
            ws: Some(ws),
            ..Self::headless()
        };
        if (services || capture)
            && let Some(ws) = app.ws.clone()
            && let Ok((worker, replies)) = crate::ui::services::ActivityWorker::start(ws, capture)
        {
            app.activity = Some(worker);
            app.activity_replies = Some(replies);
            crate::ui::macos::observe_activity();
            app.titles_trusted = crate::ui::macos::titles_available();
        }
        app.refresh_tab();
        app
    }

    /// Toggles open-at-login through the host shim.
    pub fn toggle_login_item(&mut self) {
        self.pending_login = Some(if self.login_enabled.unwrap_or(false) {
            0
        } else {
            1
        });
    }

    /// Starts or pauses foreground activity capture.
    pub fn toggle_capture(&mut self) {
        if let Some(worker) = &self.activity {
            worker.change(if self.capture_on { "pause" } else { "start" });
        }
    }

    /// Toggles reading window titles for captured events.
    pub fn toggle_titles(&mut self) {
        if let Some(worker) = &self.activity {
            worker.change(if self.titles_on {
                "titles-off"
            } else {
                "titles-on"
            });
        }
    }

    /// Clears all recorded activity history after the two-step confirmation.
    pub fn clear_activity(&mut self) {
        if !self.pending_clear {
            self.pending_clear = true;
            return;
        }
        self.pending_clear = false;
        if let Some(worker) = &self.activity {
            worker.change("clear");
        }
    }

    /// Opens the Accessibility pane of System Settings.
    pub fn open_accessibility_settings(&mut self) {
        crate::ui::macos::open_accessibility();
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
            Tab::Events => self.search_events(),
            Tab::Calendar => self.load_calendar(),
            Tab::Health => self.load_health(),
            Tab::Ontology => self.search_entities(),
            Tab::Dossier => self.open_entity(&self.selected_entity.clone()),
            Tab::Settings => self.load_connectors(),
            Tab::Sql => {}
        }
    }

    /// Runs the events search from the Events filters.
    pub fn search_events(&mut self) {
        let query = self.ev_query.text.trim().to_owned();
        let source = self.ev_source.text.trim().to_owned();
        let kind = self.ev_kind.text.trim().to_owned();
        let days = self.ev_days.text.trim().parse::<i64>().ok();
        let start_ts = match days {
            None => None,
            Some(d) if (1..=36_500).contains(&d) => Some(now_unix() - d * 86_400),
            Some(_) => {
                self.error = Some("Use a whole number of days from 1 to 36500.".to_owned());
                return;
            }
        };
        self.intel(
            "search",
            intel::IntelCommand::Search {
                query: (!query.is_empty()).then_some(query),
                source: (!source.is_empty()).then_some(source),
                kind: (!kind.is_empty()).then_some(kind),
                start_ts,
                end_ts: None,
                limit: Some(100),
            },
        );
    }

    /// Runs the read-only SQL query from the SQL editor.
    pub fn run_sql(&mut self) {
        let sql = self.sql.text.trim().to_owned();
        if sql.is_empty() {
            return;
        }
        self.intel(
            "sql",
            intel::IntelCommand::QuerySql {
                sql,
                limit: Some(100),
            },
        );
    }

    /// Loads one week of calendar entries around the week offset.
    pub fn load_calendar(&mut self) {
        let Some(ws) = self.ws.clone() else { return };
        let start = week_start(self.calendar_offset);
        self.pending += 1;
        self.latest.request("calendar", move |_| {
            let request = serde_json::from_value::<gotham::calendar::Request>(serde_json::json!({
                "op": "read", "start": start, "end": start + 604_800,
            }))
            .map_err(|e| e.to_string())
            .and_then(|request| ws.calendar(request).map_err(|e| e.message().to_owned()));
            ("calendar", request)
        });
    }

    pub fn shift_calendar(&mut self, days: i64) {
        self.calendar_offset += days;
        self.load_calendar();
    }

    /// Loads the sleep, meals, and activity health record.
    pub fn load_health(&mut self) {
        let Some(ws) = self.ws.clone() else { return };
        self.pending += 1;
        self.latest.request("health", move |_| {
            ("health", ws.health_records().map_err(|e| e.to_string()))
        });
    }

    /// Loads the connector list and their local sync state.
    pub fn load_connectors(&mut self) {
        let Some(ws) = self.ws.clone() else { return };
        self.pending += 1;
        self.latest.request("connectors", move |_| {
            let reply = rune::task::block_on(gotham::connectors::handle(
                &ws,
                gotham::connectors::ConnectorCommand::List,
            ))
            .map_err(|e| e.to_string());
            ("connectors", reply)
        });
    }

    fn connector_cmd(&mut self, cmd: gotham::connectors::ConnectorCommand) {
        let Some(ws) = self.ws.clone() else { return };
        self.pending += 1;
        self.latest.request("connector-cmd", move |_| {
            let reply = rune::task::block_on(gotham::connectors::handle(&ws, cmd))
                .map_err(|e| e.to_string());
            ("connector-cmd", reply)
        });
    }

    /// Configures a provider's OAuth app credentials and opens the browser.
    pub fn configure_connector(&mut self, provider: &str) {
        let client_id = self.client_id.text.trim().to_owned();
        if client_id.is_empty() {
            self.error = Some("Enter the OAuth client ID.".to_owned());
            return;
        }
        let client_secret = self.client_secret.text.trim().to_owned();
        self.client_secret = TextEdit::new("");
        self.expanded_provider = None;
        self.connector_cmd(gotham::connectors::ConnectorCommand::Configure {
            provider: provider.to_owned(),
            client_id,
            client_secret: (!client_secret.is_empty()).then_some(client_secret),
        });
        self.connector_cmd(gotham::connectors::ConnectorCommand::StartAuth {
            provider: provider.to_owned(),
        });
        self.load_connectors();
    }

    /// Connects a provider with a personal access token.
    pub fn connect_with_token(&mut self, provider: &str) {
        let access_token = self.access_token.text.trim().to_owned();
        if access_token.is_empty() {
            self.error = Some("Enter a personal access token.".to_owned());
            return;
        }
        let account_label = self.account_label.text.trim().to_owned();
        self.access_token = TextEdit::new("");
        self.expanded_provider = None;
        self.connector_cmd(gotham::connectors::ConnectorCommand::SetToken {
            provider: provider.to_owned(),
            access_token,
            account_label: (!account_label.is_empty()).then_some(account_label),
        });
        self.load_connectors();
    }

    pub fn connector_action(&mut self, provider: &str, op: &str) {
        let cmd = match op {
            "sync" => gotham::connectors::ConnectorCommand::Sync {
                provider: provider.to_owned(),
            },
            "disconnect" => gotham::connectors::ConnectorCommand::Disconnect {
                provider: provider.to_owned(),
            },
            _ => gotham::connectors::ConnectorCommand::StartAuth {
                provider: provider.to_owned(),
            },
        };
        self.connector_cmd(cmd);
        self.load_connectors();
    }

    /// Expands one provider's setup drawer, prefilled from its current configuration.
    pub fn toggle_provider_setup(&mut self, provider: &str) {
        if self.expanded_provider.as_deref() == Some(provider) {
            self.expanded_provider = None;
            return;
        }
        self.expanded_provider = Some(provider.to_owned());
        let item = self
            .connectors
            .as_ref()
            .and_then(|c| c["providers"].as_array())
            .and_then(|list| {
                list.iter()
                    .find(|p| p["provider"].as_str() == Some(provider))
            })
            .cloned()
            .unwrap_or_default();
        self.auth_token = item["supports_manual_token"].as_bool().unwrap_or(false);
        self.client_id = TextEdit::new(field_of(&item, "client_id"));
        self.account_label = TextEdit::new(field_of(&item, "account_label"));
        self.access_token = TextEdit::new("");
        self.client_secret = TextEdit::new("");
    }

    /// Checks GitHub for a newer release.
    pub fn check_updates(&mut self) {
        self.pending += 1;
        self.latest.request("updates", move |_| {
            (
                "updates",
                crate::desktop::updates::handle(crate::desktop::updates::Action::Check)
                    .map_err(|e| e.to_string()),
            )
        });
    }

    /// Opens the Nix App Store updates view.
    pub fn open_nix_updates(&mut self) {
        self.pending += 1;
        self.latest.request("updates", move |_| {
            (
                "updates",
                crate::desktop::updates::handle(crate::desktop::updates::Action::Store)
                    .map_err(|e| e.to_string()),
            )
        });
    }

    /// Hands the update to the bundled helper; the app quits so it can install and relaunch.
    pub fn install_update(&mut self, version: &str) {
        let version = version.to_owned();
        self.pending += 1;
        self.latest.request("updates", move |_| {
            (
                "updates",
                crate::desktop::updates::handle(crate::desktop::updates::Action::Install {
                    version,
                })
                .map_err(|e| e.to_string()),
            )
        });
    }

    /// Opens a URL in the default browser, for developer settings and docs.
    pub fn open_url(&mut self, url: &str) {
        let _ = std::process::Command::new("/usr/bin/open")
            .arg(url)
            .status();
    }

    /// Searches entities for the Ontology tab.
    pub fn search_entities(&mut self) {
        let query = self.ont_query.text.trim().to_owned();
        let kind = self.ont_kind.text.trim().to_owned();
        self.intel(
            "entities",
            intel::IntelCommand::ListEntities {
                kind: (!kind.is_empty()).then_some(kind),
                query: (!query.is_empty()).then_some(query),
                limit: Some(100),
            },
        );
    }

    /// Saves the entity from the add-or-update form, then reloads the list.
    pub fn save_entity(&mut self) {
        let name = self.ent_name.text.trim().to_owned();
        let kind = self.ent_kind.text.trim().to_owned();
        if name.is_empty() || kind.is_empty() {
            self.error = Some("Enter a kind and a name.".to_owned());
            return;
        }
        let summary = self.ent_summary.text.trim().to_owned();
        self.ent_name = TextEdit::new("");
        self.ent_summary = TextEdit::new("");
        self.ont_adding = false;
        self.intel(
            "mutate",
            intel::IntelCommand::UpsertEntity {
                kind,
                name,
                aliases: vec![],
                summary: (!summary.is_empty()).then_some(summary),
                metadata: None,
            },
        );
    }

    /// Opens one entity's dossier by id or name.
    pub fn open_entity(&mut self, id_or_name: &str) {
        if id_or_name.is_empty() {
            return;
        }
        self.selected_entity = id_or_name.to_owned();
        self.dossier = None;
        self.intel(
            "entity",
            intel::IntelCommand::GetEntity {
                id_or_name: id_or_name.to_owned(),
            },
        );
    }

    /// Links the open entity to another by number.
    pub fn link_entity(&mut self) {
        let Ok(other) = self.link_to.text.trim().parse::<i64>() else {
            self.error = Some("Enter a different entity number.".to_owned());
            return;
        };
        let relation = self.link_relation.text.trim().to_owned();
        if other == 0 || other.to_string() == self.selected_entity {
            self.error = Some("Enter a different entity number.".to_owned());
            return;
        }
        if relation.is_empty() {
            self.error = Some("Enter a relationship.".to_owned());
            return;
        }
        let notes = self.link_notes.text.trim().to_owned();
        self.link_to = TextEdit::new("");
        self.link_relation = TextEdit::new("");
        self.link_notes = TextEdit::new("");
        self.intel(
            "mutate",
            intel::IntelCommand::LinkEntities {
                from_entity_id: self.selected_entity.parse().unwrap_or(0),
                to_entity_id: other,
                relation,
                confidence: None,
                evidence_event_id: None,
                notes: (!notes.is_empty()).then_some(notes),
            },
        );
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
            ("search", Ok(value)) => self.events = Some(value),
            ("sql", Ok(value)) => self.sql_result = Some(value),
            ("calendar", Ok(value)) => self.calendar = Some(value),
            ("health", Ok(value)) => self.health = Some(value),
            ("entity", Ok(value)) => self.dossier = Some(value),
            ("entities", Ok(value)) => self.ont_entities = Some(value),
            ("connectors", Ok(value)) | ("connector-cmd", Ok(value)) => {
                self.connectors = Some(value)
            }
            ("updates", Ok(value)) => {
                if value["restart"] == true {
                    self.restart = true;
                }
                self.updates = Some(value);
            }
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

/// Unix seconds for the start of the week window `offset` weeks from the current one,
/// three days back from midnight so the window spans the working week.
fn week_start(offset: i64) -> i64 {
    (now_unix() / 86_400 + offset - 3) * 86_400
}

/// How often the frontmost application is sampled while capture runs.
const SAMPLE_INTERVAL: std::time::Duration = std::time::Duration::from_secs(30);

/// Main-thread desktop services, run once per frame from the poll hook: tray menu actions,
/// workspace events, periodic sampling, login-item requests, and recorder replies.
pub fn poll_services(s: &mut App, tx: &mut rune::Tx) -> bool {
    let mut changed = false;
    if !s.tray_ready {
        s.tray_ready = crate::ui::macos::tray_init(&tray_icon_path());
    }
    loop {
        match crate::ui::macos::tray_poll() {
            crate::ui::macos::TRAY_NONE => break,
            crate::ui::macos::TRAY_OPEN => tx.unhide_app(),
            crate::ui::macos::TRAY_SYNC => {
                s.syncing = true;
                s.sync_local();
                changed = true;
            }
            crate::ui::macos::TRAY_TOGGLE_CAPTURE => s.toggle_capture(),
            crate::ui::macos::TRAY_QUIT => {
                crate::ui::macos::tray_shutdown();
                tx.quit();
                break;
            }
            _ => {}
        }
    }
    loop {
        let event = crate::ui::macos::poll_activity_event();
        if event < 0 {
            break;
        }
        if let Some(worker) = &s.activity {
            worker.tick(event as i32, None);
        }
    }
    if let Some(worker) = &s.activity {
        let due = s.last_sample.is_none_or(|t| t.elapsed() >= SAMPLE_INTERVAL);
        if due && s.capture_on {
            s.last_sample = Some(std::time::Instant::now());
            let mut buf = [0u8; 2048];
            if let Some(raw) = crate::ui::macos::sample_activity(s.titles_on, &mut buf)
                && let Ok(sample) = serde_json::from_str(&raw)
            {
                worker.tick(0, Some(sample));
            }
        }
    }
    if let Some(replies) = &s.activity_replies {
        while let Ok(status) = replies.try_recv() {
            s.capture_on = status["enabled"].as_bool().unwrap_or(false);
            s.titles_on = status["titles"].as_bool().unwrap_or(false);
            s.capture_failed = status["failed"].as_bool().unwrap_or(false);
            changed = true;
        }
    }
    if let Some(change) = s.pending_login.take() {
        s.login_enabled = Some(crate::ui::macos::login_item(change) == 1);
        changed = true;
    }
    let tray_state = (s.capture_on, s.syncing);
    if s.tray_ready && s.tray_state != tray_state {
        s.tray_state = tray_state;
        crate::ui::macos::tray_update(
            if s.capture_on {
                "Foreground capture on"
            } else {
                "Foreground capture off"
            },
            s.capture_on,
            s.syncing,
        );
    }
    changed
}

/// The tray icon: the bundle's Resources/menu.png, or the repo asset while running unbundled.
fn tray_icon_path() -> std::path::PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        let bundle = exe.parent().map(|d| d.join("../Resources/menu.png"));
        if let Some(path) = bundle.filter(|p| p.is_file()) {
            return path;
        }
    }
    std::path::PathBuf::from("assets/menu.png")
}

fn field_of(item: &serde_json::Value, key: &str) -> String {
    item[key].as_str().unwrap_or_default().to_owned()
}

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}
