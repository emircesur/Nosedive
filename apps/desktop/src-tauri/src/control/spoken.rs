//! Turns one spoken or typed sentence into one bounded action and decides how much
//! consent it needs. Nothing here touches the desktop, so every rule runs in tests.
use nosedive_core::command::validate;
use serde_json::Value;
use std::time::Duration;

pub type Result<T> = std::result::Result<T, &'static str>;
pub const MAX_TEXT: usize = 512;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    NextTab,
    PreviousTab,
    NewTab,
    CloseTab,
    ReopenTab,
    Back,
    Forward,
    Reload,
    Find,
    Top,
    Bottom,
    ZoomIn,
    ZoomOut,
    Enter,
    Undo,
    Redo,
}
impl Key {
    pub fn name(self) -> &'static str {
        match self {
            Key::NextTab => "next_tab",
            Key::PreviousTab => "previous_tab",
            Key::NewTab => "new_tab",
            Key::CloseTab => "close_tab",
            Key::ReopenTab => "reopen_tab",
            Key::Back => "back",
            Key::Forward => "forward",
            Key::Reload => "reload",
            Key::Find => "find",
            Key::Top => "top",
            Key::Bottom => "bottom",
            Key::ZoomIn => "zoom_in",
            Key::ZoomOut => "zoom_out",
            Key::Enter => "enter",
            Key::Undo => "undo",
            Key::Redo => "redo",
        }
    }
    fn named(name: &str) -> Option<Self> {
        use Key::*;
        [
            NextTab,
            PreviousTab,
            NewTab,
            CloseTab,
            ReopenTab,
            Back,
            Forward,
            Reload,
            Find,
            Top,
            Bottom,
            ZoomIn,
            ZoomOut,
            Enter,
            Undo,
            Redo,
        ]
        .into_iter()
        .find(|k| k.name() == name)
    }
    /// Other programs give these shortcuts their own meaning.
    fn for_tabs(self) -> bool {
        matches!(self, Key::NewTab | Key::Find)
    }
    /// Only moves the view. The page and its fields keep their state.
    fn harmless(self) -> bool {
        use Key::*;
        matches!(
            self,
            NextTab | PreviousTab | NewTab | Find | Top | Bottom | ZoomIn | ZoomOut
        )
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Intent {
    /// Ends the session, the microphone and any reply.
    Stop,
    /// Drops the waiting action and keeps listening.
    Cancel,
    Scroll(i16),
    Key(Key),
    Press(String),
    Type {
        text: String,
        field: Option<String>,
    },
    Open(String),
    Switch(String),
    Research(String),
}

/// Case and Turkish i folding, punctuation to spaces.
pub fn plain(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .filter(|&c| c != '\u{307}')
        .map(|c| match c {
            'ı' => 'i',
            c if c.is_alphanumeric() => c,
            _ => ' ',
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn control_word(text: &str) -> Option<Intent> {
    let words = plain(text);
    match words.as_str() {
        "dur" | "dur dur" | "dur dur dur" | "durdur" | "hemen dur" | "stop" | "stop stop"
        | "stop it" | "stop now" | "acil dur" | "emergency stop" | "canli modu kapat"
        | "stop listening" | "dinlemeyi birak" => Some(Intent::Stop),
        "iptal" | "iptal et" | "vazgeç" | "vazgeçtim" | "hayir" | "yapma" | "bekle" | "cancel"
        | "never mind" | "no" | "don t" | "wait" => Some(Intent::Cancel),
        _ => None,
    }
}

fn trimmed(text: &str) -> &str {
    text.trim()
        .trim_end_matches(['.', ',', '!', '?', '…'])
        .trim_end()
}

/// Byte offset right before the last `count` words, keeping the original spelling.
fn without_last(text: &str, count: usize) -> &str {
    let mut rest = text.trim_end();
    for _ in 0..count {
        rest = match rest.rfind(char::is_whitespace) {
            Some(i) => rest[..i].trim_end(),
            None => "",
        };
    }
    trimmed(rest)
}
fn without_first(text: &str, count: usize) -> &str {
    let mut rest = text.trim_start();
    for _ in 0..count {
        rest = match rest.find(char::is_whitespace) {
            Some(i) => rest[i..].trim_start(),
            None => "",
        };
    }
    rest
}
fn unquoted(text: &str) -> &str {
    text.trim()
        .trim_matches(['"', '“', '”', '«', '»', '\''])
        .trim()
}

/// Explicit phrases only. Anything else goes to the selected local model or is refused.
pub fn interpret(input: &str) -> Option<Intent> {
    let original = trimmed(input);
    if original.is_empty() || original.len() > MAX_TEXT || validate(original).is_err() {
        return None;
    }
    if let Some(word) = control_word(original) {
        return Some(word);
    }
    let words = plain(original);
    let fixed = match words.as_str() {
        "aşaği" | "aşaği in" | "aşaği kaydir" | "biraz aşaği" | "scroll down" | "down"
        | "go down" => Intent::Scroll(3),
        "yukari" | "yukari çik" | "yukari kaydir" | "biraz yukari" | "scroll up" | "up"
        | "go up" => Intent::Scroll(-3),
        "çok aşaği" | "daha aşaği" | "sayfa aşaği" | "page down" => Intent::Scroll(8),
        "çok yukari" | "daha yukari" | "sayfa yukari" | "page up" => Intent::Scroll(-8),
        "en alta in" | "en alta git" | "en alt" | "sayfa sonu" | "go to the bottom" | "bottom" => {
            Intent::Key(Key::Bottom)
        }
        "en üste çik" | "en üste git" | "en üst" | "sayfa başi" | "go to the top" | "top" => {
            Intent::Key(Key::Top)
        }
        "sonraki sekme" | "sonraki sekmeye geç" | "sekme değiştir" | "next tab" => {
            Intent::Key(Key::NextTab)
        }
        "önceki sekme" | "önceki sekmeye geç" | "previous tab" => Intent::Key(Key::PreviousTab),
        "yeni sekme" | "yeni sekme aç" | "new tab" | "open a new tab" => Intent::Key(Key::NewTab),
        "sekmeyi kapat" | "close tab" | "close the tab" => Intent::Key(Key::CloseTab),
        "kapanan sekmeyi aç" | "son sekmeyi geri aç" | "reopen tab" => {
            Intent::Key(Key::ReopenTab)
        }
        "geri" | "geri git" | "geri dön" | "go back" | "back" => Intent::Key(Key::Back),
        "ileri" | "ileri git" | "go forward" | "forward" => Intent::Key(Key::Forward),
        "yenile" | "sayfayi yenile" | "reload" | "refresh" => Intent::Key(Key::Reload),
        "sayfada bul" | "arama çubuğunu aç" | "find on page" => Intent::Key(Key::Find),
        "yakinlaştir" | "zoom in" => Intent::Key(Key::ZoomIn),
        "uzaklaştir" | "zoom out" => Intent::Key(Key::ZoomOut),
        "enter" | "enter a bas" | "entera bas" | "enter bas" | "press enter" | "hit enter" => {
            Intent::Key(Key::Enter)
        }
        "geri al" | "undo" | "undo that" => Intent::Key(Key::Undo),
        "yinele" | "redo" => Intent::Key(Key::Redo),
        _ => return phrase(original, &words),
    };
    Some(fixed)
}

fn phrase(original: &str, words: &str) -> Option<Intent> {
    let list: Vec<_> = words.split(' ').collect();
    // Keep words and original text aligned. "Ara'ya" is one word here and two when plain.
    let raw: Vec<_> = original.split_whitespace().collect();
    let first = plain(raw.first()?);
    let last = plain(raw.last()?);
    let named = |text: &str| {
        let text = unquoted(trimmed(text));
        (!text.is_empty() && text.len() <= 100).then(|| text.to_owned())
    };
    let free = |text: &str| {
        let text = unquoted(text);
        (!text.is_empty()).then(|| text.to_owned())
    };
    if raw.len() < 2 {
        return None;
    }
    // "araştır: güneş panelleri", "güneş panellerini araştır", "research solar panels"
    if ["araştir", "research"].contains(&first.as_str()) {
        return free(without_first(original, 1).trim_start_matches(['-', ':']))
            .map(Intent::Research);
    }
    if ["araştir", "araştirma"].contains(&last.as_str()) {
        return free(without_last(original, 1)).map(Intent::Research);
    }
    if words.ends_with(" araştirmasi yap") {
        return free(without_last(original, 2)).map(Intent::Research);
    }
    // English verbs lead. "type hello into Search"
    if ["type", "write"].contains(&first.as_str()) {
        let rest = without_first(original, 1);
        for joint in [" into the ", " into ", " in the field "] {
            if let Some(i) = rest.to_ascii_lowercase().rfind(joint) {
                let field = named(rest[i + joint.len()..].trim_end_matches(" field"))?;
                return Some(Intent::Type {
                    text: free(&rest[..i])?,
                    field: Some(field),
                });
            }
        }
        return Some(Intent::Type {
            text: free(rest)?,
            field: None,
        });
    }
    if ["press", "click", "tap", "select"].contains(&first.as_str()) {
        let skip = 1
            + usize::from(["on", "the"].contains(&list[1]))
            + usize::from(list.get(2) == Some(&"the"));
        return named(without_first(original, skip)).map(Intent::Press);
    }
    if first == "bas" || first == "tikla" {
        return named(without_first(original, 1)).map(Intent::Press);
    }
    if first == "yaz" {
        return Some(Intent::Type {
            text: free(without_first(original, 1).trim_start_matches([':', ',']))?,
            field: None,
        });
    }
    if words.starts_with("switch to ") || words.starts_with("go to ") {
        return named(without_first(original, 2)).map(Intent::Switch);
    }
    if ["open", "launch", "start"].contains(&first.as_str()) {
        return named(without_first(original, 1)).map(Intent::Open);
    }
    // Turkish verbs close the sentence. "Arama alanına Elif yaz"
    match last.as_str() {
        "bas" | "tikla" | "seç" => named(without_last(original, 1)).map(Intent::Press),
        "yaz" => {
            let rest = without_last(original, 1);
            let parts: Vec<_> = rest.split_whitespace().collect();
            let field = parts
                .iter()
                .position(|w| ["alanina", "kutusuna", "kutucuğuna"].contains(&plain(w).as_str()));
            if let Some(i) = field.filter(|&i| i > 0 && i + 1 < parts.len()) {
                return Some(Intent::Type {
                    text: free(&parts[i + 1..].join(" "))?,
                    field: named(&parts[..i].join(" ")),
                });
            }
            Some(Intent::Type {
                text: free(rest)?,
                field: None,
            })
        }
        "aç" | "başlat" => named(without_last(original, 1)).map(Intent::Open),
        "geç" => named(without_last(original, 1)).map(Intent::Switch),
        _ => None,
    }
}

/// Spellings of a spoken name, most literal first. Turkish adds case endings and nouns.
fn variants(name: &str) -> Vec<String> {
    let mut out = vec![plain(name)];
    if let Some((base, _)) = name.rsplit_once(['\'', '’']) {
        out.push(plain(base));
    }
    for noun in [
        "düğmesine",
        "düğmesini",
        "düğmesi",
        "butonuna",
        "butonunu",
        "butonu",
        "tuşuna",
        "bağlantisina",
        "bağlantisini",
        "linkine",
        "sekmesine",
        "sekmesini",
        "menüsüne",
        "uygulamasini",
        "uygulamasina",
        "penceresine",
        "programini",
        "button",
        "link",
        "tab",
        "app",
        "window",
    ] {
        for i in 0..out.len() {
            if let Some(base) = out[i].strip_suffix(noun)
                && base.ends_with(' ')
            {
                out.push(base.trim().to_owned());
            }
        }
    }
    let bare = out[0].clone();
    for ending in [
        "ya", "ye", "na", "ne", "yi", "yi", "yu", "yü", "a", "e", "i", "u", "ü",
    ] {
        if let Some(base) = bare.strip_suffix(ending)
            && base.chars().count() >= 2
        {
            out.push(base.to_owned());
        }
    }
    out.retain(|v| !v.is_empty());
    out
}

/// One unambiguous match, or a reason. A literal match always beats a looser one.
pub fn matching<'a>(name: &str, labels: impl Iterator<Item = &'a str>) -> Result<usize> {
    let labels: Vec<_> = labels.map(plain).collect();
    let names = variants(name);
    for name in &names {
        let mut hits = (0..labels.len()).filter(|&i| labels[i] == *name);
        if let Some(i) = hits.next() {
            return if hits.next().is_none() {
                Ok(i)
            } else {
                Err("ambiguous")
            };
        }
    }
    for name in names.iter().filter(|n| n.chars().count() >= 3) {
        let whole = |label: &str| {
            format!(" {label} ").contains(&format!(" {name} "))
                || label.starts_with(&format!("{name} "))
        };
        let mut hits = (0..labels.len()).filter(|&i| whole(&labels[i]));
        if let Some(i) = hits.next() {
            return if hits.next().is_none() {
                Ok(i)
            } else {
                Err("ambiguous")
            };
        }
    }
    Err("notfound")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Risk {
    /// Moves the view only.
    Low,
    /// Changes something the user can usually see and undo.
    Medium,
    /// Sends, deletes, pays, signs in or runs a command.
    High,
}

/// Programs where typed text or a key can run a command.
fn runs_commands(app: &str) -> bool {
    let app = app.to_ascii_lowercase();
    [
        "cmd.exe",
        "powershell.exe",
        "powershell_ise.exe",
        "pwsh.exe",
        "windowsterminal.exe",
        "conhost.exe",
        "openconsole.exe",
        "wsl.exe",
        "bash.exe",
        "mintty.exe",
        "alacritty.exe",
        "wezterm-gui.exe",
        "regedit.exe",
        "mmc.exe",
    ]
    .contains(&app.as_str())
}
pub fn browser(app: &str) -> bool {
    [
        "chrome.exe",
        "msedge.exe",
        "firefox.exe",
        "brave.exe",
        "opera.exe",
        "vivaldi.exe",
        "arc.exe",
        "zen.exe",
        "librewolf.exe",
        "chromium.exe",
    ]
    .contains(&app.to_ascii_lowercase().as_str())
}
/// Programs where Enter usually sends.
fn sends_on_enter(app: &str) -> bool {
    let app = app.to_ascii_lowercase();
    [
        "whatsapp",
        "telegram",
        "discord",
        "slack",
        "teams",
        "signal",
        "messenger",
        "skype",
        "viber",
        "outlook",
        "olk",
        "thunderbird",
    ]
    .iter()
    .any(|name| app.contains(name))
}
/// Password managers hold nothing but secrets.
pub fn off_limits(app: &str) -> bool {
    let app = app.to_ascii_lowercase();
    [
        "1password",
        "keepass",
        "bitwarden",
        "lastpass",
        "dashlane",
        "protonpass",
        "consent.exe",
    ]
    .iter()
    .any(|name| app.contains(name))
}
fn payment(label: &str) -> bool {
    let label = plain(label);
    [
        "cvv",
        "cvc",
        "iban",
        "kart numar",
        "card number",
        "checkout",
        "ödeme",
    ]
    .iter()
    .any(|w| label.contains(w))
}

/// Decided from the real target, never from what a model says about it.
pub fn risk(intent: &Intent, label: &str, app: &str) -> Risk {
    let high = nosedive_safety::sensitive(label) || payment(label);
    match intent {
        Intent::Stop | Intent::Cancel | Intent::Scroll(_) | Intent::Switch(_) => Risk::Low,
        Intent::Key(k) if k.harmless() && (browser(app) || !k.for_tabs()) => Risk::Low,
        Intent::Key(Key::Enter) if sends_on_enter(app) => Risk::High,
        Intent::Key(_) | Intent::Press(_) | Intent::Type { .. } if high || runs_commands(app) => {
            Risk::High
        }
        Intent::Open(_) if high => Risk::High,
        Intent::Key(_) | Intent::Press(_) | Intent::Type { .. } | Intent::Open(_) => Risk::Medium,
        // Research only follows links and reads.
        Intent::Research(_) => Risk::Low,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gate {
    Now,
    Countdown(Duration),
    Ask,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Policy {
    low: Gate,
    medium: Gate,
    high: Gate,
    research: Gate,
    pub engine: &'static str,
    /// The person keeps working. Their input delays an action instead of dropping it.
    pub together: bool,
}
impl Default for Policy {
    fn default() -> Self {
        let wait = Gate::Countdown(Duration::from_secs(2));
        Self {
            low: Gate::Now,
            medium: wait,
            high: Gate::Ask,
            research: Gate::Now,
            engine: "duckduckgo",
            together: false,
        }
    }
}
impl Policy {
    /// Unknown or damaged settings fail instead of loosening anything.
    pub fn read(raw: &Value) -> Result<Self> {
        let seconds = raw["seconds"]
            .as_u64()
            .filter(|s| (1..=10).contains(s))
            .ok_or("invalid")?;
        let gate = |name: &str| match raw[name].as_str() {
            Some("now") => Ok(Gate::Now),
            Some("countdown") => Ok(Gate::Countdown(Duration::from_secs(seconds))),
            Some("ask") => Ok(Gate::Ask),
            _ => Err("invalid"),
        };
        let high = gate("high")?;
        if high == Gate::Now {
            return Err("invalid");
        }
        Ok(Self {
            low: gate("low")?,
            medium: gate("medium")?,
            high,
            research: gate("research")?,
            together: raw["together"].as_bool().ok_or("invalid")?,
            engine: match raw["engine"].as_str() {
                Some("duckduckgo") => "duckduckgo",
                Some("google") => "google",
                Some("bing") => "bing",
                _ => return Err("invalid"),
            },
        })
    }
    pub fn gate(&self, intent: &Intent, risk: Risk) -> Gate {
        if matches!(intent, Intent::Research(_)) {
            return self.research;
        }
        match risk {
            Risk::Low => self.low,
            Risk::Medium => self.medium,
            Risk::High => self.high,
        }
    }
    pub fn search(&self, query: &str) -> Result<String> {
        let base = match self.engine {
            "google" => "https://www.google.com/search",
            "bing" => "https://www.bing.com/search",
            _ => "https://duckduckgo.com/",
        };
        let mut url = url::Url::parse(base).map_err(|_| "invalid")?;
        url.query_pairs_mut().append_pair("q", query);
        Ok(url.into())
    }
}

/// What the local model may answer. The app rebuilds the action from it and rates it again.
pub enum Choice {
    Act(Intent, Option<usize>),
    Say(String),
}
pub fn choice(raw: &Value, heard: &str, controls: &[Value]) -> Result<Choice> {
    let text = raw["text"].as_str().ok_or("invalid")?.trim();
    let id = raw["id"].as_u64().ok_or("invalid")? as usize;
    let named = |text: &str| !text.is_empty() && plain(heard).contains(&plain(text));
    let target = || {
        id.checked_sub(1)
            .filter(|&i| i < controls.len())
            .ok_or("notfound")
    };
    Ok(match raw["do"].as_str().ok_or("invalid")? {
        "reply" => {
            if text.is_empty() {
                return Err("unknown");
            }
            Choice::Say(text.chars().take(900).collect())
        }
        "press" => {
            let i = target()?;
            if controls[i]["kind"] == "edit" {
                return Err("invalid");
            }
            let label = controls[i]["label"].as_str().ok_or("invalid")?;
            Choice::Act(Intent::Press(label.to_owned()), Some(i))
        }
        "type" => {
            // Only words the user actually said can be typed.
            if !named(text) || validate(text).is_err() || text.len() > MAX_TEXT {
                return Err("unknown");
            }
            let i = if id == 0 { None } else { Some(target()?) };
            if i.is_some_and(|i| controls[i]["kind"] != "edit") {
                return Err("invalid");
            }
            Choice::Act(
                Intent::Type {
                    text: text.to_owned(),
                    field: None,
                },
                i,
            )
        }
        "open" => {
            if !named(text) || text.len() > 100 {
                return Err("unknown");
            }
            Choice::Act(Intent::Open(text.to_owned()), None)
        }
        "research" => {
            if text.is_empty() || text.len() > MAX_TEXT || validate(text).is_err() {
                return Err("unknown");
            }
            Choice::Act(Intent::Research(text.to_owned()), None)
        }
        "scroll_down" => Choice::Act(Intent::Scroll(3), None),
        "scroll_up" => Choice::Act(Intent::Scroll(-3), None),
        name => Choice::Act(Intent::Key(Key::named(name).ok_or("invalid")?), None),
    })
}

/// One step while reading the web. It can follow a listed link, read on or finish.
#[derive(Debug, PartialEq)]
pub enum Reading {
    Open(usize),
    More,
    Back,
    Finish(String),
}
pub fn reading(raw: &Value, links: usize) -> Result<(Reading, String)> {
    let note: String = raw["note"]
        .as_str()
        .ok_or("invalid")?
        .chars()
        .filter(|c| !c.is_control())
        .take(400)
        .collect();
    let step = match raw["do"].as_str().ok_or("invalid")? {
        "open" => Reading::Open(
            (raw["id"].as_u64().ok_or("invalid")? as usize)
                .checked_sub(1)
                .filter(|&i| i < links)
                .ok_or("invalid")?,
        ),
        "more" => Reading::More,
        "back" => Reading::Back,
        "finish" => {
            let text = raw["text"].as_str().ok_or("invalid")?.trim();
            if text.is_empty() {
                return Err("invalid");
            }
            Reading::Finish(text.chars().take(4000).collect())
        }
        _ => return Err("invalid"),
    };
    Ok((step, note))
}
/// Links that sign in, download, buy or change an account are never followed.
pub fn followable(label: &str) -> bool {
    let name = plain(label);
    name.chars().count() >= 4
        && !nosedive_safety::sensitive(label)
        && !payment(label)
        && ![
            "download",
            "indir",
            "unsubscribe",
            "logout",
            "sign up",
            "kaydol",
            "üye ol",
            "sepet",
        ]
        .iter()
        .any(|w| name.contains(w))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn press(s: &str) -> Option<Intent> {
        Some(Intent::Press(s.into()))
    }
    fn typed(text: &str, field: Option<&str>) -> Option<Intent> {
        Some(Intent::Type {
            text: text.into(),
            field: field.map(Into::into),
        })
    }
    #[test]
    fn turkish_and_english_sentences() {
        assert_eq!(interpret("Aşağı in."), Some(Intent::Scroll(3)));
        assert_eq!(interpret("AŞAĞI KAYDIR"), Some(Intent::Scroll(3)));
        assert_eq!(interpret("Yukarı çık"), Some(Intent::Scroll(-3)));
        assert_eq!(interpret("Ara'ya bas."), press("Ara'ya"));
        assert_eq!(interpret("Click on the Save button"), press("Save button"));
        assert_eq!(interpret("press Save"), press("Save"));
        assert_eq!(interpret("Elif yaz."), typed("Elif", None));
        assert_eq!(
            interpret("Arama alanına güneş panelleri yaz"),
            typed("güneş panelleri", Some("Arama"))
        );
        assert_eq!(
            interpret("Type Hello, world into Search field"),
            typed("Hello, world", Some("Search"))
        );
        assert_eq!(interpret("Yaz merhaba dünya"), typed("merhaba dünya", None));
        assert_eq!(interpret("Enter'a bas"), Some(Intent::Key(Key::Enter)));
        assert_eq!(interpret("Geri al"), Some(Intent::Key(Key::Undo)));
        assert_eq!(interpret("Geri"), Some(Intent::Key(Key::Back)));
        assert_eq!(
            interpret("Hesap makinesini aç"),
            Some(Intent::Open("Hesap makinesini".into()))
        );
        assert_eq!(interpret("Yeni sekme aç"), Some(Intent::Key(Key::NewTab)));
        assert_eq!(
            interpret("Chrome'a geç"),
            Some(Intent::Switch("Chrome'a".into()))
        );
        for s in [
            "Araştır: güneş panelleri",
            "güneş panelleri araştır",
            "research güneş panelleri",
        ] {
            assert_eq!(
                interpret(s),
                Some(Intent::Research("güneş panelleri".into()))
            );
        }
        for s in ["", "bugün hava nasıl", "bas", "yaz", "aç", "a\nb yaz"] {
            assert_eq!(interpret(s), None, "{s}");
        }
        assert_eq!(interpret(&"a ".repeat(400)), None);
    }
    #[test]
    fn stop_words_are_whole_sentences() {
        for s in ["Dur!", "DUR", "stop.", "Dur, dur.", "Dinlemeyi bırak"] {
            assert_eq!(interpret(s), Some(Intent::Stop), "{s}");
        }
        for s in ["İptal", "vazgeç", "Hayır.", "cancel"] {
            assert_eq!(interpret(s), Some(Intent::Cancel), "{s}");
        }
        assert_eq!(interpret("Durum yaz"), typed("Durum", None));
        assert_eq!(interpret("dur yaz"), typed("dur", None));
    }
    #[test]
    fn spoken_names_find_one_control() {
        let labels = [
            "Ara",
            "Aramayı temizle",
            "Kaydet",
            "Farklı kaydet",
            "Ayarlar menüsü",
        ];
        let find = |s: &str| matching(s, labels.iter().copied());
        assert_eq!(find("Ara'ya"), Ok(0));
        assert_eq!(find("araya"), Ok(0));
        assert_eq!(find("ARA"), Ok(0));
        assert_eq!(find("Kaydet düğmesine"), Ok(2));
        assert_eq!(find("Kaydet’e"), Ok(2));
        assert_eq!(find("kaydete"), Ok(2));
        assert_eq!(find("farklı kaydet"), Ok(3));
        assert_eq!(find("temizle"), Ok(1));
        assert_eq!(find("Ayarlar"), Ok(4));
        assert_eq!(find("Yazdır"), Err("notfound"));
        assert_eq!(matching("Aç", ["Aç", "aç"].into_iter()), Err("ambiguous"));
        // A one-letter remainder must not match by accident.
        assert_eq!(matching("la", ["l", "x"].into_iter()), Err("notfound"));
    }
    #[test]
    fn risk_follows_the_real_target() {
        let p = Policy::default();
        let gate = |i: &Intent, label: &str, app: &str| p.gate(i, risk(i, label, app));
        let wait = Gate::Countdown(Duration::from_secs(2));
        let any = Intent::Press("x".into());
        assert_eq!(gate(&Intent::Scroll(3), "", "a.exe"), Gate::Now);
        assert_eq!(gate(&Intent::Key(Key::NextTab), "", "a.exe"), Gate::Now);
        assert_eq!(gate(&Intent::Key(Key::NewTab), "", "msedge.exe"), Gate::Now);
        // Ctrl+F forwards a message in some mail programs.
        assert_eq!(gate(&Intent::Key(Key::Find), "", "outlook.exe"), wait);
        assert_eq!(gate(&any, "Ara", "a.exe"), wait);
        for label in [
            "SİL",
            "Gönder",
            "Öde",
            "Send",
            "Delete all",
            "Checkout",
            "Kart numarası",
        ] {
            assert_eq!(gate(&any, label, "a.exe"), Gate::Ask, "{label}");
        }
        let enter = Intent::Key(Key::Enter);
        assert_eq!(gate(&enter, "", "chrome.exe"), wait);
        assert_eq!(gate(&enter, "", "WhatsApp.exe"), Gate::Ask);
        assert_eq!(gate(&enter, "", "WindowsTerminal.exe"), Gate::Ask);
        let text = typed("gönder", None).unwrap();
        assert_eq!(gate(&text, "Not", "notepad.exe"), wait);
        assert_eq!(gate(&text, "Not", "pwsh.exe"), Gate::Ask);
        assert_eq!(gate(&Intent::Research("x".into()), "", ""), Gate::Now);
        assert!(off_limits("KeePassXC.exe") && !off_limits("notepad.exe"));
    }
    #[test]
    fn settings_never_run_high_risk_unasked() {
        let mut raw = json!({"low":"now","medium":"countdown","high":"ask","research":"now","seconds":2,"engine":"duckduckgo","together":false});
        assert_eq!(Policy::read(&raw), Ok(Policy::default()));
        raw["high"] = json!("countdown");
        assert!(Policy::read(&raw).is_ok());
        raw["high"] = json!("now");
        assert!(Policy::read(&raw).is_err());
        for (key, bad) in [
            ("low", json!("yes")),
            ("seconds", json!(0)),
            ("together", json!("yes")),
            ("engine", json!("https://evil.example")),
        ] {
            let mut raw = json!({"low":"now","medium":"now","high":"ask","research":"ask","seconds":1,"engine":"bing","together":true});
            assert!(Policy::read(&raw).is_ok());
            raw[key] = bad;
            assert!(Policy::read(&raw).is_err(), "{key}");
        }
        assert_eq!(
            Policy::default().search("a&b c").unwrap(),
            "https://duckduckgo.com/?q=a%26b+c"
        );
    }
    #[test]
    fn a_model_cannot_invent_targets_or_text() {
        let c = [
            json!({"kind":"edit","label":"Name"}),
            json!({"kind":"button","label":"Save"}),
        ];
        let ask = |v: Value| choice(&v, "write Elif there please", &c);
        assert!(matches!(ask(json!({"do":"press","id":2,"text":""})),
            Ok(Choice::Act(Intent::Press(l), Some(1))) if l == "Save"));
        assert!(matches!(
            ask(json!({"do":"type","id":1,"text":"Elif"})),
            Ok(Choice::Act(Intent::Type { .. }, Some(0)))
        ));
        for bad in [
            json!({"do":"type","id":1,"text":"rm -rf"}),
            json!({"do":"type","id":2,"text":"Elif"}),
            json!({"do":"press","id":1,"text":""}),
            json!({"do":"press","id":3,"text":""}),
            json!({"do":"press","id":0,"text":""}),
            json!({"do":"open","id":0,"text":"cmd"}),
            json!({"do":"run","id":0,"text":"cmd"}),
            json!({"do":"reply","id":0,"text":""}),
            json!({"id":0}),
        ] {
            assert!(ask(bad.clone()).is_err(), "{bad}");
        }
    }
    #[test]
    fn reading_stays_on_listed_links() {
        let step = |v: Value| reading(&v, 2).map(|r| r.0);
        assert_eq!(
            step(json!({"do":"open","id":2,"text":"","note":""})),
            Ok(Reading::Open(1))
        );
        assert!(step(json!({"do":"open","id":3,"text":"","note":""})).is_err());
        assert!(step(json!({"do":"finish","id":0,"text":" ","note":""})).is_err());
        assert!(step(json!({"do":"press","id":1,"text":"","note":""})).is_err());
        assert!(followable("Solar panel guide"));
        for s in ["Sign in", "Sepete ekle", "Download", "Üye ol", "Öde", "a"] {
            assert!(!followable(s), "{s}");
        }
    }
}
