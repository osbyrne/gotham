//! The activity worker: owns the recorder off the UI thread and answers with status snapshots.

use gotham::Workspace;
use serde_json::Value;
use std::sync::mpsc::{Receiver, Sender};

use crate::desktop::activity::{Action, Recorder, Sample};

enum Msg {
    /// One sampled foreground application or workspace event.
    Tick { event: i32, sample: Option<Sample> },
    /// Start/pause capture, titles on/off, or clear the history.
    Change { action: String },
}

/// A handle to the recorder thread; cheap to hold in app state.
pub struct ActivityWorker {
    tx: Sender<Msg>,
}

impl ActivityWorker {
    /// Opens the recorder on its own thread and starts serving requests. Status replies for
    /// every applied message arrive on the returned receiver.
    pub fn start(ws: Workspace, start_capture: bool) -> std::io::Result<(Self, Receiver<Value>)> {
        let mut recorder = Recorder::open_workspace(&ws, false)
            .map_err(|e| std::io::Error::other(e.to_string()))?;
        if start_capture {
            let _ = recorder.change("start");
        }
        let (tx, rx) = std::sync::mpsc::channel::<Msg>();
        let (status_tx, status_rx) = std::sync::mpsc::channel::<Value>();
        std::thread::Builder::new()
            .name("gotham-activity".into())
            .spawn(move || {
                while let Ok(msg) = rx.recv() {
                    let reply = match msg {
                        Msg::Tick { event, sample } => {
                            recorder.handle(&ws, Action::Sample { event, sample })
                        }
                        Msg::Change { action } => recorder.handle(&ws, Action::Change { action }),
                    };
                    if let Ok(status) = reply {
                        let _ = status_tx.send(status);
                    }
                }
            })?;
        Ok((Self { tx }, status_rx))
    }

    pub fn tick(&self, event: i32, sample: Option<Sample>) {
        let _ = self.tx.send(Msg::Tick { event, sample });
    }

    pub fn change(&self, action: &str) {
        let _ = self.tx.send(Msg::Change {
            action: action.to_owned(),
        });
    }
}
