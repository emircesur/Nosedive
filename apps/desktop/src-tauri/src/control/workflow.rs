use nosedive_core::command::{Command, Gesture, Target, validate};
use nosedive_safety::{Decision, Element, Mode, Scene, review};
use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

pub type Result<T> = std::result::Result<T, &'static str>;
pub const TTL: Duration = Duration::from_secs(15);
pub const PICK: Duration = Duration::from_secs(3);

#[derive(Debug, PartialEq)]
pub(super) enum Operation {
    Assist { model: String, goal: String },
    Point,
    Invoke,
    Replace(String),
    Click,
    Wheel(i16),
}

impl Operation {
    pub fn new(action: &str, value: String) -> Result<Self> {
        if action == "assist" && value.len() <= 4096 {
            let v: serde_json::Value = serde_json::from_str(&value).map_err(|_| "invalid")?;
            let goal = v["goal"].as_str().ok_or("invalid")?.trim();
            let model = v["model"].as_str().ok_or("invalid")?;
            if !goal.is_empty() && goal.len() <= 512 && validate(goal).is_ok() && !model.is_empty()
            {
                return Ok(Self::Assist {
                    model: model.to_owned(),
                    goal: goal.to_owned(),
                });
            }
        }
        if action != "replace" && !value.is_empty() {
            return Err("invalid");
        }
        match action {
            "point" => Ok(Self::Point),
            "invoke" => Ok(Self::Invoke),
            "click" => Ok(Self::Click),
            "down" => Ok(Self::Wheel(3)),
            "up" => Ok(Self::Wheel(-3)),
            "replace"
                if !value.trim().is_empty() && value.len() <= 512 && validate(&value).is_ok() =>
            {
                Ok(Self::Replace(value))
            }
            _ => Err("invalid"),
        }
    }
    pub fn drive(&self) -> bool {
        matches!(self, Self::Click | Self::Wheel(_))
    }
    pub fn check(&self, label: &str, secure: bool) -> Result<()> {
        let target = Target::Element(1);
        let (cmd, mode) = match self {
            Self::Assist { .. } => return Err("invalid"),
            Self::Replace(value) => (
                Command::Type(Some(target), value.to_owned()),
                Mode::Background,
            ),
            Self::Invoke => (Command::Aim(Gesture::Click, target), Mode::Background),
            Self::Click => (Command::Aim(Gesture::Click, target), Mode::Drive),
            Self::Wheel(lines) => (Command::Scroll(0, *lines), Mode::Drive),
            Self::Point => (Command::Aim(Gesture::Point, target), Mode::Guide),
        };
        let scene = Scene {
            width: 1,
            height: 1,
            revision: 1,
            secure_focus: secure,
            elements: &[Element {
                id: 1,
                label,
                secure,
                revision: 1,
            }],
        };
        if review(&cmd, scene, mode) == Decision::Deny {
            Err("protected")
        } else {
            Ok(())
        }
    }
}

#[derive(Default)]
enum Stage {
    #[default]
    Picking,
    Review(String, Instant),
    Approved(Instant, u32),
    Consumed,
    Finished,
    Cancelled,
}

#[derive(Default)]
pub(super) struct Request(Mutex<Stage>, bool);

