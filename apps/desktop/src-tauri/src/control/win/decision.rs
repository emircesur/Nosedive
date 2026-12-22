//! Candidate normalization and ranking adapted from DeskDive's LocalDecider
//! Copyright (c) 2026 DeskDive contributors. MIT, see THIRD_PARTY_NOTICES.md.
use super::*;
fn normalized(text: &str) -> String {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
        .replace('İ', "i")
        .to_lowercase()
}
fn rank(query: &str, items: &[Value]) -> Result<Option<Value>> {
    let query = normalized(query);
    let subject = query.strip_prefix("the ").unwrap_or(&query);
    let subject = subject
        .strip_suffix(" button")
        .or_else(|| subject.strip_suffix(" düğmesi"))
        .unwrap_or(subject);
    let mut best = 0;
    let mut winner = None;
    for item in items {
        if item["kind"] != "button" {
            continue;
        }
        let label = normalized(item["label"].as_str().ok_or("invalid")?);
        if label.is_empty() {
            continue;
        }
        let score = if label == query {
            2
        } else if label == subject {
            1
        } else {
            continue;
        };
        if score > best {
            best = score;
            winner = Some(json!({"id":item["id"],"text":""}));
        } else if score == best {
            winner = None;
        }
    }
    if best > 0 && winner.is_none() {
        return Err("ambiguous");
    }
    Ok(winner)
}
fn local(goal: &str, scene: &Value) -> Result<Option<Value>> {
    let controls = scene["controls"].as_array().ok_or("invalid")?;
    let count = scene["submitted"].as_array().ok_or("invalid")?.len();
    let Some(step) = goal.split('>').nth(count).map(str::trim) else {
        return Ok(Some(json!({"id":0,"text":""})));
    };
    if step.is_empty() {
        return Err("invalid");
    }
    if let Some((verb, rest)) = step.split_once(' ') {
        match normalized(verb).as_str() {
            "type" | "yaz" => {
                let mut edits = controls.iter().filter(|v| v["kind"] == "edit");
                let first = edits.next().ok_or("unsupported")?;
                if edits.next().is_some() {
                    return Err("ambiguous");
                }
                return Ok(Some(json!({"id":first["id"],"text":rest.trim()})));
            }
            "press" | "click" | "bas" | "tıkla" => return rank(rest, controls),
            _ => (),
        }
    }
    rank(step, controls)
}
pub(super) fn next(route: &str, brain: Option<&Brain>, goal: &str, scene: Value) -> Result<Value> {
    if route == "rules" || route.starts_with("auto:") {
        // Natural-language tasks need the complete history on subsequent rounds.
        if goal.contains('>') || scene["submitted"] == json!([]) || route == "rules" {
            if let Some(p) = local(goal, &scene)? {
                return Ok(p);
            }
            if route == "rules" || goal.contains('>') {
                return Err("unsupported");
            }
        }
    }
    if route.starts_with("auto:")
        && !goal.contains('>')
        && scene["submitted"].as_array().is_some_and(|v| !v.is_empty())
    {
        let previous = &scene["submitted"][0]["control"];
        if local(goal, &json!({"submitted":[],"controls":[previous]}))?.is_some() {
            return Ok(json!({"id":0,"text":""}));
        }
    }
    brain.ok_or("nomodel")?.next(goal, scene)
}
#[test]
fn local_steps_and_ambiguity() {
    let mut scene = json!({"controls":[{"id":1,"kind":"edit"},{"id":2,"kind":"button","label":"İleri"}],"submitted":[]});
    let goal = "yaz Elif > bas İleri";
    assert_eq!(
        next("rules", None, goal, scene.clone()).unwrap()["text"],
        "Elif"
    );
    scene["submitted"] = json!([{}]);
    assert_eq!(next("rules", None, goal, scene.clone()).unwrap()["id"], 2);
    scene["controls"]
        .as_array_mut()
        .unwrap()
        .push(json!({"kind":"button","label":"İleri","id":3}));
    assert_eq!(next("rules", None, goal, scene.clone()), Err("ambiguous"));
    scene["submitted"] = json!([{}, {}]);
    assert_eq!(next("rules", None, goal, scene).unwrap()["id"], 0);
}
