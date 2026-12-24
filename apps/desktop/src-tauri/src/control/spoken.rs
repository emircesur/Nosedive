//! Turns one spoken or typed sentence into one bounded action and decides how much
//! consent it needs. Nothing here touches the desktop, so every rule runs in tests.
use super::sight::Sight;
use nosedive_core::command::validate;
use serde_json::{Value, json};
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

/// How a place in the picture is used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Touch {
    Click,
    Double,
    Right,
    Drag,
}
impl Touch {
    pub fn name(self) -> &'static str {
        match self {
            Self::Click => "click",
            Self::Double => "double_click",
            Self::Right => "right_click",
            Self::Drag => "drag",
        }
    }
}
/// A place the model saw in the picture, in screen pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Point {
    pub touch: Touch,
    pub at: (i32, i32),
    pub to: (i32, i32),
    /// The model's own words for it.
    pub label: String,
    /// The model may call an action riskier than its name suggests, never safer.
    pub harm: Risk,
}
/// One key with modifiers, as the model asked for it.
#[derive(Clone, Debug, PartialEq)]
pub struct Combo {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub key: String,
    pub harm: Risk,
}
impl Combo {
    const NAMED: [&'static str; 26] = [
        "space",
        "escape",
        "tab",
        "backspace",
        "delete",
        "left",
        "right",
        "up",
        "down",
        "home",
        "end",
        "pageup",
        "pagedown",
        "f1",
        "f2",
        "f3",
        "f4",
        "f5",
        "f6",
        "f7",
        "f8",
        "f9",
        "f10",
        "f11",
        "f12",
        "insert",
    ];
    /// Enter has its own action with its own rules. The Windows key is left out.
    pub fn read(text: &str, harm: Risk) -> Option<Self> {
        let text = text.trim().to_ascii_lowercase();
        let mut combo = Self {
            ctrl: false,
            alt: false,
            shift: false,
            key: String::new(),
            harm,
        };
        for part in text.split('+').map(str::trim) {
            if !combo.key.is_empty() {
                return None;
            }
            match part {
                "ctrl" | "control" => combo.ctrl = true,
                "alt" => combo.alt = true,
                "shift" => combo.shift = true,
                "esc" => combo.key = "escape".into(),
                "del" => combo.key = "delete".into(),
                _ => {
                    let single = part.len() == 1 && part.as_bytes()[0].is_ascii_alphanumeric();
                    if !single && !Self::NAMED.contains(&part) {
                        return None;
                    }
                    combo.key = part.into();
                }
            }
        }
        // Ctrl+Space is Nosedive's own talk key.
        (!combo.key.is_empty() && !(combo.ctrl && combo.key == "space")).then_some(combo)
    }
    pub fn name(&self) -> String {
        let mut name = String::new();
        for (on, part) in [
            (self.ctrl, "Ctrl+"),
            (self.alt, "Alt+"),
            (self.shift, "Shift+"),
        ] {
            if on {
                name.push_str(part);
            }
        }
        let mut letters = self.key.chars();
        name.extend(letters.next().map(|c| c.to_ascii_uppercase()));
        name.push_str(letters.as_str());
        name
    }
    /// Common editing shortcuts that change nothing for good.
    fn familiar(&self) -> bool {
        match (self.ctrl, self.alt, self.key.as_str()) {
            (false, false, key) => key != "delete" && key != "backspace" || !self.shift,
            (true, false, key) => [
                "a", "b", "c", "f", "i", "s", "t", "u", "v", "x", "y", "z", "left", "right", "up",
                "down", "home", "end", "tab",
            ]
            .contains(&key),
            _ => false,
        }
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
    /// Puts the words into the search box of the app or page in front and presses Enter.
    Search(String),
    Open(String),
    Switch(String),
    Research(String),
    /// Several steps towards one goal, planned by the model.
    Task(String),
    /// Rings a control on screen without using it.
    Show(String),
    /// Opens an icon on the desktop.
    Desktop(String),
    /// Looks up what a named feature, or the control under the pointer, does.
    Explain {
        name: Option<String>,
        english: bool,
    },
    /// A place without a name of its own.
    Point(Point),
    Combo(Combo),
    /// Reverses the last action where that is possible.
    TakeBack,
    /// Saves the last answer as a text file.
    Note,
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
        | "never mind" | "no" | "don t" | "wait" | "izin verme" | "onaylama" | "reddet"
        | "deny" | "reject" | "don t allow" => Some(Intent::Cancel),
        _ => None,
    }
}

/// "İzin ver" gives an empty name, "izin ver: Sil" gives the named action.
pub fn approval(text: &str) -> Option<String> {
    let words = plain(text);
    [
        "izin veriyorum",
        "izin ver",
        "onayliyorum",
        "onayla",
        "allow once",
        "allow",
        "i approve",
        "approve",
    ]
    .iter()
    .find_map(|yes| {
        if words == *yes {
            return Some(String::new());
        }
        words
            .strip_prefix(yes)
            .and_then(|rest| rest.strip_prefix(' '))
            .or_else(|| words.strip_suffix(yes)?.strip_suffix(' '))
            .map(str::to_owned)
    })
}
/// The spoken name is part of the announced action, as whole words.
pub fn names(spoken: &str, label: &str) -> bool {
    let label = format!(" {} ", plain(label));
    variants(spoken)
        .iter()
        .any(|v| v.chars().count() >= 2 && label.contains(&format!(" {v} ")))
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

/// Explicit phrases only. Anything else goes to the selected model or is refused.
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
        "geri al"
        | "son işlemi geri al"
        | "bunu geri al"
        | "undo"
        | "undo that"
        | "take that back" => Intent::TakeBack,
        "kontrol z" | "control z" | "ctrl z" => Intent::Key(Key::Undo),
        "notlara kaydet"
        | "nota kaydet"
        | "not olarak kaydet"
        | "bunu not al"
        | "bunu notlara kaydet"
        | "not dosyasina kaydet"
        | "sonucu kaydet"
        | "sonucu notlara kaydet"
        | "araştirmayi kaydet"
        | "araştirmayi notlara kaydet"
        | "save to notes"
        | "save it to notes"
        | "save this as a note"
        | "save the answer"
        | "save the research" => Intent::Note,
        "yinele" | "redo" => Intent::Key(Key::Redo),
        _ => return phrase(original, &words),
    };
    Some(fixed)
}

