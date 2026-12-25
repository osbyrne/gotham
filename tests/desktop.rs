use serde_json::{Value, json};
use std::io::Write;
use std::process::{Command, Stdio};

#[test]
fn desktop_pipe_is_ordered_and_survives_bad_input() {
    let home = std::env::temp_dir().join(format!("gotham-pipe-{}", uuid::Uuid::new_v4()));
    let mut child = Command::new(env!("CARGO_BIN_EXE_gotham"))
        .env("HOME", &home)
        .env("GOTHAM_DATA", &home)
        .arg("desktop-stdio")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut pipe = child.stdin.take().unwrap();
    writeln!(pipe, "malformed").unwrap();
    for request in [
        json!({"api":"intel","input":{"op":"record_commitment","statement":"A\nquoted \"task\""}}),
        json!({"api":"intel","input":{"op":"overview"}}),
        json!({"api":"plan","input":{"op":"read"}}),
        json!({"api":"calendar","input":{"op":"read","start":1,"end":100}}),
        json!({"api":"connectors","input":{"op":"list"}}),
        json!({"api":"health"}),
        json!({"api":"activity","input":{"op":"status"}}),
        json!({"api":"activity","input":{"op":"change","action":"start"}}),
        json!({"api":"activity","input":{"op":"sample","event":0,"sample":{"kind":"active","app":"Safari","bundle":"com.apple.Safari","title":""}}}),
        json!({"api":"activity","input":{"op":"read","day":0,"until":600000}}),
    ] {
        writeln!(pipe, "{request}").unwrap();
    }
    drop(pipe);
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let replies: Vec<Value> = String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    assert_eq!(replies.len(), 11);
    assert!(replies[0]["error"].is_string());
    assert_eq!(replies[1]["data"]["commitment_id"], 1);
    assert_eq!(
        replies[2]["data"]["commitments"][0]["statement"],
        "A\nquoted \"task\""
    );
    assert!(replies[3]["data"]["tasks"].is_array());
    assert!(replies[4]["data"]["entries"].is_array());
    assert!(replies[5]["data"]["providers"].is_array());
    assert!(replies[6]["data"]["sleep_sessions"].is_array());
    assert_eq!(replies[7]["data"]["enabled"], false);
    assert_eq!(replies[8]["data"]["enabled"], true);
    assert_eq!(replies[9]["data"]["enabled"], true);
    assert_eq!(replies[10]["data"]["enabled"], true);
    assert!(!home.join("mobile.key").exists());
    std::fs::remove_dir_all(home).unwrap();
}
