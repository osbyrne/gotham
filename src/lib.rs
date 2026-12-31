pub mod browser;
pub mod vision;

pub mod analysis;
pub mod bucket;
pub mod calendar;
pub mod cli;
pub mod connectors;
pub mod decision;
pub mod health;
pub mod intel;
pub mod library;
pub mod mcp;
pub mod ontology;
pub mod store;
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub struct Workspace {
    pub home: PathBuf,
    pub(crate) db: PathBuf,
}

#[derive(Debug)]
pub enum PlanError {
    Conflict,
    Unavailable,
    Invalid,
}

impl PlanError {
    pub fn message(&self) -> &'static str {
        match self {
            Self::Conflict => "conflict",
            Self::Unavailable => "Database unavailable",
            Self::Invalid => "Could not save. Check the fields and try again.",
        }
    }
}

impl Workspace {
    pub fn data_dir(&self) -> PathBuf {
        self.db
            .parent()
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
    }
    pub fn meals_dir(&self) -> PathBuf {
        self.data_dir().join("meals")
    }
    pub fn activity_path(&self) -> PathBuf {
        self.db.with_file_name("activity.sqlite")
    }

    pub fn sync_bucket(&self, source: &str) -> anyhow::Result<Vec<bucket::SyncSummary>> {
        bucket::sync_source(self, source)
    }

    pub fn generate_brief(
        &self,
        period_days: i64,
        persist: bool,
    ) -> anyhow::Result<serde_json::Value> {
        analysis::generate_brief(&mut store::open(&self.db)?, period_days, persist)
    }

    pub fn list_reports(&self, limit: i64) -> anyhow::Result<Vec<serde_json::Value>> {
        analysis::list_reports(&store::open(&self.db)?, limit)
    }

    pub fn query_readonly_sql(&self, sql: &str, limit: i64) -> anyhow::Result<serde_json::Value> {
        analysis::run_readonly_sql(&self.db, sql, limit)
    }

    pub fn bucket_stats(&self) -> anyhow::Result<serde_json::Value> {
        bucket::stats(&store::open(&self.db)?)
    }

    pub fn search_bucket(
        &self,
        query: &bucket::SearchQuery,
    ) -> anyhow::Result<Vec<serde_json::Value>> {
        bucket::search_events(&store::open(&self.db)?, query)
    }

    pub fn ingest_bucket_event(&self, input: &bucket::EventInput) -> anyhow::Result<i64> {
        bucket::ingest_event(&store::open(&self.db)?, input)
    }

    pub fn bucket_timeline(
        &self,
        start_ts: i64,
        end_ts: i64,
        sources: &[String],
        limit: i64,
    ) -> anyhow::Result<Vec<serde_json::Value>> {
        bucket::timeline(&store::open(&self.db)?, start_ts, end_ts, sources, limit)
    }

    pub fn upsert_entity(&self, input: &ontology::EntityInput) -> anyhow::Result<i64> {
        ontology::upsert_entity(&mut store::open(&self.db)?, input)
    }

    pub fn list_entities(
        &self,
        kind: Option<&str>,
        query: Option<&str>,
        limit: i64,
    ) -> anyhow::Result<Vec<serde_json::Value>> {
        ontology::list_entities(&store::open(&self.db)?, kind, query, limit)
    }

    pub fn get_entity(&self, id_or_name: &str) -> anyhow::Result<Option<serde_json::Value>> {
        ontology::get_entity(&store::open(&self.db)?, id_or_name)
    }

    pub fn link_entities(&self, input: &ontology::EdgeInput) -> anyhow::Result<i64> {
        ontology::link_entities(&store::open(&self.db)?, input)
    }

    pub fn link_event_entity(&self, input: &ontology::EventEntityLink) -> anyhow::Result<()> {
        ontology::link_event_entity(&store::open(&self.db)?, input)
    }

    pub fn record_commitment(&self, input: &ontology::CommitmentInput) -> anyhow::Result<i64> {
        ontology::record_commitment(&store::open(&self.db)?, input)
    }

    pub fn update_commitment_status(
        &self,
        id: i64,
        status: &str,
        notes: Option<&str>,
    ) -> anyhow::Result<serde_json::Value> {
        ontology::update_commitment_status(&store::open(&self.db)?, id, status, notes)
    }

