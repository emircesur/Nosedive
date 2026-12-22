//! Fixed filenames, no model access to disk. Preferences never confer permissions.
use std::{fs, path::Path};
use tauri::Manager;
type Result<T> = std::result::Result<T, &'static str>;
pub fn valid_role(role: &str) -> bool {
    matches!(role, "nose" | "dash" | "pip" | "sage" | "poppy" | "echo")
        || role.strip_prefix("bot-").is_some_and(|id| {
            id.len() == 32
                && id
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        })
}
pub(crate) fn file(base: &Path, role: &str, name: &str, save: Option<String>) -> Result<String> {
    if !valid_role(role) || !matches!(name, "heart.md" | "memory.md") {
        return Err("profile");
    }
    let folder = base.join("nose").join(role);
    let path = folder.join(name);
    fs::create_dir_all(&folder).map_err(|_| "folder")?;
    if path.is_symlink() || folder.is_symlink() || base.join("nose").is_symlink() {
        return Err("profile");
    }
    if let Some(text) = save {
        if text.len() > 4096 || text.contains('\0') {
            return Err("size");
        }
        // Replace in one step so an interrupted save keeps the previous notes.
        let draft = folder.join(format!(".{}.tmp", uuid::Uuid::new_v4()));
        if fs::write(&draft, text.as_bytes())
            .and_then(|()| fs::rename(&draft, &path))
            .is_err()
        {
            let _ = fs::remove_file(&draft);
            return Err("save");
        }
        return Ok(text);
    }
    if !path.exists() {
        let default = if name == "memory.md" {
            ""
        } else {
            match role {
                "nose" => "I am Nose. Be friendly, practical and direct.",
                "dash" => "I am Dash, a Nose assistant. Be warm, practical and direct.",
                "pip" => "I am Pip, a Nose assistant. Answer in one or two short sentences.",
                "poppy" => "I am Poppy, a Nose assistant. Suggest creative ideas and a first step.",
                "echo" => "I am Echo, a Nose assistant. Suggest a prioritized plan.",
                "sage" => "I am Sage, a Nose assistant. Teach one step at a time.",
                _ => "Follow my selected style and personal preferences.",
            }
        };
        fs::write(&path, default.as_bytes()).map_err(|_| "save")?;
    }
    if path.metadata().map_err(|_| "read")?.len() > 4096 {
        return Err("size");
    }
    fs::read_to_string(path).map_err(|_| "read")
}
/// Built-in companions keep their files. Only a custom bot's own folder is removed.
pub(crate) fn remove(base: &Path, role: &str) -> Result<()> {
    if !valid_role(role) || !role.starts_with("bot-") {
        return Err("profile");
    }
    let root = base.join("nose");
    let folder = root.join(role);
    if root.is_symlink() || folder.is_symlink() {
        return Err("profile");
    }
    if folder.exists() {
        fs::remove_dir_all(folder).map_err(|_| "remove")?;
    }
    Ok(())
}
#[tauri::command]
pub fn profile_remove(app: tauri::AppHandle, role: String) -> Result<()> {
    remove(
        &app.path().app_local_data_dir().map_err(|_| "folder")?,
        &role,
    )
}
#[tauri::command]
pub fn profile(
    app: tauri::AppHandle,
    role: String,
    name: String,
    save: Option<String>,
) -> Result<String> {
    file(
        &app.path().app_local_data_dir().map_err(|_| "folder")?,
        &role,
        &name,
        save,
    )
}
#[test]
fn editable_and_isolated() {
    let base = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    assert!(file(&base, "..", "memory.md", None).is_err());
    assert!(file(&base, "pip", "../a", None).is_err());
    assert!(
        file(&base, "sage", "heart.md", None)
            .unwrap()
            .contains("Sage")
    );
    assert!(file(&base, "dash", "memory.md", Some("a".repeat(4097))).is_err());
    file(&base, "dash", "memory.md", Some("Türkçe".into())).unwrap();
    assert_eq!(file(&base, "dash", "memory.md", None).unwrap(), "Türkçe");
    assert_eq!(file(&base, "pip", "memory.md", None).unwrap(), "");
    for id in ["poppy", "echo"] {
        assert_eq!(file(&base, id, "memory.md", None).unwrap(), "");
        assert!(!file(&base, id, "heart.md", None).unwrap().is_empty());
    }
    let first = "bot-11111111111111111111111111111111";
    let second = "bot-22222222222222222222222222222222";
    assert!(!valid_role("bot-../../memory"));
    file(&base, first, "memory.md", Some("separate".into())).unwrap();
    assert_eq!(file(&base, second, "memory.md", None).unwrap(), "");
    assert_eq!(file(&base, first, "memory.md", None).unwrap(), "separate");
    for kept in ["dash", "..", "bot-../../dash", ""] {
        assert!(remove(&base, kept).is_err());
    }
    remove(&base, first).unwrap();
    remove(&base, first).unwrap();
    assert_eq!(file(&base, first, "memory.md", None).unwrap(), "");
    assert_eq!(file(&base, "dash", "memory.md", None).unwrap(), "Türkçe");
    let names: Vec<_> = fs::read_dir(base.join("nose/dash"))
        .unwrap()
        .map(|f| f.unwrap().file_name())
        .collect();
    assert_eq!(names, ["memory.md"]);
    fs::remove_dir_all(base).unwrap();
}
