//! Research answers as plain text files in Documents\Nosedive. Nothing is overwritten.
use super::spoken::Result;
use serde_json::Value;
use std::{fs, io::Write, path::Path};

/// Writes one new file and returns its name.
pub fn save(
    folder: &Path,
    date: &str,
    topic: &str,
    text: &str,
    sources: &[Value],
) -> Result<String> {
    let title: String = topic
        .chars()
        .map(|c| {
            if c.is_control() || "<>:\"/\\|?*".contains(c) {
                ' '
            } else {
                c
            }
        })
        .collect();
    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    let title: String = title.chars().take(60).collect();
    // The leading date also keeps reserved names such as "con" harmless.
    let stem = format!("{date} {}", title.trim_end_matches(['.', ' ']));
    let mut body = format!("{topic}\n{date}\n\n{}\n", text.replace("**", ""));
    for source in sources {
        body += &format!(
            "\n{}\n{}\n",
            source["title"].as_str().unwrap_or(""),
            source["url"].as_str().unwrap_or("")
        );
    }
    fs::create_dir_all(folder).map_err(|_| "note")?;
    for n in 1..100 {
        let name = if n == 1 {
            format!("{}.txt", stem.trim())
        } else {
            format!("{} ({n}).txt", stem.trim())
        };
        let file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(folder.join(&name));
        match file {
            Ok(mut file) => {
                file.write_all(body.replace('\n', "\r\n").as_bytes())
                    .map_err(|_| "note")?;
                return Ok(name);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(_) => return Err("note"),
        }
    }
    Err("note")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn answers_become_new_files() {
        let folder = std::env::temp_dir().join(format!("nosedive-notes-{}", uuid::Uuid::new_v4()));
        let sources = [json!({"title":"Rehber","url":"https://ornek.test"})];
        let write = |topic| save(&folder, "2026-01-02", topic, "**30** derece", &sources);
        assert_eq!(
            write("güneş paneli?").unwrap(),
            "2026-01-02 güneş paneli.txt"
        );
        assert_eq!(
            write("güneş paneli?").unwrap(),
            "2026-01-02 güneş paneli (2).txt"
        );
        assert_eq!(
            write("../..\\con: a|b").unwrap(),
            "2026-01-02 .. .. con a b.txt"
        );
        assert_eq!(write("...").unwrap(), "2026-01-02.txt");
        let text = fs::read_to_string(folder.join("2026-01-02 güneş paneli.txt")).unwrap();
        assert_eq!(
            text,
            "güneş paneli?\r\n2026-01-02\r\n\r\n30 derece\r\n\r\nRehber\r\nhttps://ornek.test\r\n"
        );
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 4);
        fs::remove_dir_all(folder).unwrap();
    }
}