    pub fn list_commitments(
        &self,
        status: Option<&str>,
        entity_id: Option<i64>,
        limit: i64,
    ) -> anyhow::Result<Vec<serde_json::Value>> {
        ontology::list_commitments(&store::open(&self.db)?, status, entity_id, limit)
    }

    pub fn propose_decision(
        &self,
        input: &decision::DecisionInput,
    ) -> anyhow::Result<serde_json::Value> {
        decision::propose_or_execute(&mut store::open(&self.db)?, input)
    }

    pub fn approve_decision(
        &self,
        id: i64,
        feedback: Option<&str>,
    ) -> anyhow::Result<serde_json::Value> {
        decision::approve(&mut store::open(&self.db)?, id, feedback)
    }

    pub fn reject_decision(
        &self,
        id: i64,
        feedback: Option<&str>,
    ) -> anyhow::Result<serde_json::Value> {
        decision::reject(&mut store::open(&self.db)?, id, feedback)
    }

    pub fn undo_decision(
        &self,
        id: i64,
        feedback: Option<&str>,
    ) -> anyhow::Result<serde_json::Value> {
        decision::undo(&mut store::open(&self.db)?, id, feedback)
    }

    pub fn list_decisions(
        &self,
        status: Option<&str>,
        limit: i64,
    ) -> anyhow::Result<Vec<serde_json::Value>> {
        decision::list_decisions(&store::open(&self.db)?, status, limit)
    }

    pub fn decision_stats(&self) -> anyhow::Result<serde_json::Value> {
        decision::policy_stats(&store::open(&self.db)?)
    }

    pub fn bootstrap_ontology(&self) -> anyhow::Result<ontology::BootstrapSummary> {
        ontology::bootstrap_from_bucket(&mut store::open(&self.db)?)
    }

    pub fn clear_activity_history(&self) -> anyhow::Result<()> {
        let mut db = store::open(&self.db)?;
        db.execute(
            "ATTACH DATABASE ? AS recorder",
            [self
                .activity_path()
                .to_str()
                .ok_or_else(|| anyhow::anyhow!("Invalid activity path"))?],
        )?;
        db.execute_batch("PRAGMA secure_delete=ON;")?;
        let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        tx.execute("DELETE FROM recorder.events", [])?;
        tx.execute(
            "DELETE FROM event WHERE source='mac_activity' AND external_id GLOB 'mac:[0-9]*'",
            [],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn plan(&self, input: store::Request) -> Result<serde_json::Value, PlanError> {
        let mut db = store::open(&self.db).map_err(|_| PlanError::Unavailable)?;
        store::handle(&mut db, input).map_err(|error| {
            if error.is::<store::RevisionConflict>() {
                PlanError::Conflict
            } else {
                eprintln!("Plan error: {error}");
                PlanError::Invalid
            }
        })
    }

    pub fn calendar(&self, input: calendar::Request) -> Result<serde_json::Value, PlanError> {
        let mut db = store::open(&self.db).map_err(|_| PlanError::Unavailable)?;
        calendar::handle(&mut db, input).map_err(|error| {
            eprintln!("Calendar error: {error}");
            PlanError::Invalid
        })
    }

    pub fn open() -> anyhow::Result<Self> {
        let home = PathBuf::from(
            std::env::var_os("HOME").ok_or_else(|| anyhow::anyhow!("No home directory"))?,
        );
        let data = std::env::var_os("GOTHAM_DATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".gotham"));
        Self::open_at(&data)
    }

    /// Opens (creating if needed) this workspace's database inside `dir`.
    pub fn open_at(dir: &Path) -> anyhow::Result<Self> {
        use std::os::unix::fs::DirBuilderExt;
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)?;
        let db = dir.join("gotham.sqlite");
        store::open(&db)?;
        Ok(Self {
            home: dir.to_path_buf(),
            db,
        })
    }
}

#[cfg(test)]
fn test_workspace() -> anyhow::Result<Workspace> {
    let home = std::env::temp_dir().join(format!("gotham-test-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&home)?;
    let db = home.join("gotham.sqlite");
    store::open(&db)?;
    Ok(Workspace { home, db })
}
