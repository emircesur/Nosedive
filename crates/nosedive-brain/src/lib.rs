//! Streaming planner boundary and privacy-preserving timing records.
pub mod plans;
pub mod targets;
use nosedive_core::{
    command::{Command, Lines, Message, Result},
    instant::InstantCommands,
};
use nosedive_safety::{Decision, Element, Mode, Scene, review};
use serde::{Deserialize, Serialize};
use std::time::Instant;

pub const FIXTURE: Scene<'static> = Scene {
    width: 872,
    height: 576,
    revision: 1,
    secure_focus: false,
    elements: &[
        Element {
            id: 1,
            label: "Search",
            secure: false,
            revision: 1,
        },
        Element {
            id: 2,
            label: "Find",
            secure: false,
            revision: 1,
        },
        Element {
            id: 3,
            label: "Delete",
            secure: false,
            revision: 1,
        },
        Element {
            id: 4,
            label: "",
            secure: true,
            revision: 1,
        },
    ],
};

/// All timestamps are elapsed nanoseconds from the local request boundary.
#[derive(Clone, Default, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Clocks {
    pub endpoint: u64,
    pub feedback: u64,
    pub pointer: Option<u64>,
    pub action: Option<u64>,
    pub answer: Option<u64>,
    pub done: u64,
}
#[derive(Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Event {
    pub step: u32,
    pub verb: String,
    pub decision: Decision,
    pub clocks: Clocks,
}
impl Event {
    /// A replay is data only. Reject arbitrary strings, terminal controls and inconsistent clocks.
    pub fn decode(line: &str) -> Result<Self> {
        if line.len() > 1024 {
            return Err("event too large");
        }
        let event: Self = serde_json::from_str(line).map_err(|_| "invalid event")?;
        let c = &event.clocks;
        if event.step == 0
            || !matches!(
                event.verb.as_str(),
                "move"
                    | "click"
                    | "double"
                    | "drag"
                    | "scroll"
                    | "type"
                    | "press"
                    | "hold"
                    | "release"
                    | "wait"
                    | "inspect"
                    | "say"
                    | "done"
                    | "task"
                    | "note"
                    | "open"
                    | "visit"
                    | "point"
                    | "circle"
                    | "arrow"
                    | "highlight"
                    | "clear"
            )
            || c.endpoint > c.feedback
            || c.feedback > c.done
            || [c.pointer, c.action, c.answer]
                .into_iter()
                .flatten()
                .any(|x| x < c.feedback || x > c.done)
        {
            return Err("invalid sample");
        }
        Ok(event)
    }
}

pub struct Session<'a> {
    pub mode: Mode,
    pub scene: Scene<'a>,
    start: Instant,
    step: u32,
    shortcuts: InstantCommands,
}
impl<'a> Session<'a> {
    pub fn new(mode: Mode, scene: Scene<'a>) -> Self {
        Self {
            mode,
            scene,
            start: Instant::now(),
            step: 0,
            shortcuts: InstantCommands::default(),
        }
    }
    pub fn now(&self) -> u64 {
        self.start.elapsed().as_nanos() as u64
    }
    pub fn parse(&mut self, s: &str) -> Result<Command> {
        self.shortcuts
            .recognize(s, Instant::now())
            .map_or_else(|| s.parse(), Ok)
    }

    pub fn preview(&mut self, cmd: &Command) -> Event {
        let clocks = Clocks {
            feedback: self.now(),
            ..Clocks::default()
        };
        let decision = review(cmd, self.scene, self.mode);
        self.step += 1;
        let mut event = Event {
            step: self.step,
            verb: cmd.verb().into(),
            decision,
            clocks,
        };
        if decision != Decision::Deny && cmd.targets()[0].is_some() {
            event.clocks.pointer = Some(self.now())
        }
        if matches!(cmd, Command::Text(Message::Say, _)) {
            event.clocks.answer = Some(self.now())
        }
        event.clocks.done = self.now();
        event
    }
    pub fn acknowledge_fixture(&self, event: &mut Event) {
        event.clocks.action = Some(self.now());
        event.clocks.done = self.now();
    }
}

/// The demo provider emits fragmented bytes, including split multibyte sequences.
pub fn demo(mut dispatch: impl FnMut(Command) -> Result<()>) -> Result<()> {
    let mut parser = Lines::default();
    let plan =
        "inspect #1\npoint #1\ntype #1 \"Nosedive\"\nclick #2\nsay Search preview ready ✓\ndone\n";
    for bytes in plan.as_bytes().chunks(5) {
        parser.feed(bytes, &mut dispatch)?
    }
    parser.finish(dispatch)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn logs_contain_no_user_input() {
        let mut s = Session::new(Mode::DryRun, FIXTURE);
        for text in [
            "type supersecret",
            "say secret",
            "note private",
            "visit https://example.com/?token=private",
        ] {
            let event = s.preview(&text.parse().unwrap());
            let json = serde_json::to_string(&event).unwrap();
            assert!(
                !json.contains("private") && !json.contains("secret") && !json.contains("example")
            );
            assert_eq!(event, Event::decode(&json).unwrap());
            assert!(event.clocks.action.is_none());
        }
    }
    #[test]
    fn demo_is_inert() {
        let mut s = Session::new(Mode::DryRun, FIXTURE);
        let mut log = Vec::new();
        demo(|cmd| {
            log.push(s.preview(&cmd));
            Ok(())
        })
        .unwrap();
        assert_eq!(log.len(), 6);
        assert!(log.iter().all(|e| e.clocks.action.is_none()));
        assert_eq!(log[3].decision, Decision::Confirm);
        assert!(log[4].clocks.answer.is_some());
        assert!(Event::decode("click 3 4").is_err());
    }
}