/// "Bu tuş ne işe yarıyor?", "bıçak aracı ne işe yarar" or "what does this button do".
fn question(original: &str) -> Option<Intent> {
    const THINGS: [&str; 24] = [
        "tuş",
        "tuşu",
        "düğme",
        "düğmesi",
        "buton",
        "butonu",
        "simge",
        "simgesi",
        "ikon",
        "ikonu",
        "araç",
        "araci",
        "özellik",
        "özelliği",
        "ayar",
        "ayari",
        "seçenek",
        "seçeneği",
        "menü",
        "menüsü",
        "efekt",
        "efekti",
        "panel",
        "paneli",
    ];
    const ENGLISH: [&str; 9] = [
        "button", "icon", "tool", "feature", "setting", "option", "menu", "effect", "panel",
    ];
    let words = plain(original);
    let list: Vec<_> = words.split(' ').collect();
    let explain = |name: Option<String>, english| Some(Intent::Explain { name, english });
    // Raw and plain words can differ in number, so names are taken from the raw text.
    let raw: Vec<_> = original.split_whitespace().collect();
    let endings: [&[&str]; 9] = [
        &["ne", "işe", "yariyor"],
        &["ne", "işe", "yariyo"],
        &["ne", "işe", "yarar"],
        &["neye", "yariyor"],
        &["neye", "yarar"],
        &["ne", "yapiyor"],
        &["ne", "yapar"],
        &["nedir"],
        &["ne"],
    ];
    if let Some(end) = endings.iter().find(|e| list.ends_with(e)) {
        let rest = &list[..list.len() - end.len()];
        let last = rest.last()?;
        if ["bu", "şu"].contains(last) {
            return explain(None, false);
        }
        if THINGS.contains(last) {
            let before = rest.len().checked_sub(2).map(|i| rest[i]);
            if before.is_some_and(|w| ["bu", "şu"].contains(&w)) {
                return explain(None, false);
            }
            let name = raw.get(..raw.len().saturating_sub(end.len()))?;
            if (2..=5).contains(&name.len()) {
                return explain(Some(name.join(" ")), false);
            }
        }
        return None;
    }
    let tail = words
        .strip_prefix("what does ")
        .and_then(|w| w.strip_suffix(" do"))
        .or_else(|| words.strip_prefix("what is "))?;
    let parts: Vec<_> = tail.split(' ').collect();
    if parts[0] == "this" || parts[0] == "that" {
        return match parts.len() {
            1 => explain(None, true),
            2 if ENGLISH.contains(&parts[1]) => explain(None, true),
            _ => None,
        };
    }
    let name = parts.strip_prefix(&["the"]).unwrap_or(&parts);
    ((2..=5).contains(&name.len()) && ENGLISH.contains(name.last()?))
        .then(|| explain(Some(name.join(" ")), true))?
}
/// "Masaüstündeki Fotoğraflar'ı aç", "masaüstümde Oyun'a tıkla" or "open Game on my desktop".
fn on_desktop(original: &str) -> Option<Intent> {
    let raw: Vec<_> = original.split_whitespace().collect();
    let words: Vec<_> = raw.iter().map(|w| plain(w)).collect();
    let name = |parts: &[&str]| {
        let text = parts.join(" ");
        let text = unquoted(trimmed(&text));
        (!text.is_empty() && text.len() <= 100).then(|| Intent::Desktop(text.to_owned()))
    };
    let last = words.last()?;
    if raw.len() >= 3
        && words[0].starts_with("masaüstü")
        && ["tikla", "bas", "aç"].contains(&last.as_str())
    {
        let end = raw.len() - 1 - usize::from(words[raw.len() - 2] == "çift");
        return name(raw.get(1..end)?);
    }
    let first = words.first()?;
    if !["click", "open", "press"].contains(&first.as_str())
        && !(first == "double" && words.get(1).is_some_and(|w| w == "click"))
    {
        return None;
    }
    let end = raw.len().checked_sub(3)?;
    let place = words[end..].join(" ");
    if place != "on the desktop" && place != "on my desktop" {
        return None;
    }
    let start = 1 + usize::from(first == "double");
    let start = start + usize::from(words.get(start).is_some_and(|w| w == "on"));
    name(raw.get(start..end)?)
}
/// A plain web address such as "youtube.com'u". Never a path, a port or a program.
pub fn site(name: &str) -> Option<String> {
    let name = name.split(['\'', '’']).next()?.trim().to_lowercase();
    let end = name.rsplit_once('.')?.1;
    let known = ![
        "exe", "txt", "pdf", "doc", "docx", "zip", "lnk", "msi", "bat", "cmd", "js",
    ]
    .contains(&end);
    let fine = (2..=10).contains(&end.len())
        && end.chars().all(|c| c.is_ascii_lowercase())
        && name.len() <= 100
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
    (known && fine)
        .then(|| url::Url::parse(&format!("https://{name}/")).ok())?
        .map(Into::into)
}
/// Files that run code ask, even when other files open after a countdown.
pub fn runs(file: &str) -> bool {
    let file = file.to_lowercase();
    [
        "exe", "bat", "cmd", "com", "msi", "ps1", "vbs", "js", "wsf", "scr", "reg", "jar", "hta",
    ]
    .iter()
    .any(|end| {
        file.strip_suffix(end)
            .is_some_and(|rest| rest.ends_with('.'))
    })
}

/// "Burada Mehmet Berk Yaltırık ara", "Bu sitede kulaklık ara" or "search for lamps here".
fn search_here(original: &str) -> Option<Intent> {
    let raw: Vec<_> = original.split_whitespace().collect();
    let words: Vec<_> = raw.iter().map(|w| plain(w)).collect();
    let is = |i: usize, text: &str| words.get(i).is_some_and(|w| w == text);
    let place = |i: usize| match words.get(i).map(String::as_str) {
        Some("burada" | "sitede" | "sayfada") => 1,
        Some("bu") if is(i + 1, "sitede") || is(i + 1, "sayfada") => 2,
        _ => 0,
    };
    let count = words.len();
    let found = if is(count.checked_sub(1)?, "ara") || is(count - 1, "arat") {
        let end = count - 1;
        match [2, 1].into_iter().find(|&n| end > n && place(end - n) == n) {
            Some(n) => raw[..end - n].to_vec(),
            None if place(0) > 0 => raw.get(place(0)..end)?.to_vec(),
            None => return None,
        }
    } else if is(0, "search") {
        let tail = [("here", 1), ("on this site", 3), ("on this page", 3)]
            .into_iter()
            .find(|(end, n)| count > *n && words[count - n..].join(" ") == *end);
        match tail {
            Some((_, n)) if is(1, "for") => raw.get(2..count - n)?.to_vec(),
            Some((_, n)) => raw.get(1..count - n)?.to_vec(),
            None if is(1, "here") && is(2, "for") => raw.get(3..)?.to_vec(),
            None => return None,
        }
    } else {
        return None;
    };
    let text = found.join(" ");
    let mut text = trimmed(&text);
    // "Mehmet Berk Yaltırık'ı ara" searches for the name without its ending.
    if let Some((base, end)) = text.rsplit_once(['\'', '’'])
        && ["i", "u", "ü", "yi", "yu", "yü", "ni", "nu", "nü"].contains(&plain(end).as_str())
    {
        text = base;
    }
    let text = unquoted(text);
    (!text.is_empty()).then(|| Intent::Search(text.to_owned()))
}
/// "Göster" and "show me" may point at a button or ask for something not on screen yet.
pub fn may_ask_to_see(heard: &str) -> bool {
    let words = plain(heard);
    words.ends_with("göster") || words.starts_with("show me ")
}
/// Which text field is the search box. `labels` hold everything the field says about itself.
pub fn search_box(labels: &[String]) -> Option<usize> {
    let about = |label: &str| {
        let label = plain(label);
        label.contains("search")
            || label.contains("arama")
            || label
                .split(' ')
                .any(|w| ["ara", "arayin", "aratin", "bul", "find", "query"].contains(&w))
    };
    labels
        .iter()
        .position(|l| about(l))
        .or_else(|| (labels.len() == 1 && plain(&labels[0]).is_empty()).then_some(0))
}
/// Whether every word goes back to something the person said, apart from its ending.
fn echoes(text: &str, said: &str) -> bool {
    let said = plain(said);
    plain(text).split(' ').all(|word| {
        let all = word.chars().count();
        let need = if all < 4 { all } else { (all / 2 + 1).max(4) };
        said.split(' ').any(|heard| {
            word.chars()
                .zip(heard.chars())
                .take_while(|(a, b)| a == b)
                .count()
                >= need
        })
    })
}

