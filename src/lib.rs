#[cfg(feature = "server")]
pub mod browser;
#[cfg(feature = "server")]
pub mod vision;

pub mod calendar;
pub mod health;
pub mod library;
pub mod store;
use std::path::PathBuf;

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
        use std::os::unix::fs::DirBuilderExt;
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&data)?;
        let db = data.join("gotham.sqlite");
        store::open(&db)?;
        Ok(Self { home, db })
    }
}
