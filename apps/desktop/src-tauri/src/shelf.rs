//! API keys that outlive the app: a plain `.env` file in its data folder and the
//! environment variables of this computer. Nothing is written unless the person asks for it.
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
};
use tauri::Manager;

type Result<T> = std::result::Result<T, &'static str>;

/// Services and the names their keys have in the file and in the environment.
const NAMES: [(&str, &[&str]); 8] = [
    ("anthropic", &["ANTHROPIC_API_KEY"]),
    ("deepseek", &["DEEPSEEK_API_KEY"]),
    ("gemini", &["GEMINI_API_KEY", "GOOGLE_API_KEY"]),
    ("mimo", &["MIMO_API_KEY"]),
    ("mimo-ams", &["MIMO_PLAN_AMS_KEY"]),
    ("mimo-sgp", &["MIMO_PLAN_SGP_KEY"]),
    ("mimo-cn", &["MIMO_PLAN_CN_KEY"]),
    ("openai", &["OPENAI_API_KEY"]),
];
const HEAD: &str = "# API keys for Nosedive, one NAME=value per line. Plain text: anyone who can open\n# this file can use them. Names: ANTHROPIC_API_KEY, DEEPSEEK_API_KEY, GEMINI_API_KEY,\n# MIMO_API_KEY, MIMO_PLAN_AMS_KEY, MIMO_PLAN_SGP_KEY, MIMO_PLAN_CN_KEY, OPENAI_API_KEY\n";

static FILE: OnceLock<PathBuf> = OnceLock::new();
static WRITING: Mutex<()> = Mutex::new(());

