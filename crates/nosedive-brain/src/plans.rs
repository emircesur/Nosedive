//! Bounded, stateless plans shared by desktop model responses and compact MCP.
use crate::{FIXTURE, Session};
use nosedive_safety::{Decision, Mode};
use serde::Serialize;

const CATALOG: &[&str] = &[
    "observe fixture: 872x576, #1 Search field, #2 Find button, #3 Delete button",
    "pointer: move 22 30 | click #2 | double 45 60 | drag #1 90 40",
    "scroll: scroll 0 4 | aşağı kaydır | yukarı kaydır",
    "keyboard: type #1 hello | press ctrl+tab | hold shift | release shift",
    "context: inspect | inspect #1 | wait 250 | note short replies",
    "guide: point #1 | circle 40 30 | arrow #1 #2 | highlight 20 30 60 80 | clear",
    "launch: open Safari | visit https://example.org",
    "message: say Ready | task review | done",
];

pub fn search(query: &str) -> String {
    if query.len() > 64 || query.trim().is_empty() {
        return String::new();
    }
    let q = query.trim().to_lowercase();
    CATALOG
        .iter()
        .copied()
        .filter(|line| q == "*" || line.to_lowercase().contains(&q))
        .collect::<Vec<_>>()
        .join("\n")
}

#[derive(Debug, Serialize)]
pub struct Step {
    pub verb: String,
    pub decision: Decision,
}

/// Never expose the user-supplied payload to the caller or carry state between requests.
pub fn preview(plan: &str) -> Result<Vec<Step>, &'static str> {
    if plan.len() > 4096 || !(1..=8).contains(&plan.lines().count()) {
        return Err("size");
    }
    let mut session = Session::new(Mode::DryRun, FIXTURE);
    let commands = plan
        .lines()
        .map(|line| {
            if line.trim().is_empty() || line.contains(char::is_control) {
                return Err("syntax");
            }
            session.parse(line)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut result = Vec::new();
    for cmd in commands {
        let event = session.preview(&cmd);
        result.push(Step {
            verb: event.verb,
            decision: event.decision,
        });
        if event.decision != Decision::Allow || cmd.verb() == "done" {
            break;
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn batches_are_bounded_and_stateless() {
        for s in [
            "",
            "scroll 0 1\n\nclick #1",
            "process.exit()",
            "again",
            "point #1\nsudo",
        ] {
            assert!(preview(s).is_err(), "{s}");
        }
        assert!(preview(&"point #1\n".repeat(9)).is_err());
        assert!(preview(&"x".repeat(4097)).is_err());
        assert_eq!(preview("aşağı kaydır\ntekrar").unwrap().len(), 2);
        assert!(preview("tekrar").is_err());
        assert!(!search("*").contains("#4"));
        assert_eq!(search("keyboard").lines().count(), 1);
    }
    #[test]
    fn review_is_terminal_and_redacted() {
        let rows = preview("point #1\ntype #1 confidential\nclick #2").unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1].decision, Decision::Confirm);
        assert!(
            !serde_json::to_string(&rows)
                .unwrap()
                .contains("confidential")
        );
        let rows = preview("type #4 unsafe\npoint #1").unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].decision, Decision::Deny);
    }
}
