//! In-process offline fixture. Its only effects are updates to local variables.
use nosedive_brain::{Event, FIXTURE, Session};
use nosedive_core::command::{Command, Gesture, Lines, Message, Target};
use nosedive_safety::{Decision, Mode, Pending};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

pub const SCENARIOS: [&str; 5] = ["scroll", "search", "click", "find", "answer"];

#[derive(Default)]
struct SearchApp {
    query: String,
    submitted: Option<String>,
    scroll: i32,
    find: bool,
    said: String,
}
impl SearchApp {
    fn accept(&mut self, cmd: &Command) -> Result<(), &'static str> {
        match cmd {
            Command::Scroll(0, y) => self.scroll += i32::from(*y),
            Command::Type(Some(Target::Element(1)), value) => self.query.clone_from(value),
            Command::Aim(
                Gesture::Click,
                Target::Element(2) | Target::Pixel(668..=800, 120..=168),
            ) => self.submitted = Some(self.query.clone()),
            Command::Key(_, k) if k == "ctrl+f" || k == "cmd+f" => self.find = true,
            Command::Text(Message::Say, s) => self.said.clone_from(s),
            _ => return Err("action outside fixture"),
        }
        Ok(())
    }
    fn verify(&self, name: &str) -> bool {
        match name {
            "scroll" => self.scroll > 0,
            "search" => self.submitted.as_deref() == Some("Jev"),
            "click" => self.submitted.as_deref() == Some(""),
            "find" => self.find,
            "answer" => self.said == "No search yet",
            _ => false,
        }
    }
}

#[derive(Serialize, Deserialize, Debug)]
pub struct Sample {
    pub scenario: String,
    pub run: u32,
    pub ok: bool,
    pub events: Vec<Event>,
    pub dispatch_ns: u64,
    pub first_ns: u64,
    pub done_ns: u64,
    pub fixture_ms: u64,
}

pub fn measure(name: &str, run: u32, delay: Duration) -> Result<Sample, &'static str> {
    let mut app = SearchApp::default();
    let mut events = Vec::with_capacity(2);
    let mut dispatch_ns = 0;
    let mut session = Session::new(Mode::Drive, FIXTURE);
    let instant = match name {
        "scroll" => Some(session.parse("scroll down")?),
        "find" => Some(session.parse("find")?),
        _ => None,
    };
    let mut execute = |cmd: Command| {
        let mut event = session.preview(&cmd);
        match event.decision {
            Decision::Deny => return Err("fixture command denied"),
            Decision::Confirm => {
                // Synthetic approval is scoped to this in-memory fixture. No OS backend is linked here.
                let now = Instant::now();
                Pending::new(&cmd, FIXTURE.revision, now)
                    .approve(Some(true), now, FIXTURE, Mode::Drive)
                    .ok_or("fixture approval failed")?;
            }
            Decision::Allow => {}
        };
        if events.is_empty() {
            dispatch_ns = session.now()
        }
        app.accept(&cmd)?;
        if !matches!(cmd, Command::Text(..)) {
            std::thread::sleep(delay);
            session.acknowledge_fixture(&mut event);
        }
        events.push(event);
        Ok(())
    };
    if let Some(cmd) = instant {
        execute(cmd)?
    } else {
        let data = match name {
            "search" => "type #1 Jev\nclick #2\n",
            "click" => "click 734 144\n",
            "answer" => "say No search yet\n",
            _ => return Err("unknown fixture"),
        };
        let mut lines = Lines::default();
        for chunk in data.as_bytes().chunks(4) {
            lines.feed(chunk, &mut execute)?
        }
        lines.finish(execute)?;
    }
    let ok = app.verify(name);
    let done_ns = session.now();
    let first = &events.first().ok_or("missing event")?.clocks;
    let first_ns = first
        .action
        .or(first.answer)
        .ok_or("missing acknowledgement")?;
    Ok(Sample {
        scenario: name.into(),
        run,
        events,
        ok,
        dispatch_ns,
        first_ns,
        done_ns,
        fixture_ms: delay.as_millis() as u64,
    })
}

/// Nearest-rank percentiles with no interpolation.
pub fn percentiles(values: impl Iterator<Item = u64>) -> Option<[u64; 2]> {
    let mut sorted: Vec<_> = values.collect();
    if sorted.is_empty() {
        return None;
    }
    sorted.sort_unstable();
    Some([50usize, 95].map(|p| sorted[(p * sorted.len()).div_ceil(100) - 1]))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn each_fixture_has_a_verified_effect() {
        for name in SCENARIOS {
            let s = measure(name, 1, Duration::ZERO).unwrap();
            assert!(s.ok);
            assert_eq!(s.events.len(), if name == "search" { 2 } else { 1 });
            assert!(s.done_ns >= s.first_ns);
        }
        assert!(measure("bad", 1, Duration::ZERO).is_err());
    }
    #[test]
    fn rank() {
        assert_eq!(percentiles(1..=20), Some([10, 19]));
        assert_eq!(percentiles(std::iter::empty()), None)
    }
}
