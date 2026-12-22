use crate::command::{Command, KeyAction, Result, validate};
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct InstantCommands {
    last_scroll: Option<(Instant, i16)>,
}

/// Speech recognizers finish sentences with punctuation.
fn unpunctuated(input: &str) -> &str {
    input
        .trim()
        .trim_end_matches(['.', ',', '!', '?', '…'])
        .trim_end()
}

impl InstantCommands {
    /// For text a person typed or dictated. Model output stays on the strict grammar.
    pub fn interpret(&mut self, input: &str, now: Instant) -> Result<Command> {
        if let Some(command) = self.recognize(input, now) {
            return Ok(command);
        }
        input.parse().or_else(|reason| {
            let (verb, rest) = input.trim().split_once(' ').ok_or(reason)?;
            let verb = verb.to_ascii_lowercase();
            // Free text keeps its own punctuation.
            let rest = match verb.as_str() {
                "type" | "say" | "task" | "note" | "done" | "visit" => rest,
                _ => unpunctuated(rest),
            };
            format!("{verb} {rest}").parse().map_err(|_| reason)
        })
    }
    pub fn recognize(&mut self, input: &str, now: Instant) -> Option<Command> {
        validate(input).ok()?;
        let original = unpunctuated(input);
        let lower = original.replace('İ', "i").to_lowercase();
        let key = |k: &str| Command::Key(KeyAction::Press, k.into());
        let shortcut = |k: &str| {
            key(&format!(
                "{}+{k}",
                if cfg!(target_os = "macos") {
                    "cmd"
                } else {
                    "ctrl"
                }
            ))
        };
        let result = match lower.as_str() {
            "scroll down" | "aşağı kaydır" | "aşağı" => Command::Scroll(0, 4),
            "scroll up" | "yukarı kaydır" | "yukarı" => Command::Scroll(0, -4),
            "again" | "tekrar" | "a little more" | "biraz daha" => {
                let (at, n) = self.last_scroll?;
                if now.checked_duration_since(at)? > Duration::from_secs(15) {
                    return None;
                }
                let small = matches!(lower.as_str(), "a little more" | "biraz daha");
                Command::Scroll(0, if small && n.abs() > 1 { n / 2 } else { n })
            }
            "new tab" | "yeni sekme" => shortcut("t"),
            "next tab" | "sonraki sekme" => key("ctrl+tab"),
            "previous tab" | "önceki sekme" => key("ctrl+shift+tab"),
            "zoom in" | "yakınlaştır" => shortcut("="),
            "zoom out" | "uzaklaştır" => shortcut("-"),
            "find" | "open the find bar" | "bul" | "arama çubuğunu aç" => shortcut("f"),
            "close tab" | "sekmeyi kapat" => shortcut("w"),
            "reload" | "yenile" => shortcut("r"),
            _ if lower.starts_with("open ") || lower.ends_with(" aç") => {
                let name = if lower.starts_with("open ") {
                    original.get(5..)?
                } else {
                    let base = original.get(..original.len() - " aç".len())?;
                    base.split_once(['\'', '’']).map_or(base, |(name, _)| name)
                };
                if name.split_whitespace().count() > 4
                    || name
                        .to_lowercase()
                        .split_whitespace()
                        .any(|w| matches!(w, "and" | "then" | "ve" | "sonra"))
                {
                    return None;
                }
                format!("open {name}").parse().ok()?
            }
            _ => return None,
        };
        if let Command::Scroll(_, y) = result {
            self.last_scroll = Some((now, y));
        }
        Some(result)
    }
}
