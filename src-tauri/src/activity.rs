use rusqlite::{Connection, Result, params};
use serde_json::{Value, json};
use std::{
    ffi::{CStr, c_char},
    path::Path,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tauri::{
    Manager, State,
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
};

#[derive(Default, PartialEq, Debug)]
struct Sample {
    kind: String,
    app: String,
    bundle: String,
    title: String,
}

unsafe extern "C" {
    fn observe_activity(notify: extern "C" fn(i32));
    fn sample_activity(
        titles: bool,
        out: *mut std::ffi::c_void,
        receive: extern "C" fn(
            *mut std::ffi::c_void,
            *const c_char,
            *const c_char,
            *const c_char,
            *const c_char,
        ),
    );
    fn titles_available() -> bool;
    fn open_accessibility_settings() -> bool;
    fn login_item(change: i32) -> i32;
}

extern "C" fn receive(
    out: *mut std::ffi::c_void,
    kind: *const c_char,
    app: *const c_char,
    bundle: *const c_char,
    title: *const c_char,
) {
    // The native sampler calls synchronously with four borrowed, non-null UTF-8 strings.
    let string = |p| unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned();
    unsafe {
        *out.cast::<Sample>() = Sample {
            kind: string(kind),
            app: string(app),
            bundle: string(bundle),
            title: string(title).chars().take(300).collect(),
        }
    };
}

pub struct Recorder {
    db: Connection,
    last: Option<(i64, i64, Sample)>,
    sleeping: bool,
    away: bool,
    screen_off: bool,
    failed: bool,
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

impl Recorder {
    fn open(path: &Path) -> Result<Self> {
        let db = Connection::open(path)?;
        db.execute_batch("PRAGMA secure_delete=ON;
            CREATE TABLE IF NOT EXISTS settings(id INTEGER PRIMARY KEY CHECK(id=1),enabled INTEGER NOT NULL,titles INTEGER NOT NULL);
            INSERT OR IGNORE INTO settings VALUES(1,0,0);
            CREATE TABLE IF NOT EXISTS events(id INTEGER PRIMARY KEY AUTOINCREMENT,start INTEGER NOT NULL,end INTEGER NOT NULL,kind TEXT NOT NULL,app TEXT NOT NULL,bundle TEXT NOT NULL,title TEXT NOT NULL);
            CREATE INDEX IF NOT EXISTS events_end ON events(end);")?;
        Ok(Self {
            db,
            last: None,
            sleeping: false,
            away: false,
            screen_off: false,
            failed: false,
        })
    }

    fn settings(&self) -> Result<(bool, bool)> {
        self.db
            .query_row("SELECT enabled,titles FROM settings", [], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
    }

    fn record(&mut self, at: i64, sample: Sample) -> Result<()> {
        let tx = self.db.transaction()?;
        let mut extend = None;
        if let Some((id, prev, last)) = &self.last
            && (0..=15).contains(&(at - prev))
            && !matches!(last.kind.as_str(), "sleep" | "wake")
        {
            let changed = tx.execute(
                "UPDATE events SET end=? WHERE id=? AND end=?",
                params![at, id, prev],
            )?;
            if changed == 1 && last == &sample {
                extend = Some(*id);
            }
        }
        let id = if let Some(id) = extend {
            id
        } else {
            tx.execute(
                "INSERT INTO events(start,end,kind,app,bundle,title) VALUES(?,?,?,?,?,?)",
                params![at, at, sample.kind, sample.app, sample.bundle, sample.title],
            )?;
            tx.last_insert_rowid()
        };
        tx.commit()?;
        self.last = Some((id, at, sample));
        Ok(())
    }

    fn tick(&mut self, event: i32) -> Result<()> {
        let at = now();
        match event {
            1 => self.sleeping = true,
            2 => self.sleeping = false,
            3 => self.screen_off = true,
            4 => self.screen_off = false,
            5 => self.away = true,
            6 => self.away = false,
            _ => {}
        }
        let (enabled, titles) = self.settings()?;
        if !enabled {
            self.last = None;
            return Ok(());
        }
        if event == 1 || event == 2 {
            self.record(
                at,
                Sample {
                    kind: if event == 1 { "sleep" } else { "wake" }.into(),
                    ..Sample::default()
                },
            )?;
        }
        if self.sleeping {
            return Ok(());
        }
        let mut sample = Sample::default();
        if self.away || self.screen_off {
            sample.kind = "locked".into()
        } else {
            unsafe { sample_activity(titles, (&raw mut sample).cast(), receive) }
        }
        self.record(at, sample)
    }

    fn change(&mut self, action: &str) -> Result<()> {
        match action {
            "start" | "pause" => {
                self.db
                    .execute("UPDATE settings SET enabled=?", [action == "start"])?;
            }
            "titles-on" | "titles-off" => {
                self.db
                    .execute("UPDATE settings SET titles=?", [action == "titles-on"])?;
            }
            _ => return Err(rusqlite::Error::InvalidQuery),
        }
        self.reset_continuity();
        Ok(())
    }

    fn reset_continuity(&mut self) {
        self.last = None;
        self.failed = false;
    }

    fn report(&self, day: i64, until: i64) -> Result<Value> {
        let (enabled, titles) = self.settings()?;
        let mut query = self.db.prepare(
            "SELECT start,end,kind,app,bundle,title FROM events WHERE end>=? AND start<? ORDER BY id DESC",
        )?;
        let events=query.query_map([day,until],|r|Ok(json!({
            "start":r.get::<_,i64>(0)?,"end":r.get::<_,i64>(1)?,"kind":r.get::<_,String>(2)?,
            "app":r.get::<_,String>(3)?,"bundle":r.get::<_,String>(4)?,"title":r.get::<_,String>(5)?
        })))?.collect::<Result<Vec<_>>>()?;
        Ok(json!({"enabled":enabled,"titles":titles,"events":events,"failed":self.failed}))
    }
}

type Shared = Mutex<Recorder>;
static SIGNAL: OnceLock<mpsc::Sender<i32>> = OnceLock::new();
extern "C" fn notify(event: i32) {
    if let Some(tx) = SIGNAL.get() {
        let _ = tx.send(event);
    }
}

#[tauri::command]
pub fn accessibility_settings() -> Result<(), &'static str> {
    unsafe { open_accessibility_settings() }
        .then_some(())
        .ok_or("Could not open Accessibility settings.")
}

#[tauri::command(async)]
pub fn activity(
    state: State<'_, Shared>,
    workspace: State<'_, gotham::Workspace>,
    action: String,
    day: i64,
    until: i64,
) -> Result<Value, &'static str> {
    if !(1..=691200).contains(&until.saturating_sub(day)) {
        return Err("Invalid date");
    }
    let error = "Activity storage unavailable";
    let login = unsafe {
        login_item(match action.as_str() {
            "login-on" => 1,
            "login-off" => 0,
            _ => -1,
        })
    };
    if login < 0 && action.starts_with("login-") {
        return Err(
            "Check Gotham in System Settings → General → Login Items. Use the packaged Mac app.",
        );
    }
    let mut recorder = state.lock().map_err(|_| error)?;
    if action == "clear" {
        workspace.clear_activity_history().map_err(|_| error)?;
        recorder.reset_continuity();
    } else if !matches!(action.as_str(), "read" | "login-on" | "login-off") {
        recorder.change(&action).map_err(|_| error)?;
        notify(0);
    }
    let mut data = recorder.report(day, until).map_err(|_| error)?;
    data["login"] = json!(login == 1);
    data["trusted"] = json!(unsafe { titles_available() });
    Ok(data)
}

pub fn setup(app: &mut tauri::App) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open Gotham", true, None::<&str>)?;
    let sync = MenuItem::with_id(app, "sync", "Sync local", true, None::<&str>)?;
    let pause = MenuItem::with_id(app, "pause", "Pause capture", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Gotham", true, None::<&str>)?;
    let indicator = MenuItem::with_id(app, "status", "Checking capture…", false, None::<&str>)?;
    let menu = Menu::with_items(app, &[&indicator, &open, &sync, &pause, &quit])?;
    let sync_item = sync.clone();
    let syncing = Arc::new(AtomicBool::new(false));
    TrayIconBuilder::new()
        .icon_templated(tauri::include_image!("icons/menu.png"))
        .menu(&menu)
        .on_menu_event(move |app, event| match event.id.as_ref() {
            "open" => show(app),
            "sync" => {
                if !syncing.swap(true, Ordering::SeqCst) {
                    let _ = sync_item.set_enabled(false);
                    let _ = sync_item.set_text("Syncing local…");
                    let app_handle = app.clone();
                    let sync_item = sync_item.clone();
                    let syncing = Arc::clone(&syncing);
                    let workspace = app.state::<gotham::Workspace>().inner().clone();
                    tauri::async_runtime::spawn_blocking(move || {
                        let ok = workspace.sync_bucket("all").is_ok()
                            && workspace.bootstrap_ontology().is_ok();
                        let _ = sync_item.set_text(if ok {
                            "Sync local"
                        } else {
                            "Sync local (failed)"
                        });
                        let _ = sync_item.set_enabled(true);
                        syncing.store(false, Ordering::SeqCst);
                        if let Some(window) = app_handle.get_webview_window("main") {
                            let _ = window.eval(
                                "document.dispatchEvent(new CustomEvent('gotham:synced'))",
                            );
                        }
                    });
                }
            }
            "quit" => app.exit(0),
            "pause" => {
                if let Ok(mut recorder) = app.state::<Shared>().lock() {
                    if let Ok((on, _)) = recorder.settings() {
                        recorder.failed =
                            recorder.change(if on { "pause" } else { "start" }).is_err();
                    }
                    notify(0);
                }
            }
            _ => {}
        })
        .build(app)?;
    let handle = app.handle().clone();
    let (tx, rx) = mpsc::channel();
    SIGNAL.set(tx).unwrap();
    unsafe { observe_activity(notify) };
    std::thread::spawn(move || {
        let mut event = 0;
        let mut previous = None;
        loop {
            let status = {
                let state = handle.state::<Shared>();
                let mut recorder = state.lock().unwrap();
                recorder.failed = recorder.tick(event).is_err();
                recorder
                    .settings()
                    .map(|(on, _)| (on, recorder.failed))
                    .unwrap_or((false, true))
            };
            if previous != Some(status) {
                let _ = indicator.set_text(if status.1 {
                    "Capture error"
                } else if status.0 {
                    "Recording activity"
                } else {
                    "Capture paused"
                });
                let _ = pause.set_text(if status.0 {
                    "Pause capture"
                } else {
                    "Start capture"
                });
                previous = Some(status);
            }
            event = match rx.recv_timeout(Duration::from_secs(if status.0 { 5 } else { 60 })) {
                Ok(event) => event,
                Err(mpsc::RecvTimeoutError::Timeout) => 0,
                Err(_) => break,
            };
        }
    });
    Ok(())
}

pub fn show(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

pub fn init(
    workspace: &gotham::Workspace,
) -> std::result::Result<Shared, Box<dyn std::error::Error>> {
    let mut recorder = Recorder::open(&workspace.activity_path())?;
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(
        workspace.activity_path(),
        std::fs::Permissions::from_mode(0o600),
    )?;
    if std::env::args().any(|a| a == "--capture") {
        recorder.change("start")?;
    }
    Ok(Mutex::new(recorder))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample(kind: &str) -> Sample {
        Sample {
            kind: kind.into(),
            ..Default::default()
        }
    }
    #[test]
    fn splits_on_transition_gap_and_clock_reversal() -> Result<()> {
        let mut r = Recorder::open(Path::new(":memory:"))?;
        for (t, k) in [
            (10, "active"),
            (15, "active"),
            (17, "idle"),
            (22, "idle"),
            (200, "idle"),
            (190, "idle"),
        ] {
            r.record(t, sample(k))?;
        }
        let data = r.report(0, 250)?;
        let rows = data["events"].as_array().unwrap();
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[3]["end"], 17);
        assert_eq!(rows[2]["end"], 22);
        assert_eq!(rows[1]["end"], 200);
        assert_eq!(r.report(23, 180)?["events"], json!([]));
        Ok(())
    }
    #[test]
    fn pause_breaks_continuity() -> Result<()> {
        let mut r = Recorder::open(Path::new(":memory:"))?;
        assert_eq!(r.settings()?, (false, false));
        r.change("start")?;
        let at = now();
        r.record(at, sample("active"))?;
        r.change("pause")?;
        r.tick(1)?;
        r.tick(2)?;
        assert_eq!(r.settings()?, (false, false));
        r.change("start")?;
        r.record(at + 5, sample("active"))?;
        assert_eq!(r.report(at, at + 20)?["events"][1]["end"], at);
        Ok(())
    }
    #[test]
    fn retains_old_rows_and_suppresses_samples_during_sleep() -> Result<()> {
        let mut r = Recorder::open(Path::new(":memory:"))?;
        r.change("start")?;
        r.record(1, sample("active"))?;
        r.tick(1)?;
        r.tick(0)?;
        let report = r.report(0, now() + 1)?;
        let events = report["events"].as_array().unwrap();
        assert_eq!(events.len(), 2);
        assert_eq!(events[0]["kind"], "sleep");
        assert_eq!(events[1]["start"], 1);
        assert_eq!(r.last.unwrap().2.kind, "sleep");
        Ok(())
    }
}
