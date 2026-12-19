//! Conservative resolution of a short request against an accessibility snapshot.
//! No guessing by coordinates or fuzzy matching. The caller still reviews each command.
use nosedive_core::command::{Command, Gesture, Target, validate};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct Element {
    n: u32,
    role: String,
    title: Option<String>,
    placeholder: Option<String>,
    #[serde(default)]
    secure: bool,
}

fn one(elements: &[Element], name: &str, role: &str) -> Option<Target> {
    let mut found = elements.iter().filter(|e| {
        let label = if role == "AXButton" {
            e.title.as_deref()
        } else {
            e.placeholder.as_deref()
        };
        e.role == role && label.is_some_and(|s| s.eq_ignore_ascii_case(name))
    });
    let first = found.next()?;
    if first.n == 0
        || first.secure
        || found.next().is_some()
        || elements.iter().filter(|e| e.n == first.n).count() != 1
    {
        return None;
    }
    Some(Target::Element(first.n))
}

fn button(lower: &str, elements: &[Element]) -> Option<Command> {
    let name = lower
        .strip_prefix("click ")
        .or_else(|| lower.strip_prefix("press "))?
        .strip_suffix(" button")?;
    let name = name.strip_prefix("the ").unwrap_or(name);
    if name.is_empty() {
        return None;
    }
    Some(Command::Aim(
        Gesture::Click,
        one(elements, name, "AXButton")?,
    ))
}

pub fn resolve(text: &str, elements: &[Element]) -> Option<Vec<Command>> {
    validate(text).ok()?;
    if elements.is_empty() || elements.len() > 1024 {
        return None;
    }
    let lower = text.to_ascii_lowercase();
    if let Some(press) = button(&lower, elements) {
        return Some(vec![press]);
    }
    let (typed, rest) = lower.strip_prefix("type ")?.split_once(" into the ")?;
    if typed.trim().is_empty() || typed.contains(['"', '\\', ',']) || typed.len() > 256 {
        return None;
    }
    let value = text.get(5..5 + typed.len())?;
    let (field, next) = rest.split_once(" field, then ")?;
    if field.is_empty() {
        return None;
    }
    Some(vec![
        Command::Type(Some(one(elements, field, "AXTextField")?), value.into()),
        button(next, elements)?,
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    fn inputs() -> Vec<Element> {
        serde_json::from_str(r#"[{"n":9,"role":"AXTextField","placeholder":"Subject"},{"n":5,"role":"AXButton","title":"Compose"}]"#).unwrap()
    }
    #[test]
    fn names_from_snapshot_and_case_from_request() {
        let steps = resolve(
            "Type Türkçe into the subject field, then press the Compose button",
            &inputs(),
        )
        .unwrap();
        assert!(matches!(&steps[0],Command::Type(Some(Target::Element(9)),s) if s=="Türkçe"));
        assert!(matches!(
            steps[1],
            Command::Aim(Gesture::Click, Target::Element(5))
        ));
    }
    #[test]
    fn never_guess_or_partially_plan() {
        let mut items = inputs();
        assert!(
            resolve(
                "Type ok into the subject field, then press a missing button",
                &items
            )
            .is_none()
        );
        assert!(resolve("Click the Compose button", &items).is_some());
        items[1].secure = true;
        assert!(resolve("Click the Compose button", &items).is_none());
        items.extend(inputs());
        assert!(resolve("Click the Compose button", &items).is_none());
    }
}
