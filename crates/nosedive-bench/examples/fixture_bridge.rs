//! Isolated benchmark adapter. Contains no system input or screen capture.
use nosedive_brain::{FIXTURE, Session};
use nosedive_core::command::{Command, Gesture, Lines, Message, Target};
use nosedive_models::LocalVision;
use nosedive_safety::{Decision, Mode};
use serde_json::{Value, json};
use std::io::{self, BufRead, Read, Write};

fn step(session: &mut Session<'_>, cmd: Command) -> Result<Value, &'static str> {
    let event = session.preview(&cmd);
    if event.decision == Decision::Deny {
        return Err("blocked");
    }
    let mut result = match cmd {
        Command::Scroll(x, y) => json!({"line":format!("scroll 400 320 {x} {y}")}),
        Command::Type(Some(Target::Element(n)), s) => json!({"line":format!("type #{n} \"{s}\"")}),
        Command::Aim(Gesture::Click, Target::Element(n)) => json!({"line":format!("press #{n}")}),
        Command::Aim(Gesture::Click, Target::Pixel(x, y)) => {
            json!({"line":format!("click {x} {y}")})
        }
        Command::Key(_, k) if k == "cmd+f" || k == "ctrl+f" => json!({"line":format!("press {k}")}),
        Command::Text(Message::Say, s) => json!({"say":s}),
        Command::Text(Message::Done, _) => json!({"done":true}),
        _ => return Err("unsupported fixture request"),
    };
    result["confirm"] = json!(event.decision == Decision::Confirm);
    Ok(result)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let vision = if let Some(model) = std::env::args().nth(1) {
        let port = std::env::args().nth(2).ok_or("expected port")?.parse()?;
        Some(LocalVision::new(port, &model)?)
    } else {
        None
    };
    let mut session = Session::new(Mode::DryRun, FIXTURE);
    let mut stream = Lines::default();
    let mut input = io::stdin().lock();
    let mut line = String::new();
    println!("{}", json!({"ready":true}));
    io::stdout().flush()?;
    loop {
        line.clear();
        if (&mut input).take(5 * 1024 * 1024).read_line(&mut line)? == 0 {
            break;
        }
        let req: Value = serde_json::from_str(&line)?;
        let mut out = Vec::new();
        if let Some(goal) = req["goal"].as_str() {
            let planner = vision.as_ref().ok_or("no model selected")?;
            match planner.next(
                goal,
                req["progress"].as_str().ok_or("no history")?,
                req["jpeg"].as_str().ok_or("no image")?,
            ) {
                Ok(next) => out.push(serde_json::to_value(next)?),
                Err(message) => out.push(json!({"error":message})),
            }
        } else if let Some(text) = req["start"].as_str() {
            session = Session::new(Mode::DryRun, FIXTURE);
            stream = Lines::default();
            let clean = text.trim_end_matches('.');
            if let Ok(cmd) = session.parse(clean) {
                out.push(step(&mut session, cmd)?)
            } else if let Some(elements) = req.get("elements") {
                let snapshot = serde_json::from_value::<Vec<nosedive_brain::targets::Element>>(
                    elements.clone(),
                )?;
                if let Some(commands) = nosedive_brain::targets::resolve(clean, &snapshot) {
                    for cmd in commands {
                        out.push(step(&mut session, cmd)?)
                    }
                }
            }
        } else if let Some(chunk) = req["delta"].as_str() {
            stream.feed(chunk.as_bytes(), |cmd| {
                out.push(step(&mut session, cmd)?);
                Ok(())
            })?;
        } else {
            return Err("invalid request".into());
        }
        println!("{}", json!(out));
        io::stdout().flush()?;
    }
    Ok(())
}
