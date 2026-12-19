//! One reviewed VPS action through a user-configured OpenSSH host alias.
//! No command text, provider credentials or profile files cross this boundary.
use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    process::{Command, Stdio},
    time::{Duration, Instant},
};
type Result<T> = std::result::Result<T, &'static str>;

fn valid(host: &str, role: &str, action: &str) -> bool {
    !host.is_empty()
        && host.len() <= 64
        && host.as_bytes()[0].is_ascii_alphanumeric()
        && host
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_.-".contains(&c))
        && crate::nose::valid_role(role)
        && matches!(
            action,
            "status" | "report" | "inspect" | "schedule" | "cancel"
        )
}

fn once(
    host: &str,
    role: &str,
    action: &str,
    at: Option<u64>,
    period: Option<u64>,
) -> Result<Value> {
    if !valid(host, role, action) {
        return Err("invalid");
    }
    let mut message = json!({"role":role,"action":action});
    if action == "schedule" {
        let at = at.filter(|t| *t > 0 && *t < 4102444800).ok_or("invalid")?;
        let period = period
            .filter(|p| matches!(p, 0 | 86400 | 604800))
            .ok_or("invalid")?;
        message["at"] = json!(at);
        message["period"] = json!(period);
    }
    #[cfg(windows)]
    let mut ssh = {
        use std::os::windows::process::CommandExt;
        let root = std::env::var_os("SystemRoot").ok_or("ssh")?;
        let mut cmd = Command::new(std::path::Path::new(&root).join("System32/OpenSSH/ssh.exe"));
        cmd.creation_flags(0x08000000);
        cmd
    };
    #[cfg(not(windows))]
    let mut ssh = Command::new("/usr/bin/ssh");
    let mut child = ssh
        .args([
            "-a",
            "-x",
            "-T",
            "-o",
            "BatchMode=yes",
            "-o",
            "StrictHostKeyChecking=yes",
            "-o",
            "ClearAllForwardings=yes",
            "-o",
            "PermitLocalCommand=no",
            "-o",
            "ConnectTimeout=6",
            "-o",
            "ControlMaster=no",
            "-o",
            "ControlPath=none",
            host,
            "nosedive-worker",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "ssh")?;
    let start = Instant::now();
    let mut input = child.stdin.take().ok_or("ssh")?;
    let result = writeln!(input, "{message}");
    drop(input);
    loop {
        if result.is_err() || start.elapsed() > Duration::from_secs(12) {
            let _ = child.kill();
            let _ = child.wait();
            return Err("timeout");
        }
        if let Some(status) = child.try_wait().map_err(|_| "ssh")? {
            if !status.success() {
                return Err("ssh");
            }
            break;
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    let mut data = String::new();
    child
        .stdout
        .take()
        .ok_or("ssh")?
        .take(4097)
        .read_to_string(&mut data)
        .map_err(|_| "ssh")?;
    let reply: Value = serde_json::from_str(&data).map_err(|_| "ssh")?;
    if data.len() > 4096
        || reply["action"] != action
        || reply["role"] != role
        || reply["ok"] != true
    {
        return Err("denied");
    }
    Ok(
        json!({"at":reply["at"].as_u64(),"last":reply["last"].as_u64(),"period":reply["period"].as_u64(),"free":reply["free"].as_u64().ok_or("ssh")?,"total":reply["total"].as_u64().ok_or("ssh")?}),
    )
}

#[tauri::command]
pub async fn vps_once(
    window: tauri::WebviewWindow,
    host: String,
    role: String,
    action: String,
    at: Option<u64>,
    period: Option<u64>,
) -> Result<Value> {
    if !window.is_focused().unwrap_or(false) {
        return Err("focus");
    }
    tauri::async_runtime::spawn_blocking(move || once(&host, &role, &action, at, period))
        .await
        .map_err(|_| "worker")?
}
#[test]
fn aliases_only() {
    assert!(valid("my-box", "sage", "report"));
    for name in ["", "-F", "box -t", "host;command", "a@b", "a\nb"] {
        assert!(!valid(name, "dash", "status"))
    }
    assert!(!valid("box", "dash", "exec"));
    assert!(!valid("box", "none", "report"));
}