impl Request {
    pub fn new(multiple: bool) -> Self {
        Self(Mutex::default(), multiple)
    }
    pub fn advance(&self) -> Result<()> {
        let mut stage = self.0.lock().map_err(|_| "busy")?;
        if !matches!(*stage, Stage::Consumed) {
            return Err("cancelled");
        }
        *stage = Stage::Picking;
        Ok(())
    }
    pub fn cancel(&self) {
        if let Ok(mut stage) = self.0.lock()
            && !matches!(*stage, Stage::Finished)
        {
            *stage = Stage::Cancelled
        }
    }
    pub fn pending(&self) -> Result<()> {
        match *self.0.lock().map_err(|_| "busy")? {
            Stage::Cancelled | Stage::Finished => Err("cancelled"),
            _ => Ok(()),
        }
    }
    pub fn offer(&self, now: Instant) -> Result<String> {
        let mut stage = self.0.lock().map_err(|_| "busy")?;
        if !matches!(*stage, Stage::Picking) {
            return Err("cancelled");
        }
        let key = uuid::Uuid::new_v4().to_string();
        *stage = Stage::Review(key.clone(), now + TTL);
        Ok(key)
    }
    pub fn approve(&self, token: &str, now: Instant, stamp: u32) -> Result<()> {
        let mut stage = self.0.lock().map_err(|_| "busy")?;
        match &*stage {
            Stage::Review(_, expires) if now >= *expires => Err("expired"),
            Stage::Review(key, expires) if key == token => {
                *stage = Stage::Approved((*expires).min(now + Duration::from_millis(1500)), stamp);
                Ok(())
            }
            _ => Err("cancelled"),
        }
    }
    pub fn approved(&self, now: Instant) -> Result<bool> {
        match *self.0.lock().map_err(|_| "busy")? {
            Stage::Review(_, expires) | Stage::Approved(expires, _) if now >= expires => {
                Err("expired")
            }
            Stage::Approved(..) => Ok(true),
            Stage::Review(..) => Ok(false),
            _ => Err("cancelled"),
        }
    }
    pub fn check_input(&self, now: Instant, stamp: u32, commit: bool) -> Result<()> {
        let mut stage = self.0.lock().map_err(|_| "busy")?;
        match *stage {
            Stage::Approved(expires, _) if now >= expires => {
                *stage = Stage::Cancelled;
                Err("expired")
            }
            Stage::Approved(_, original) if stamp != original => {
                *stage = Stage::Cancelled;
                Err("takeover")
            }
            Stage::Approved(..) => {
                if commit {
                    *stage = if self.1 {
                        Stage::Consumed
                    } else {
                        Stage::Finished
                    }
                }
                Ok(())
            }
            _ => Err("cancelled"),
        }
    }
}

#[derive(Default)]
pub(super) struct Escape {
    down: bool,
    previous: Option<Instant>,
}

impl Escape {
    pub fn sample(&mut self, held: bool, now: Instant) -> bool {
        let edge = held && !self.down;
        self.down = held;
        edge && self
            .previous
            .replace(now)
            .is_some_and(|t| now.saturating_duration_since(t) <= Duration::from_secs(1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unknown_actions_and_secrets_blocked() {
        assert!(Operation::new("press", String::new()).is_err());
        assert!(Operation::new("click", "payload".into()).is_err());
        for s in ["", "line\nbreak", "a\u{202e}b", &"x".repeat(513)] {
            assert!(Operation::new("replace", s.into()).is_err())
        }
        for op in [
            Operation::Click,
            Operation::Invoke,
            Operation::Replace("test".into()),
            Operation::Wheel(3),
            Operation::Point,
        ] {
            assert!(op.check("control", true).is_err());
            assert!(op.check("control", false).is_ok())
        }
    }
    #[test]
    fn only_one_fresh_confirmation() {
        let now = Instant::now();
        let req = Request::default();
        assert!(req.approve("", now, 1).is_err());
        let token = req.offer(now).unwrap();
        assert!(req.approve("wrong", now, 1).is_err());
        assert!(!req.approved(now).unwrap());
        req.approve(&token, now, 1).unwrap();
        assert!(req.approve(&token, now, 1).is_err());
        req.check_input(now, 1, true).unwrap();
        assert!(req.check_input(now, 1, true).is_err());
    }
    #[test]
    fn no_implicit_actions_or_late_workers() {
        let now = Instant::now();
        let req = Request::default();
        let token = req.offer(now).unwrap();
        assert_eq!(req.approve(&token, now + TTL, 5), Err("expired"));
        let req = Request::default();
        req.approve(&req.offer(now).unwrap(), now, 4).unwrap();
        assert_eq!(req.check_input(now, 5, true), Err("takeover"));
        assert_eq!(req.check_input(now, 4, true), Err("cancelled"));
        let req = Request::default();
        req.approve(&req.offer(now).unwrap(), now, 4).unwrap();
        assert_eq!(
            req.check_input(now + Duration::from_secs(2), 4, true),
            Err("expired")
        );
        req.cancel();
        assert!(req.check_input(now, 4, true).is_err());
    }
    #[test]
    fn escape_requires_two_distinct_presses() {
        let mut esc = Escape::default();
        let t = Instant::now();
        assert!(!esc.sample(true, t));
        assert!(!esc.sample(true, t));
        assert!(!esc.sample(false, t));
        assert!(!esc.sample(true, t + Duration::from_secs(2)));
        assert!(!esc.sample(false, t + Duration::from_secs(2)));
        assert!(esc.sample(true, t + Duration::from_millis(2300)));
    }
}
