use std::{
    io::Write,
    process::{Command, Stdio},
};

fn cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_nosedive"))
}
#[test]
fn notice_is_visible_and_diagnostics_are_machine_readable() {
    let out = cli().args(["doctor", "--json"]).output().unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("no liability"));
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert!(report["checks"].as_array().unwrap().len() >= 3);
}
#[test]
fn pipe_cannot_act_or_answer_approval() {
    let mut child = cli()
        .args(["run", "--stdin"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"type #4 secret\nclick #3\nyes\npress enter\n")
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(!output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("Approval required") && text.contains("Blocked"));
    assert!(!text.contains("secret") && !text.contains("press"));
}
#[test]
fn guide_never_performs_input() {
    let out = cli()
        .args(["run", "--guide", "scroll down"])
        .output()
        .unwrap();
    let view = String::from_utf8(out.stdout).unwrap();
    assert!(out.status.success());
    assert!(view.contains("Blocked") && view.contains("Nothing executed"));
}
#[test]
fn preview_trace_is_redacted_and_create_only() {
    let file = std::env::temp_dir().join(format!(
        "nosedive-test-{}-{}.jsonl",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let run = || {
        cli()
            .args(["run", "type do-not-log", "--log"])
            .arg(&file)
            .output()
            .unwrap()
    };
    assert!(run().status.success());
    assert!(!run().status.success());
    let body = std::fs::read_to_string(&file).unwrap();
    assert!(!body.contains("do-not-log"));
    assert!(
        cli()
            .arg("replay")
            .arg(&file)
            .output()
            .unwrap()
            .status
            .success()
    );
    std::fs::remove_file(file).unwrap();
}