/// Called once at the start, before any key is looked up.
pub fn open(app: &tauri::AppHandle) {
    if let Ok(folder) = app.path().app_local_data_dir() {
        let _ = FILE.set(folder.join(".env"));
    }
}
fn names(id: &str) -> Result<&'static [&'static str]> {
    NAMES
        .iter()
        .find(|(name, _)| *name == id)
        .map(|n| n.1)
        .ok_or("destination")
}
/// Name and value of one line. Comments and other lines give nothing.
fn pair(line: &str) -> Option<(&str, &str)> {
    let line = line.trim().trim_start_matches('\u{feff}');
    let line = line.strip_prefix("export ").unwrap_or(line);
    let (name, value) = line.split_once('=')?;
    let value = value.trim();
    let quoted = |q: char| value.strip_prefix(q)?.strip_suffix(q);
    let value = quoted('"').or_else(|| quoted('\'')).unwrap_or(value);
    (!name.starts_with('#')).then_some((name.trim(), value))
}
fn read(text: &str, name: &str) -> Option<String> {
    // As usual for such files, the last line wins.
    text.lines()
        .filter_map(pair)
        .rfind(|(n, v)| *n == name && !v.is_empty())
        .map(|(_, v)| v.to_owned())
}
/// The same text with this key set or removed. Everything else stays as it was.
fn changed(text: &str, names: &[&str], value: Option<&str>) -> String {
    let mut out: String = text
        .lines()
        .filter(|line| !pair(line).is_some_and(|(n, _)| names.contains(&n)))
        .flat_map(|line| [line, "\n"])
        .collect();
    if out.trim().is_empty() {
        out = HEAD.to_owned();
    }
    if let Some(value) = value {
        out.push_str(&format!("{}={value}\n", names[0]));
    }
    out
}
fn load(file: &Path) -> Result<String> {
    match fs::read(file) {
        Ok(data) if data.len() > 64 * 1024 => Err("settings"),
        Ok(data) => Ok(String::from_utf8_lossy(&data).into_owned()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(_) => Err("settings"),
    }
}
/// A half-written file never replaces the old one.
fn store(file: &Path, text: &str) -> Result<()> {
    let next = file.with_extension("env.new");
    let write = || -> std::io::Result<()> {
        fs::create_dir_all(file.parent().unwrap_or(Path::new(".")))?;
        let mut options = fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut out = options.open(&next)?;
        std::io::Write::write_all(&mut out, text.as_bytes())?;
        out.sync_all()?;
        drop(out);
        fs::rename(&next, file)
    };
    write().map_err(|_| {
        let _ = fs::remove_file(&next);
        "settings"
    })
}
/// The key and whether it comes from the file or from the environment. The file wins, so
/// that a key saved in the app is the one that is used.
fn lookup(
    text: &str,
    id: &str,
    env: impl Fn(&str) -> Option<String>,
) -> Option<(String, &'static str)> {
    let names = names(id).ok()?;
    let from = |get: &dyn Fn(&str) -> Option<String>| names.iter().find_map(|n| get(n));
    from(&|n| read(text, n))
        .map(|k| (k, "file"))
        .or_else(|| from(&env).map(|k| (k, "env")))
}
fn environment(name: &str) -> Option<String> {
    let value = std::env::var(name).ok()?.trim().to_owned();
    (!value.is_empty()).then_some(value)
}
pub fn find(id: &str) -> Option<String> {
    let text = FILE.get().and_then(|f| load(f).ok()).unwrap_or_default();
    lookup(&text, id, environment).map(|k| k.0)
}
/// Writes the key to the file, or takes it out.
pub fn keep(id: &str, value: Option<&str>) -> Result<()> {
    let names = names(id)?;
    if value.is_some_and(|v| v.is_empty() || !v.bytes().all(|b| b.is_ascii_graphic())) {
        return Err("key");
    }
    let file = FILE.get().ok_or("settings")?;
    let _one = WRITING.lock().map_err(|_| "busy")?;
    let text = load(file)?;
    if value.is_none() && text.is_empty() {
        return Ok(());
    }
    store(file, &changed(&text, names, value))
}

/// Which services have a key, and from where. The keys themselves stay here.
#[tauri::command]
pub fn keys_saved() -> Vec<Value> {
    let text = FILE.get().and_then(|f| load(f).ok()).unwrap_or_default();
    NAMES
        .iter()
        .filter_map(|(id, _)| {
            let (key, from) = lookup(&text, id, environment)?;
            Some(json!({"id":id,"from":from,"fits":crate::providers::fits(id, &key)}))
        })
        .collect()
}
#[tauri::command]
pub fn key_drop(provider: String) -> Result<()> {
    keep(&provider, None)
}
/// Opens the file in an editor, so several keys can be pasted at once.
#[tauri::command]
pub fn keys_edit() -> Result<String> {
    let file = FILE.get().ok_or("settings")?;
    {
        let _one = WRITING.lock().map_err(|_| "busy")?;
        if !file.exists() {
            store(file, HEAD)?;
        }
    }
    #[cfg(windows)]
    std::process::Command::new("notepad.exe")
        .arg(file)
        .spawn()
        .map_err(|_| "editor")?;
    Ok(file.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keys_are_read_like_any_env_file() {
        let text = "\u{feff}# ANTHROPIC_API_KEY=no\nexport ANTHROPIC_API_KEY = \"sk-ant-api-1\"\nDEEPSEEK_API_KEY='sk-2'\nMIMO_API_KEY=\nDEEPSEEK_API_KEY=sk-3\nbroken\n";
        assert_eq!(read(text, "ANTHROPIC_API_KEY").unwrap(), "sk-ant-api-1");
        assert_eq!(read(text, "DEEPSEEK_API_KEY").unwrap(), "sk-3");
        assert!(read(text, "MIMO_API_KEY").is_none());
        let env = |name: &str| (name == "GOOGLE_API_KEY").then(|| "AIza".to_owned());
        assert_eq!(lookup(text, "gemini", env), Some(("AIza".into(), "env")));
        assert_eq!(
            lookup(text, "deepseek", |_| Some("other".into())),
            Some(("sk-3".into(), "file"))
        );
        assert!(lookup(text, "elsewhere", |_| Some("x".into())).is_none());
    }
    #[test]
    fn saving_one_key_leaves_the_rest_alone() {
        let folder = std::env::temp_dir().join(format!("nosedive-env-{}", uuid::Uuid::new_v4()));
        let file = folder.join(".env");
        assert_eq!(load(&file), Ok(String::new()));
        let names = names("gemini").unwrap();
        store(&file, &changed("", names, Some("AIza-1"))).unwrap();
        let text = load(&file).unwrap() + "OWN=thing\n# note\nGOOGLE_API_KEY=old\n";
        assert!(text.starts_with("# API keys"));
        let text = changed(&text, names, Some("AIza-2"));
        assert_eq!(read(&text, "GEMINI_API_KEY").unwrap(), "AIza-2");
        assert!(text.contains("OWN=thing\n# note\n") && !text.contains("old"));
        let text = changed(&text, names, None);
        assert!(!text.contains("AIza") && text.contains("OWN=thing"));
        store(&file, &text).unwrap();
        assert_eq!(load(&file).unwrap(), text);
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
        fs::remove_dir_all(folder).unwrap();
    }
}
