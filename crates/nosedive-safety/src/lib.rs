//! Decisions never depend on the planner claiming that an action is safe.
use nosedive_core::command::{Command, Gesture, Target};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Decision {
    Allow,
    Confirm,
    Deny,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    DryRun,
    Guide,
    Background,
    Drive,
}

#[derive(Clone, Copy, Debug)]
pub struct Element<'a> {
    pub id: u32,
    pub label: &'a str,
    pub secure: bool,
    pub revision: u64,
}
#[derive(Clone, Copy, Debug)]
pub struct Scene<'a> {
    pub width: u32,
    pub height: u32,
    pub revision: u64,
    pub elements: &'a [Element<'a>],
    pub secure_focus: bool,
}

impl Scene<'_> {
    pub fn empty(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            revision: 0,
            elements: &[],
            secure_focus: false,
        }
    }
}
/// Lowercase and fold Turkish i variants. Plain lowercasing turns SİL into "si̇l"
/// and KALDIR into "kaldir", which would slip past the word list.
fn folded(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .filter(|&c| c != '\u{307}')
        .map(|c| if c == 'ı' { 'i' } else { c })
        .collect()
}
/// All words are stored in folded form.
pub fn sensitive(label: &str) -> bool {
    let s = folded(label);
    [
        "send",
        "submit",
        "delete",
        "remove",
        "trash",
        "erase",
        "pay",
        "buy",
        "order",
        "transfer",
        "purchase",
        "password",
        "credential",
        "sign in",
        "log in",
        "pin",
        "passcode",
        "secret",
        "token",
        "quit",
        "close",
        "exit",
        "gönder",
        "sil",
        "kaldir",
        "çöp",
        "satin",
        "sipariş",
        "öde",
        "havale",
        "parola",
        "şifre",
        "oturum aç",
        "giriş yap",
        "kapat",
        "çik",
    ]
    .iter()
    .any(|v| s.contains(v))
}

pub fn review(cmd: &Command, scene: Scene<'_>, mode: Mode) -> Decision {
    use Command::*;
    use Decision::*;
    let passive = matches!(
        cmd,
        Text(..)
            | Wait(_)
            | Inspect(_)
            | Clear
            | Arrow(..)
            | Highlight(..)
            | Aim(Gesture::Circle | Gesture::Point, _)
    );
    if (mode == Mode::Guide && !passive)
        || (scene.secure_focus && !matches!(cmd, Clear | Wait(_) | Text(..)))
    {
        return Deny;
    }
    let mut risk = false;
    for t in cmd.targets().into_iter().flatten() {
        match t {
            Target::Pixel(x, y) if u32::from(x) >= scene.width || u32::from(y) >= scene.height => {
                return Deny;
            }
            Target::Element(id) => {
                let mut matches = scene.elements.iter().filter(|e| e.id == id);
                let Some(e) = matches.next() else { return Deny };
                if matches.next().is_some() || e.secure || e.revision != scene.revision {
                    return Deny;
                }
                risk |= sensitive(e.label);
            }
            _ => {}
        }
    }
    if passive {
        return Allow;
    }
    if mode == Mode::Background
        && !matches!(
            cmd,
            Aim(Gesture::Click, Target::Element(_)) | Type(Some(Target::Element(_)), _)
        )
    {
        return Deny;
    }
    if risk {
        return Confirm;
    }
    match cmd {
        Type(_, s) if s.chars().any(char::is_control) => Deny,
        Scroll(..) | Aim(Gesture::Move, _) => Allow,
        // An arbitrary click, chord or text insertion can submit data.
        _ => Confirm,
    }
}

/// Consume a single explicit local answer. Dropping a request or a timeout never acts.
pub struct Pending<'a> {
    command: &'a Command,
    revision: u64,
    expires: Instant,
}
impl<'a> Pending<'a> {
    pub fn new(command: &'a Command, revision: u64, now: Instant) -> Self {
        Self {
            command,
            revision,
            expires: now + Duration::from_secs(15),
        }
    }
    pub fn approve(
        self,
        answer: Option<bool>,
        now: Instant,
        scene: Scene<'_>,
        mode: Mode,
    ) -> Option<&'a Command> {
        (answer == Some(true)
            && now < self.expires
            && self.revision == scene.revision
            && matches!(mode, Mode::Drive | Mode::Background)
            && review(self.command, scene, mode) == Decision::Confirm)
            .then_some(self.command)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Decision::*;
    #[test]
    fn high_impact_inputs_always_ask() {
        let scene = Scene::empty(100, 100);
        for line in [
            "press enter",
            "press ctrl+enter",
            "press delete",
            "press cmd+q",
            "press alt+f4",
            "press ctrl+w",
            "click 10 10",
            "type my password",
            "type send",
            "type pay",
            "hold ctrl",
            "visit https://example.org",
        ] {
            assert_eq!(
                review(&line.parse().unwrap(), scene, Mode::Drive),
                Confirm,
                "{line}"
            );
        }
        for word in [
            "Send",
            "Delete",
            "Purchase",
            "Pay",
            "Credentials",
            "Quit app",
            "Close tab",
            "Şifre",
            "Gönder",
            "Sil",
            "Öde",
            "Kapat",
            "SİL",
            "KALDIR",
            "SATIN AL",
            "ŞİFRE",
            "ÇIKIŞ",
            "Çıkış yap",
            "SİPARİŞ VER",
            "GİRİŞ YAP",
            "DELETE",
        ] {
            assert!(sensitive(word), "{word}")
        }
        for word in ["Ara", "İLERİ", "Kaydet", "Dışa aktar", "Gizlilik", "Search"] {
            assert!(!sensitive(word), "{word}")
        }
    }
    #[test]
    fn secure_stale_and_unknown_targets_fail_closed() {
        let mut scene = Scene::empty(10, 10);
        let elements = [
            Element {
                id: 1,
                label: "",
                secure: true,
                revision: 0,
            },
            Element {
                id: 2,
                label: "submit",
                secure: false,
                revision: 1,
            },
        ];
        scene.elements = &elements;
        for line in [
            "inspect #1",
            "type #1 abc",
            "click #2",
            "click #3",
            "drag 1 2 10 5",
            "click 0 10",
        ] {
            assert_eq!(review(&line.parse().unwrap(), scene, Mode::Drive), Deny);
        }
        scene.secure_focus = true;
        assert_eq!(
            review(&"type secret".parse().unwrap(), scene, Mode::Drive),
            Deny
        );
        assert_eq!(
            review(&"inspect".parse().unwrap(), scene, Mode::Drive),
            Deny
        );
    }
    #[test]
    fn no_implicit_approval() {
        let now = Instant::now();
        let scene = Scene::empty(100, 100);
        let cmd = "press enter".parse().unwrap();
        let ask = || Pending::new(&cmd, 0, now);
        for answer in [None, Some(false)] {
            assert!(ask().approve(answer, now, scene, Mode::Drive).is_none())
        }
        assert!(
            ask()
                .approve(
                    Some(true),
                    now + Duration::from_secs(15),
                    scene,
                    Mode::Drive
                )
                .is_none()
        );
        assert!(
            ask()
                .approve(
                    Some(true),
                    now,
                    Scene {
                        revision: 1,
                        ..scene
                    },
                    Mode::Drive
                )
                .is_none()
        );
        for mode in [Mode::Guide, Mode::DryRun, Mode::Background] {
            assert!(ask().approve(Some(true), now, scene, mode).is_none())
        }
        assert!(ask().approve(Some(true), now, scene, Mode::Drive).is_some());
    }
}