fn phrase(original: &str, words: &str) -> Option<Intent> {
    if let Some(found) = question(original)
        .or_else(|| on_desktop(original))
        .or_else(|| search_here(original))
    {
        return Some(found);
    }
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
    // "görev: masaüstünü düzenle" or "do this: ..." skips the guess whether it is a task.
    for start in ["görev:", "şunu yap:", "task:", "do this:"] {
        if original.to_lowercase().starts_with(start) {
            let rest = original.split_once(':')?.1;
            return free(rest).map(Intent::Task);
        }
    }
    // "Kaydet nerede", "Kaydet'i göster", "where is Save", "show me Save"
    if ["nerede", "nerde", "göster"].contains(&last.as_str()) {
        return named(without_last(original, 1)).map(Intent::Show);
    }
    if words.starts_with("where is ") || words.starts_with("show me ") {
        let rest = without_first(original, 2);
        return named(rest.strip_prefix("the ").unwrap_or(rest)).map(Intent::Show);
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
        "rutinini",
        "rutini",
        "komutunu",
        "komutu",
        "routine",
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Risk {
    /// Moves the view only.
    Low,
    /// Changes something the user can usually see and undo.
    Medium,
    /// Sends, signs in, closes something or types into a terminal.
    High,
    /// Deletes, pays or runs a command. No setting turns the question off.
    Critical,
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
/// Words for deleting and paying. Matched by the start of a word, so "Silver" and the
/// Turkish "Paylaş" stay out.
fn irreversible(text: &str) -> bool {
    let text = plain(text);
    let word = text.split(' ').any(|w| {
        [
            "delete",
            "deleting",
            "deletion",
            "remov",
            "trash",
            "erase",
            "wipe",
            "purge",
            "discard",
            "uninstall",
            "buy",
            "order",
            "purchas",
            "payment",
            "paypal",
            "checkout",
            "transfer",
            "withdraw",
            "donat",
            "kaldir",
            "çöp",
            "boşalt",
            "satin",
            "sipariş",
            "öde",
            "havale",
            "bağiş",
            "iban",
            "cvv",
            "cvc",
        ]
        .iter()
        .any(|start| w.starts_with(start))
            || w == "pay"
            || (w.starts_with("sil")
                && ![
                    "silver", "silen", "silic", "silk", "silah", "silindir", "silo",
                ]
                .iter()
                .any(|other| w.starts_with(other)))
    });
    word || [
        "send money",
        "para gönder",
        "para yatir",
        "para çek",
        "kart numar",
        "card number",
        "close account",
        "hesabi kapat",
    ]
    .iter()
    .any(|phrase| text.contains(phrase))
}
/// Buttons that agree to whatever the text around them says.
pub fn agrees(label: &str) -> bool {
    plain(label).split(' ').any(|w| {
        [
            "evet", "yes", "tamam", "ok", "okay", "onayla", "confirm", "devam", "continue",
            "tamamla", "complete", "uygula", "apply", "bitir", "finish", "proceed",
        ]
        .contains(&w)
    })
}

/// Decided from the real target, never from what a model says about it. `around` holds the
/// window title and the text next to a button that only agrees.
pub fn risk(intent: &Intent, label: &str, app: &str, around: &str) -> Risk {
    let high = nosedive_safety::sensitive(label);
    let enter = *intent == Intent::Key(Key::Enter);
    match intent {
        Intent::Stop | Intent::Cancel | Intent::Scroll(_) | Intent::Switch(_) => Risk::Low,
        // A task only plans. Each of its steps is rated on its own.
        Intent::TakeBack | Intent::Note | Intent::Task(_) | Intent::Show(_) => Risk::Low,
        // Research only follows links and reads.
        Intent::Research(_) | Intent::Explain { .. } => Risk::Low,
        Intent::Point(p) => {
            let found = if irreversible(label) || (agrees(label) && irreversible(around)) {
                Risk::Critical
            } else if high || runs_commands(app) {
                Risk::High
            } else {
                Risk::Medium
            };
            found.max(p.harm)
        }
        // Delete is irreversible by name. In a terminal, a key such as Ctrl+M runs a line.
        Intent::Combo(c) => {
            // Space presses whatever has the focus, which is what `label` names.
            let presses = c.key == "space";
            let bad = irreversible(label) || agrees(label) && irreversible(around);
            let found =
                if c.key == "delete" || (c.ctrl || c.alt) && runs_commands(app) || presses && bad {
                    Risk::Critical
                } else if !c.familiar() || runs_commands(app) || presses && high {
                    Risk::High
                } else {
                    Risk::Medium
                };
            found.max(c.harm)
        }
        Intent::Key(k) if k.harmless() && (browser(app) || !k.for_tabs()) => Risk::Low,
        Intent::Key(_) if enter && runs_commands(app) => Risk::Critical,
        // It ends with Enter, so it is rated like that key.
        Intent::Search(_) => {
            if irreversible(label) || irreversible(around) || runs_commands(app) {
                Risk::Critical
            } else if high || sends_on_enter(app) {
                Risk::High
            } else {
                Risk::Medium
            }
        }
        Intent::Open(_) | Intent::Desktop(_) if runs(label) => Risk::High,
        Intent::Key(_)
        | Intent::Press(_)
        | Intent::Type { .. }
        | Intent::Open(_)
        | Intent::Desktop(_)
            if irreversible(label) || ((enter || agrees(label)) && irreversible(around)) =>
        {
            Risk::Critical
        }
        Intent::Key(_) if enter && sends_on_enter(app) => Risk::High,
        Intent::Key(_) | Intent::Press(_) | Intent::Type { .. } if high || runs_commands(app) => {
            Risk::High
        }
        // Opening an icon called "Password list" only shows it.
        Intent::Desktop(_) => Risk::Medium,
        Intent::Open(_) if high => Risk::High,
        Intent::Key(_) | Intent::Press(_) | Intent::Type { .. } | Intent::Open(_) => Risk::Medium,
    }
}

/// What "undo" means after an action.
#[derive(Debug, PartialEq)]
pub enum Reverse {
    Act(Intent),
    /// Return to the window used before.
    Window,
    Nothing,
}
pub fn take_back(done: &Intent, kind: &str, label: &str, app: &str) -> Reverse {
    use Key::*;
    let undo = || Reverse::Act(Intent::Key(Undo));
    let key = |k| Reverse::Act(Intent::Key(k));
    match done {
        Intent::Scroll(lines) => Reverse::Act(Intent::Scroll(-lines)),
        Intent::Key(k) => match k {
            NextTab => key(PreviousTab),
            PreviousTab => key(NextTab),
            NewTab if browser(app) => key(CloseTab),
            CloseTab if browser(app) => key(ReopenTab),
            Key::Back => key(Forward),
            Forward => key(Key::Back),
            ZoomIn => key(ZoomOut),
            ZoomOut => key(ZoomIn),
            Undo => key(Redo),
            Redo | Enter => undo(),
            _ => Reverse::Nothing,
        },
        Intent::Type { .. } => undo(),
        Intent::Search(_) if browser(app) => key(Key::Back),
        Intent::Search(_) => undo(),
        Intent::Point(p) if p.touch == Touch::Drag => undo(),
        Intent::Combo(c) if c.ctrl || c.key == "delete" => undo(),
        Intent::Press(_) => match kind {
            "link" if browser(app) => key(Key::Back),
            "checkbox" => Reverse::Act(Intent::Press(label.to_owned())),
            "button" | "menu" if !browser(app) => undo(),
            _ => Reverse::Nothing,
        },
        Intent::Open(_) | Intent::Desktop(_) | Intent::Switch(_) | Intent::Research(_) => {
            Reverse::Window
        }
        _ => Reverse::Nothing,
    }
}

/// Explicit commands saved under one name.
#[derive(Clone, Debug, PartialEq)]
pub struct Routine {
    pub name: String,
    pub steps: Vec<Intent>,
}
pub const MAX_STEPS: usize = 10;
pub const MAX_ROUTINES: usize = 20;
/// Position 0 is the name, then come the steps. Only commands that work without a model
/// are accepted, so a routine does the same thing every time.
pub fn problems(name: &str, steps: &[String]) -> Vec<usize> {
    let simple = |i: &Intent| matches!(i, Intent::Stop | Intent::Cancel | Intent::Task(_));
    let taken = interpret(name).is_some_and(|i| {
        simple(&i)
            || matches!(
                i,
                Intent::Key(_) | Intent::Scroll(_) | Intent::TakeBack | Intent::Note
            )
    });
    let mut out = Vec::new();
    if !(2..=40).contains(&plain(name).chars().count()) || taken || approval(name).is_some() {
        out.push(0);
    }
    out.extend((0..steps.len()).filter_map(|i| {
        let fine = i < MAX_STEPS && interpret(&steps[i]).is_some_and(|step| !simple(&step));
        (!fine).then_some(i + 1)
    }));
    out
}
pub fn routines(raw: &Value) -> Vec<Routine> {
    let read = |item: &Value| {
        let name = item["name"].as_str()?.trim().to_owned();
        let steps: Vec<String> = item["steps"]
            .as_array()?
            .iter()
            .filter_map(|s| s.as_str().map(str::to_owned))
            .collect();
        if steps.is_empty() || !problems(&name, &steps).is_empty() {
            return None;
        }
        let steps = steps.iter().filter_map(|s| interpret(s)).collect();
        Some(Routine { name, steps })
    };
    let list = raw.as_array().map_or(&[][..], Vec::as_slice);
    list.iter().take(MAX_ROUTINES).filter_map(read).collect()
}
/// "Sabah rutinini aç", "sabah rutini" or "run morning routine".
pub fn routine(heard: &str, list: &[Routine]) -> Option<Result<usize>> {
    let heard = trimmed(heard);
    let words = plain(heard);
    if words.is_empty() {
        return None;
    }
    if let Some(i) = list.iter().position(|r| plain(&r.name) == words) {
        return Some(Ok(i));
    }
    let first = words.split(' ').next()?;
    let last = words.split(' ').next_back()?;
    let rest = if ["çaliştir", "başlat", "aç", "yap", "uygula"].contains(&last) {
        without_last(heard, 1)
    } else if ["run", "start", "open", "do"].contains(&first) {
        without_first(heard, 1)
    } else {
        return None;
    };
    let said = variants(rest);
    let mut hits = (0..list.len()).filter(|&i| {
        variants(&list[i].name)
            .iter()
            .any(|name| said.contains(name))
    });
    let i = hits.next()?;
    Some(if hits.next().is_none() {
        Ok(i)
    } else {
        Err("ambiguous")
    })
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
    /// Follow the window in front instead of staying in one.
    pub everywhere: bool,
    /// Spoken words may answer a question. Typing and clicking always can.
    pub voice: bool,
    /// Every research answer is also saved as a file.
    pub notes: bool,
    /// The model may look at the window.
    pub look: bool,
    /// Programs with their own rule for everything between low and critical.
    apps: Vec<(String, Gate)>,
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
            everywhere: false,
            voice: true,
            notes: false,
            look: true,
            apps: Vec::new(),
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
        let rule = |value: &Value| match value.as_str() {
            Some("now") => Ok(Gate::Now),
            Some("countdown") => Ok(Gate::Countdown(Duration::from_secs(seconds))),
            Some("ask") => Ok(Gate::Ask),
            _ => Err("invalid"),
        };
        let flag = |name: &str| raw[name].as_bool().ok_or("invalid");
        let apps = raw["apps"]
            .as_array()
            .filter(|list| list.len() <= 50)
            .ok_or("invalid")?
            .iter()
            .map(|item| {
                let app = item["app"].as_str().filter(|a| !a.is_empty());
                Ok((app.ok_or("invalid")?.to_lowercase(), rule(&item["rule"])?))
            })
            .collect::<Result<_>>()?;
        Ok(Self {
            low: rule(&raw["low"])?,
            medium: rule(&raw["medium"])?,
            high: rule(&raw["high"])?,
            research: rule(&raw["research"])?,
            together: flag("together")?,
            everywhere: flag("everywhere")?,
            voice: flag("voice")?,
            notes: flag("notes")?,
            look: flag("look")?,
            apps,
            engine: match raw["engine"].as_str() {
                Some("duckduckgo") => "duckduckgo",
                Some("google") => "google",
                Some("bing") => "bing",
                _ => return Err("invalid"),
            },
        })
    }
    pub fn gate(&self, intent: &Intent, risk: Risk, app: &str) -> Gate {
        // First, so nothing below can loosen it.
        if risk == Risk::Critical {
            return Gate::Ask;
        }
        if matches!(intent, Intent::Research(_) | Intent::Explain { .. }) {
            return self.research;
        }
        if risk == Risk::Low {
            return self.low;
        }
        // Opening a program is not an action inside the current one.
        if !matches!(intent, Intent::Open(_) | Intent::Desktop(_))
            && let Some((_, own)) = self
                .apps
                .iter()
                .find(|(name, _)| *name == app.to_lowercase())
        {
            return *own;
        }
        if risk == Risk::High {
            self.high
        } else {
            self.medium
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

/// What the model may answer. The app rebuilds the action from it and rates it again.
#[derive(Debug, PartialEq)]
pub enum Choice {
    Act(Intent, Option<usize>),
    Say(String),
}
/// Actions that only exist while the model sees a picture.
/// Services without a fixed answer format mix up fields that mean the same. A button they
/// saw but that has no id becomes a click at its position. Nothing here lowers a risk.
fn mend(raw: &Value, controls: &[Value], sight: Option<&Sight>) -> Value {
    let mut raw = raw.clone();
    if !raw.is_object() {
        return raw;
    }
    for name in ["id", "x", "y", "to_x", "to_y"] {
        let number = match &raw[name] {
            Value::Null => Some(0.0),
            Value::String(s) => s.trim().parse().ok(),
            Value::Number(n) => n.as_f64(),
            _ => None,
        };
        if let Some(n) = number.filter(|n| (0.0..1e6).contains(n)) {
            raw[name] = json!(n.round() as u64);
        }
    }
    if raw["text"].is_null() {
        raw["text"] = json!("");
    }
    if raw["harm"].is_null() {
        // Left out, so the person is asked.
        raw["harm"] = json!("send");
    }
    let listed = raw["id"]
        .as_u64()
        .is_some_and(|i| i > 0 && i <= controls.len() as u64);
    let placed = raw["x"] != 0 || raw["y"] != 0;
    let text = raw["text"].as_str().unwrap_or("").trim().to_owned();
    if raw["do"] == "press" && !listed && !text.is_empty() {
        let labels = controls.iter().map(|c| c["label"].as_str().unwrap_or(""));
        if let Ok(i) = matching(&text, labels) {
            raw["id"] = json!(i + 1);
        } else if sight.is_some() && placed {
            raw["do"] = json!("click");
        }
    } else if raw["do"] == "click" && listed && !placed {
        raw["do"] = json!("press");
    }
    raw
}
/// Tells the model why its answer could not be used.
pub fn hint(reason: &str, sees: bool) -> String {
    let what = match reason {
        "covered" => "that place is hidden behind something else",
        "notfound" => "no listed control has that id",
        _ => "the answer did not follow the format",
    };
    let how = if sees {
        "Press needs a listed id. If the target is in the screenshot without an id, use click with its x,y and put its name into text."
    } else {
        "Press needs a listed id."
    };
    format!("Your last answer could not be used: {what}. {how}")
}
fn seen(raw: &Value, sight: Option<&Sight>) -> Result<Option<Intent>> {
    let touch = match raw["do"].as_str().ok_or("invalid")? {
        "click" => Some(Touch::Click),
        "double_click" => Some(Touch::Double),
        "right_click" => Some(Touch::Right),
        "drag" => Some(Touch::Drag),
        "key" => None,
        _ => return Ok(None),
    };
    let sight = sight.ok_or("invalid")?;
    let harm = match raw["harm"].as_str().ok_or("invalid")? {
        "none" => Risk::Low,
        "send" => Risk::High,
        "delete_or_pay" => Risk::Critical,
        _ => return Err("invalid"),
    };
    let text = raw["text"].as_str().ok_or("invalid")?.trim();
    let Some(touch) = touch else {
        return Combo::read(text, harm)
            .map(|c| Some(Intent::Combo(c)))
            .ok_or("invalid");
    };
    if text.is_empty() || validate(text).is_err() {
        return Err("invalid");
    }
    let spot = |x: &str, y: &str| {
        sight.place(
            raw[x].as_u64().ok_or("invalid")?,
            raw[y].as_u64().ok_or("invalid")?,
        )
    };
    let at = spot("x", "y")?;
    Ok(Some(Intent::Point(Point {
        touch,
        at,
        to: if touch == Touch::Drag {
            spot("to_x", "to_y")?
        } else {
            at
        },
        label: text.chars().take(100).collect(),
        harm,
    })))
}
/// The listed text field with this id. Without one, the worker finds the search box.
fn field(id: usize, controls: &[Value]) -> Option<usize> {
    id.checked_sub(1)
        .filter(|&i| controls.get(i).is_some_and(|c| c["kind"] == "edit"))
}
pub fn choice(
    raw: &Value,
    heard: &str,
    controls: &[Value],
    sight: Option<&Sight>,
) -> Result<Choice> {
    let raw = &mend(raw, controls, sight);
    if let Some(intent) = seen(raw, sight)? {
        return Ok(Choice::Act(intent, None));
    }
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
                return Err("unsaid");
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
                return Err("unsaid");
            }
            Choice::Act(Intent::Open(text.to_owned()), None)
        }
        "research" => {
            if text.is_empty() || text.len() > MAX_TEXT || validate(text).is_err() {
                return Err("unknown");
            }
            Choice::Act(Intent::Research(text.to_owned()), None)
        }
        // The feature has to be one the person named, otherwise the pointer decides.
        "explain" => Choice::Act(
            Intent::Explain {
                name: (named(text) && text.len() <= 100).then(|| text.to_owned()),
                english: heard.is_ascii() && plain(heard).contains("what"),
            },
            None,
        ),
        "search" => {
            if text.is_empty() || text.len() > 200 || validate(text).is_err() {
                return Err("invalid");
            }
            if !echoes(text, heard) {
                return Err("unsaid");
            }
            Choice::Act(Intent::Search(text.to_owned()), field(id, controls))
        }
        "show" => {
            let i = target()?;
            let label = controls[i]["label"].as_str().ok_or("invalid")?;
            Choice::Act(Intent::Show(label.to_owned()), Some(i))
        }
        // The goal is always the person's own sentence, never the model's version of it.
        "task" => Choice::Act(Intent::Task(heard.to_owned()), None),
        "scroll_down" => Choice::Act(Intent::Scroll(3), None),
        "scroll_up" => Choice::Act(Intent::Scroll(-3), None),
        "undo" => Choice::Act(Intent::TakeBack, None),
        name => Choice::Act(Intent::Key(Key::named(name).ok_or("invalid")?), None),
    })
}

/// One planned step of a task.
#[derive(Debug, PartialEq)]
pub enum Move {
    /// The action, its control and whether the model wrote the text itself.
    Act(Intent, Option<usize>, bool),
    Wait,
    Ask(String),
    /// Something to read, shown on a card while the work goes on.
    Note(String),
    Finish(String),
}
pub fn step(raw: &Value, said: &str, controls: &[Value], sight: Option<&Sight>) -> Result<Move> {
    let raw = &mend(raw, controls, sight);
    if let Some(intent) = seen(raw, sight)? {
        return Ok(Move::Act(intent, None, false));
    }
    let text = raw["text"].as_str().ok_or("invalid")?.trim();
    let short = || text.chars().take(900).collect::<String>();
    let usable = !text.is_empty() && text.len() <= 100 && validate(text).is_ok();
    Ok(match raw["do"].as_str().ok_or("invalid")? {
        "finish" => Move::Finish(short()),
        "ask" if !text.is_empty() => Move::Ask(short()),
        "note" if !text.is_empty() => Move::Note(short()),
        "wait" => Move::Wait,
        "search" if usable => {
            let id = raw["id"].as_u64().unwrap_or(0) as usize;
            let intent = Intent::Search(text.to_owned());
            Move::Act(intent, field(id, controls), !echoes(text, said))
        }
        "switch" if usable => Move::Act(Intent::Switch(text.to_owned()), None, false),
        // Unlike a single command, a task may open what its goal needs.
        "open" if usable => Move::Act(Intent::Open(text.to_owned()), None, false),
        "type" => {
            if text.is_empty() || text.len() > MAX_TEXT || validate(text).is_err() {
                return Err("invalid");
            }
            let id = raw["id"].as_u64().ok_or("invalid")? as usize;
            let i = match id {
                0 => None,
                _ => Some(id - 1).filter(|&i| i < controls.len() && controls[i]["kind"] == "edit"),
            };
            if id != 0 && i.is_none() {
                return Err("invalid");
            }
            let own = !plain(said).contains(&plain(text));
            let intent = Intent::Type {
                text: text.to_owned(),
                field: None,
            };
            Move::Act(intent, i, own)
        }
        "press" | "scroll_down" | "scroll_up" | "undo" | "next_tab" | "previous_tab"
        | "new_tab" | "close_tab" | "back" | "forward" | "reload" | "top" | "bottom" | "enter"
        | "redo" => match choice(raw, said, controls, sight)? {
            Choice::Act(Intent::TakeBack, _) => Move::Act(Intent::Key(Key::Undo), None, false),
            Choice::Act(intent, i) => Move::Act(intent, i, false),
            Choice::Say(_) => return Err("invalid"),
        },
        _ => return Err("invalid"),
    })
}

/// Most steps that may follow one answer without a new look.
const AHEAD: usize = 4;
/// Steps the model is already sure about, such as the other fields of a form. Only listed
/// controls count, and the first one that does not fit ends the list.
pub fn ahead(raw: &Value, said: &str, controls: &[Value]) -> Vec<(Intent, usize, bool)> {
    let steps = raw["then"].as_array().into_iter().flatten().take(AHEAD);
    steps
        .map_while(|s| {
            if !matches!(s["do"].as_str(), Some("press" | "type")) || !s["id"].is_u64() {
                return None;
            }
            match step(s, said, controls, None) {
                Ok(Move::Act(intent, Some(i), own)) => Some((intent, i, own)),
                _ => None,
            }
        })
        .collect()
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
        && !irreversible(label)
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
        assert_eq!(interpret("Geri al"), Some(Intent::TakeBack));
        assert_eq!(interpret("Notlara kaydet."), Some(Intent::Note));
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
    fn questions_about_the_app_and_desktop_icons() {
        let ask = |name: Option<&str>, english| {
            Some(Intent::Explain {
                name: name.map(Into::into),
                english,
            })
        };
        for s in [
            "Bu tuş ne işe yarıyor?",
            "Bu ne işe yarar?",
            "Ya şu videoyu editliyorum, bu tuş neye yarıyor?",
            "şu simge ne",
            "Bu nedir?",
        ] {
            assert_eq!(interpret(s), ask(None, false), "{s}");
        }
        assert_eq!(
            interpret("Bıçak aracı ne işe yarıyor?"),
            ask(Some("Bıçak aracı"), false)
        );
        assert_eq!(interpret("What does this button do?"), ask(None, true));
        assert_eq!(
            interpret("what does the razor tool do"),
            ask(Some("razor tool"), true)
        );
        for s in ["patates ne işe yarar", "hava ne", "what is love", "ne"] {
            assert_eq!(interpret(s), None, "{s}");
        }
        let icon = |s: &str| Some(Intent::Desktop(s.into()));
        assert_eq!(interpret("Masaüstümde Oyun'a tıkla"), icon("Oyun'a"));
        assert_eq!(
            interpret("masaüstündeki Tatil Fotoğrafları'na çift tıkla"),
            icon("Tatil Fotoğrafları'na")
        );
        assert_eq!(interpret("open Game on my desktop"), icon("Game"));
        assert_eq!(
            interpret("Masaüstünü aç"),
            Some(Intent::Open("Masaüstünü".into()))
        );
        assert_eq!(
            site("YouTube.com'u").as_deref(),
            Some("https://youtube.com/")
        );
        for s in [
            "notlar.txt",
            "youtube",
            "a.com/x",
            "kur.exe",
            "a b.com",
            "x.c0m",
        ] {
            assert_eq!(site(s), None, "{s}");
        }
        let desktop = Intent::Desktop("x".into());
        assert_eq!(risk(&desktop, "Kurulum.EXE", "", ""), Risk::High);
        assert_eq!(risk(&desktop, "Tatil", "", ""), Risk::Medium);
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
        let gate = |i: &Intent, label: &str, app: &str| p.gate(i, risk(i, label, app, ""), app);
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
    fn loose() -> Value {
        json!({"low":"now","medium":"now","high":"now","research":"now","seconds":1,"engine":"bing","together":true,"everywhere":true,"voice":true,"notes":false,"look":true,
            "apps":[{"app":"Shop.exe","rule":"now"},{"app":"mail.exe","rule":"ask"}]})
    }
    #[test]
    fn no_setting_stops_the_question_for_deleting_and_paying() {
        let p = Policy::read(&loose()).unwrap();
        let press = Intent::Press("x".into());
        let enter = Intent::Key(Key::Enter);
        let gate = |i: &Intent, label: &str, app: &str, around: &str| {
            p.gate(i, risk(i, label, app, around), app)
        };
        for label in [
            "Sil",
            "SİL",
            "Kalıcı olarak sil",
            "Çöp Kutusunu Boşalt",
            "Kaldır",
            "Şimdi öde",
            "Satın Al",
            "Siparişi tamamla",
            "Delete forever",
            "Remove",
            "Pay now",
            "Buy",
            "Place order",
            "Checkout",
            "Kart numarası",
        ] {
            assert_eq!(gate(&press, label, "shop.exe", ""), Gate::Ask, "{label}");
        }
        // "Yes" means whatever the dialog says.
        for (label, around) in [
            ("Evet", "Bu dosyayı silmek istiyor musun?"),
            ("OK", "Delete 3 items"),
            ("Devam et", "Ödeme"),
        ] {
            assert_eq!(
                gate(&press, label, "shop.exe", around),
                Gate::Ask,
                "{label}"
            );
            assert_eq!(gate(&enter, "", "shop.exe", around), Gate::Ask, "{around}");
        }
        assert_eq!(gate(&enter, "", "pwsh.exe", ""), Gate::Ask);
        // Everything else follows the settings.
        for label in ["Gönder", "Paylaş", "Silver", "Kapat", "Evet"] {
            assert_eq!(gate(&press, label, "shop.exe", ""), Gate::Now, "{label}");
        }
        assert_eq!(gate(&press, "Ara", "MAIL.exe", ""), Gate::Ask);
        assert_eq!(gate(&press, "Ara", "other.exe", ""), Gate::Now);
        let open = Intent::Open("x".into());
        assert_eq!(gate(&open, "Notepad", "mail.exe", ""), Gate::Now);
    }
    #[test]
    fn damaged_settings_are_refused() {
        let raw = json!({"low":"now","medium":"countdown","high":"ask","research":"now","seconds":2,"engine":"duckduckgo","together":false,"everywhere":false,"voice":true,"notes":false,"look":true,"apps":[]});
        assert_eq!(Policy::read(&raw), Ok(Policy::default()));
        for (key, bad) in [
            ("low", json!("yes")),
            ("high", json!(null)),
            ("seconds", json!(0)),
            ("together", json!("yes")),
            ("everywhere", json!(1)),
            ("voice", json!(null)),
            ("engine", json!("https://evil.example")),
            ("apps", json!(null)),
            ("apps", json!([{"app":"a.exe","rule":"never"}])),
            ("apps", json!([{"app":"","rule":"ask"}])),
        ] {
            let mut raw = loose();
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
    fn approval_is_a_clear_phrase() {
        for s in ["İzin ver.", "Onaylıyorum", "Allow once", "approve"] {
            assert_eq!(approval(s).as_deref(), Some(""), "{s}");
        }
        assert_eq!(approval("İzin ver: Sil").as_deref(), Some("sil"));
        assert_eq!(approval("Sil, onaylıyorum").as_deref(), Some("sil"));
        for s in ["evet", "tamam", "izin verme", "yes", "ok", "izin"] {
            assert_eq!(approval(s), None, "{s}");
        }
        assert_eq!(interpret("izin verme"), Some(Intent::Cancel));
        assert!(names("sil", "Dosyayı Sil") && names("şimdi öde", "Şimdi öde"));
        assert!(!names("sil", "Gönder") && !names("", "Sil") && !names("silme", "Sil"));
    }
    #[test]
    fn undo_reverses_what_it_can() {
        let act = |i| Reverse::Act(i);
        let back = |i: &Intent, kind| take_back(i, kind, "Kalın", "msedge.exe");
        assert_eq!(back(&Intent::Scroll(3), ""), act(Intent::Scroll(-3)));
        assert_eq!(
            back(&Intent::Key(Key::CloseTab), ""),
            act(Intent::Key(Key::ReopenTab))
        );
        let press = Intent::Press("x".into());
        assert_eq!(back(&press, "link"), act(Intent::Key(Key::Back)));
        assert_eq!(back(&press, "checkbox"), act(Intent::Press("Kalın".into())));
        assert_eq!(back(&press, "button"), Reverse::Nothing);
        assert_eq!(
            take_back(&press, "button", "x", "notepad.exe"),
            act(Intent::Key(Key::Undo))
        );
        assert_eq!(
            back(&typed("a", None).unwrap(), ""),
            act(Intent::Key(Key::Undo))
        );
        assert_eq!(back(&Intent::Open("x".into()), ""), Reverse::Window);
        assert_eq!(back(&Intent::Key(Key::Reload), ""), Reverse::Nothing);
    }
    #[test]
    fn saved_commands_are_explicit_and_found_by_name() {
        let list = routines(&json!([
            {"name":"Sabah rutini","steps":["Outlook'u aç","Aşağı in"]},
            {"name":"Morning","steps":["open Outlook"]},
            {"name":"Dur","steps":["aşağı in"]},
            {"name":"izin ver","steps":["aşağı in"]},
            {"name":"Aşağı in","steps":["yukarı çık"]},
            {"name":"Boş","steps":[]},
            {"name":"Serbest","steps":["bana güzel bir şey bul"]},
            {"name":"Durdur bizi","steps":["dur"]},
            {"name":7}
        ]));
        let names: Vec<_> = list.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, ["Sabah rutini", "Morning"]);
        assert_eq!(list[0].steps[1], Intent::Scroll(3));
        for s in [
            "Sabah rutinini aç.",
            "sabah rutinini çalıştır",
            "SABAH RUTİNİ",
            "sabah rutini başlat",
        ] {
            assert_eq!(routine(s, &list), Some(Ok(0)), "{s}");
        }
        assert_eq!(routine("run morning routine", &list), Some(Ok(1)));
        for s in ["Not Defteri'ni aç", "sabah hava nasıl", "aşağı in", ""] {
            assert_eq!(routine(s, &list), None, "{s}");
        }
        assert_eq!(
            problems("Sabah", &["aşağı in".into(), "bir şey yap".into()]),
            [2]
        );
        assert_eq!(problems("a", &[]), [0]);
    }
    #[test]
    fn searching_in_the_app_or_page_in_front() {
        let search = |s: &str| Some(Intent::Search(s.into()));
        for (said, words) in [
            ("burada Mehmet Berk Yaltırık ara", "Mehmet Berk Yaltırık"),
            ("Bu sitede kablosuz kulaklık ara.", "kablosuz kulaklık"),
            ("Mehmet Berk Yaltırık'ı burada ara", "Mehmet Berk Yaltırık"),
            ("oyun koltuğu bu sitede arat", "oyun koltuğu"),
            ("search for desk lamps here", "desk lamps"),
            ("search here for desk lamps", "desk lamps"),
            ("search desk lamps on this site", "desk lamps"),
        ] {
            assert_eq!(interpret(said), search(words), "{said}");
        }
        // Calling someone or searching the web is not for the box on this page.
        for other in ["annemi ara", "burada ara", "search for lamps", "ara"] {
            assert!(
                !matches!(interpret(other), Some(Intent::Search(_))),
                "{other}"
            );
        }
        let fields =
            |list: &[&str]| search_box(&list.iter().map(|&s| s.into()).collect::<Vec<_>>());
        assert_eq!(
            fields(&["E-posta", "Ürün, kategori veya marka ara"]),
            Some(1)
        );
        assert_eq!(fields(&["", " searchbox"]), Some(1));
        assert_eq!(fields(&[""]), Some(0));
        assert_eq!(fields(&["E-posta"]), None);
        assert_eq!(fields(&["", ""]), None);

        let c = [
            json!({"kind":"button","label":"Sepetim"}),
            json!({"kind":"edit","label":"Ürün ara"}),
        ];
        let said = "bana mehmet berk yaltırıkın kitaplarını göster";
        let ask = |id: u32, text: &str| {
            choice(&json!({"do":"search","id":id,"text":text}), said, &c, None)
        };
        for (id, found) in [(2, Some(1)), (1, None), (0, None)] {
            assert_eq!(
                ask(id, "Mehmet Berk Yaltırık kitapları"),
                Ok(Choice::Act(
                    search("Mehmet Berk Yaltırık kitapları").unwrap(),
                    found
                ))
            );
        }
        assert_eq!(ask(2, "kredi kartı"), Err("unsaid"));
        assert_eq!(
            step(
                &json!({"do":"search","id":2,"text":"kredi kartı"}),
                said,
                &c,
                None
            ),
            Ok(Move::Act(search("kredi kartı").unwrap(), Some(1), true))
        );
        let rated = |label: &str, app: &str| risk(&search("x").unwrap(), label, app, "");
        assert_eq!(rated("Ürün ara", "chrome.exe"), Risk::Medium);
        assert_eq!(rated("Ara", "powershell.exe"), Risk::Critical);
        assert_eq!(rated("Hesabı sil", "chrome.exe"), Risk::Critical);
    }
    #[test]
    fn a_model_cannot_invent_targets_or_text() {
        let c = [
            json!({"kind":"edit","label":"Name"}),
            json!({"kind":"button","label":"Save"}),
        ];
        let ask = |v: Value| choice(&v, "write Elif there please", &c, None);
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
    fn steps_ahead_only_use_listed_controls() {
        let c = [
            json!({"kind":"edit","label":"Ad"}),
            json!({"kind":"edit","label":"Şehir"}),
            json!({"kind":"button","label":"Kaydet"}),
        ];
        let found = |then: Value| {
            ahead(
                &json!({"do":"type","then":then}),
                "adı Elif, şehri Van yap ve kaydet",
                &c,
            )
        };
        let city = json!({"do":"type","id":2,"text":"Van"});
        let save = json!({"do":"press","id":3,"text":""});
        let row = found(json!([city, save]));
        assert_eq!(row.len(), 2);
        assert_eq!((row[0].1, row[0].2), (1, false));
        assert_eq!(row[1], (press("Kaydet").unwrap(), 2, false));
        // Made-up text keeps its mark, so it is asked about as usual.
        assert!(found(json!([{"do":"type","id":1,"text":"Merhaba"}]))[0].2);
        for bad in [
            json!({"do":"type","id":0,"text":"Van"}),
            json!({"do":"press","id":9,"text":""}),
            json!({"do":"press","id":1,"text":""}),
            json!({"do":"click","id":3,"text":"Kaydet","x":5,"y":5}),
            json!({"do":"open","id":0,"text":"cmd"}),
            json!({"do":"press","text":"Kaydet"}),
            json!("press"),
        ] {
            // Nothing after a step that does not fit is done either.
            assert_eq!(found(json!([city, bad, save])).len(), 1, "{bad}");
        }
        assert_eq!(found(json!(vec![save; 9])).len(), 4);
        assert!(found(Value::Null).is_empty() && found(json!("x")).is_empty());
    }
    #[test]
    fn planned_steps_stay_within_the_window_and_the_rules() {
        let c = [
            json!({"kind":"edit","label":"Ad"}),
            json!({"kind":"button","label":"Kaydet"}),
        ];
        let plan = |v: Value| step(&v, "adımı Elif yap ve kaydet", &c, None);
        let typed = |own| {
            let text = if own { "Merhaba" } else { "Elif" };
            let intent = Intent::Type {
                text: text.into(),
                field: None,
            };
            Ok(Move::Act(intent, Some(0), own))
        };
        assert_eq!(
            plan(json!({"do":"type","id":1,"text":"Elif"})),
            typed(false)
        );
        // Text the model made up is marked, so it can be asked about.
        assert_eq!(
            plan(json!({"do":"type","id":1,"text":"Merhaba"})),
            typed(true)
        );
        assert_eq!(
            plan(json!({"do":"press","id":2,"text":""})),
            Ok(Move::Act(press("Kaydet").unwrap(), Some(1), false))
        );
        assert_eq!(
            plan(json!({"do":"finish","id":0,"text":"Bitti"})),
            Ok(Move::Finish("Bitti".into()))
        );
        assert_eq!(
            plan(json!({"do":"note","id":0,"text":"- Ad\n- Soyad"})),
            Ok(Move::Note("- Ad\n- Soyad".into()))
        );
        for bad in [
            json!({"do":"type","id":2,"text":"Elif"}),
            json!({"do":"type","id":9,"text":"Elif"}),
            json!({"do":"type","id":1,"text":"a\nb"}),
            json!({"do":"press","id":3,"text":""}),
            json!({"do":"open","id":0,"text":""}),
            json!({"do":"task","id":0,"text":"x"}),
            json!({"do":"approve","id":0,"text":"x"}),
        ] {
            assert!(plan(bad.clone()).is_err(), "{bad}");
        }
        assert_eq!(
            interpret("Görev: masaüstünü düzenle"),
            Some(Intent::Task("masaüstünü düzenle".into()))
        );
        assert_eq!(
            interpret("Kaydet nerede?"),
            Some(Intent::Show("Kaydet".into()))
        );
        assert_eq!(
            interpret("show me the Export button"),
            Some(Intent::Show("Export button".into()))
        );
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
    #[test]
    fn answers_in_a_slightly_different_form_still_work() {
        let sight = crate::control::sight::tests::sample();
        let controls = [
            json!({"id":1,"kind":"button","label":"Billing"}),
            json!({"id":2,"kind":"button","label":"Last 30 days"}),
        ];
        let ask = |v: Value, sight| choice(&v, "7 günlük kullanımımı göster", &controls, sight);
        // Seen in the picture, but not in the list of controls.
        let menu = json!({"do":"press","id":0,"text":"Last 7 days","x":600,"y":300,"harm":"none"});
        let Ok(Choice::Act(Intent::Point(p), None)) = ask(menu.clone(), Some(&sight)) else {
            panic!()
        };
        assert_eq!((p.touch, p.label.as_str()), (Touch::Click, "Last 7 days"));
        assert_eq!(ask(menu, None), Err("notfound"));
        // The name of a listed one is enough.
        assert_eq!(
            ask(json!({"do":"press","text":"Last 30 days"}), None),
            Ok(Choice::Act(Intent::Press("Last 30 days".into()), Some(1)))
        );
        assert_eq!(
            ask(
                json!({"do":"click","id":"1","text":"","x":0,"y":0}),
                Some(&sight)
            ),
            Ok(Choice::Act(Intent::Press("Billing".into()), Some(0)))
        );
        // Without a word about harm the person decides.
        let Ok(Choice::Act(i, _)) = ask(
            json!({"do":"click","text":"Menu","x":600.4,"y":"300"}),
            Some(&sight),
        ) else {
            panic!()
        };
        assert_eq!(risk(&i, "Menu", "a.exe", ""), Risk::High);
        assert_eq!(ask(json!("press"), None), Err("invalid"));
        assert_eq!(
            ask(json!({"do":"press","id":9,"text":""}), None),
            Err("notfound")
        );
    }
    #[test]
    fn places_and_keys_need_a_picture_and_keep_their_rules() {
        let sight = crate::control::sight::tests::sample();
        let raw = |what: &str, text: &str, harm: &str| json!({"do":what,"id":0,"text":text,"x":600,"y":300,"to_x":10,"to_y":10,"harm":harm});
        let plan = |v: Value| step(&v, "oyunu başlat", &[], Some(&sight));
        assert_eq!(
            step(&raw("click", "Oyna", "none"), "", &[], None),
            Err("invalid")
        );
        let Ok(Move::Act(click, None, false)) = plan(raw("click", "Oyna", "none")) else {
            panic!()
        };
        let Intent::Point(p) = &click else { panic!() };
        assert_eq!((p.touch, p.at == p.to), (Touch::Click, true));
        assert_eq!(risk(&click, "Oyna", "game.exe", ""), Risk::Medium);
        // The real name counts next to the model's, and so does the question around "yes".
        assert_eq!(
            risk(&click, "Dosyayı sil Oyna", "a.exe", ""),
            Risk::Critical
        );
        assert_eq!(risk(&click, "Evet", "a.exe", "Kaydı sil"), Risk::Critical);
        assert_eq!(risk(&click, "Gönder", "a.exe", ""), Risk::High);
        // The model can only make an action stricter.
        for (harm, expected) in [("send", Risk::High), ("delete_or_pay", Risk::Critical)] {
            let Ok(Move::Act(i, ..)) = plan(raw("click", "Oyna", harm)) else {
                panic!()
            };
            assert_eq!(risk(&i, "Oyna", "a.exe", ""), expected);
            let policy = Policy::default();
            assert_eq!(policy.gate(&i, expected, "a.exe"), Gate::Ask);
        }
        let mut far = raw("click", "Oyna", "none");
        far["x"] = json!(5000);
        assert_eq!(plan(far), Err("invalid"));
        assert_eq!(plan(raw("click", "", "none")), Err("invalid"));
        assert_eq!(plan(raw("click", "Oyna", "maybe")), Err("invalid"));
        let Ok(Move::Act(Intent::Point(drag), ..)) = plan(raw("drag", "Klip", "none")) else {
            panic!()
        };
        assert!(drag.at != drag.to);

        let key = |text: &str| match plan(raw("key", text, "none")) {
            Ok(Move::Act(i @ Intent::Combo(_), ..)) => Some(i),
            _ => None,
        };
        for (text, expected) in [
            ("space", Risk::Medium),
            ("left", Risk::Medium),
            ("c", Risk::Medium),
            ("Ctrl+S", Risk::Medium),
            ("ctrl+w", Risk::High),
            ("alt+f4", Risk::High),
            ("delete", Risk::Critical),
            ("shift+del", Risk::Critical),
        ] {
            assert_eq!(
                risk(&key(text).unwrap(), "", "a.exe", ""),
                expected,
                "{text}"
            );
        }
        assert_eq!(
            risk(&key("space").unwrap(), "Kaydı sil", "a.exe", ""),
            Risk::Critical
        );
        assert_eq!(
            risk(&key("ctrl+m").unwrap(), "", "cmd.exe", ""),
            Risk::Critical
        );
        for text in ["", "enter", "win+r", "ctrl+space", "ctrl", "a+b", "ş"] {
            assert_eq!(key(text), None, "{text}");
        }
        let Some(Intent::Combo(c)) = key("ctrl+shift+left") else {
            panic!()
        };
        assert_eq!(c.name(), "Ctrl+Shift+Left");
        assert_eq!(
            take_back(&key("delete").unwrap(), "", "", "a.exe"),
            Reverse::Act(Intent::Key(Key::Undo))
        );
        assert_eq!(take_back(&click, "", "", "a.exe"), Reverse::Nothing);
    }
}
