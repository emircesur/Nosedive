//! Observe one selected window. Each proposal is tied to that observation and
//! one short-lived user approval. A model never supplies coordinates or keys.
use super::*;
use windows::Win32::Foundation::HWND as UiaWindow;
const STEPS: usize = 6;

fn scan(
    client: &IUIAutomation2,
    hwnd: HWND,
    pid: u32,
    request: &Request,
) -> Result<Vec<Selection>> {
    request.pending()?;
    if owner(hwnd)? != pid {
        return Err("changed");
    }
    let mut controls = Vec::new();
    let begin = Instant::now();
    // SAFETY: window is borrowed. UIA elements and walker never leave the worker.
    unsafe {
        let parent = uia(client.ElementFromHandle(UiaWindow(hwnd)))?;
        let walker = uia(client.ControlViewWalker())?;
        let mut queue = std::collections::VecDeque::from([parent]);
        let mut count = 0;
        while let Some(el) = queue.pop_front() {
            if protected(&el)? || uia(el.CurrentProcessId())? as u32 != pid {
                continue;
            }
            let mut child = walker.GetFirstChildElement(&el);
            while let Ok(node) = child {
                request.pending()?;
                count += 1;
                if count > 160 || controls.len() >= 24 || begin.elapsed() > Duration::from_secs(4) {
                    return Ok(controls);
                }
                child = walker.GetNextSiblingElement(&node);
                if protected(&node)?
                    || uia(node.CurrentProcessId())? as u32 != pid
                    || uia(node.CurrentIsOffscreen())?.as_bool()
                    || !uia(node.CurrentIsEnabled())?.as_bool()
                {
                    continue;
                }
                let role = uia(node.CurrentControlType())?;
                let op = if role == UIA_ButtonControlTypeId {
                    Operation::Invoke
                } else if role == UIA_EditControlTypeId {
                    Operation::Replace("check".into())
                } else {
                    queue.push_back(node);
                    continue;
                };
                let b = uia(node.CurrentBoundingRectangle())?;
                let at = POINT {
                    x: b.left.midpoint(b.right),
                    y: b.top.midpoint(b.bottom),
                };
                if root(at).ok() != Some(hwnd) {
                    continue;
                }
                if let Ok(item) = select(client, at, &op)
                    && item.identity.window == hwnd
                    && item.identity.pid == pid
                    && uia(client.CompareElements(&item.element, &node))?.as_bool()
                    && !nosedive_safety::sensitive(&item.identity.label)
                {
                    controls.push(item);
                }
            }
        }
    }
    Ok(controls)
}

fn describe(items: &[Selection]) -> Vec<Value> {
    items.iter().enumerate().map(|(i,t)|{
        let b=&t.identity.bounds;
        json!({"id":i+1,"kind":if t.identity.role==UIA_ButtonControlTypeId{"button"}else{"edit"},"label":t.identity.label,"rect":[b.left,b.top,b.right,b.bottom]})
    }).collect()
}

// A checkpoint only inspects the currently visible, unprotected buttons.
fn checkpoint(step: &str) -> Option<&str> {
    let (verb, label) = step.trim().split_once(' ')?;
    if ["check", "doğrula", "dogrula"].contains(&verb.to_lowercase().as_str()) {
        Some(label.trim())
    } else {
        None
    }
}
fn visible(scene: &[Value], label: &str) -> Result<()> {
    if label.is_empty() || nosedive_safety::sensitive(label) {
        return Err("protected");
    }
    let count = scene
        .iter()
        .filter(|el| el["kind"] == "button" && el["label"].as_str() == Some(label))
        .count();
    match count {
        1 => Ok(()),
        0 => Err("notfound"),
        _ => Err("ambiguous"),
    }
}
fn parse(choice: &Value, controls: &[Value], goal: &str) -> Result<Option<(usize, Operation)>> {
    if choice.as_object().is_none_or(|o| o.len() != 2) {
        return Err("invalid");
    }
    let id = choice["id"]
        .as_u64()
        .filter(|i| *i <= controls.len() as u64)
        .ok_or("invalid")? as usize;
    let text = choice["text"].as_str().ok_or("invalid")?;
    if id == 0 && text.is_empty() {
        return Ok(None);
    }
    let i = id.checked_sub(1).ok_or("invalid")?;
    let op = if controls[i]["kind"] == "button" {
        Operation::new("invoke", text.into())?
    } else {
        if !goal.contains(text) || nosedive_safety::sensitive(text) {
            return Err("protected");
        }
        Operation::new("replace", text.into())?
    };
    Ok(Some((i, op)))
}

pub(super) fn run(
    client: &IUIAutomation2,
    at: POINT,
    goal: &str,
    request: &Request,
    mut send: impl FnMut(Value) -> Result<()>,
    mut propose: impl FnMut(Value) -> Result<Value>,
) -> Result<&'static str> {
    let steps: Vec<_> = goal.split('>').map(str::trim).collect();
    if steps
        .iter()
        .enumerate()
        .any(|(i, s)| checkpoint(s).is_some() && i + 1 != steps.len())
    {
        return Err("invalid");
    }
    let expected = steps.last().and_then(|s| checkpoint(s));
    let hwnd = root(at)?;
    let pid = owner(hwnd)?;
    if (pid == std::process::id()) != cfg!(test) {
        return Err("self");
    }
    let app = app_name(pid)?;
    let mut history = Vec::<Value>::new();
    let mut controls = scan(client, hwnd, pid, request)?;
    for step in 1..=STEPS + 1 {
        request.pending()?;
        if step == steps.len()
            && let Some(label) = expected
        {
            let start = Instant::now();
            loop {
                let first = describe(&scan(client, hwnd, pid, request)?);
                match visible(&first, label) {
                    Ok(()) => {
                        wait_for(request, Duration::from_millis(140))?;
                        let second = describe(&scan(client, hwnd, pid, request)?);
                        visible(&second, label)?;
                        return Ok("verified");
                    }
                    Err("notfound") if start.elapsed() < Duration::from_secs(2) => {
                        wait_for(request, Duration::from_millis(120))?
                    }
                    Err(reason) => return Err(reason),
                }
            }
        }
        if step > STEPS {
            return Ok("limit");
        }
        send(json!({"state":"planning","step":step,"app":app}))?;
        if controls.is_empty() {
            return if step == 1 || step <= steps.len() {
                Err("unsupported")
            } else {
                Ok("ended")
            };
        }
        let scene = describe(&controls);
        let observation = json!({"controls":scene,"submitted":history});
        let answer = if expected.is_some() {
            super::decision::next("rules", None, goal, observation)?
        } else {
            propose(observation)?
        };
        request.pending()?;
        let Some((i, op)) = parse(&answer, &scene, goal)? else {
            return if expected.is_some() {
                Err("notfound")
            } else {
                Ok("ended")
            };
        };
        let chosen = &controls[i];
        let record = json!({"control":scene[i],"text":answer["text"]});
        if history.contains(&record) {
            return Err("repeat");
        }
        let current = scan(client, hwnd, pid, request)?;
        if describe(&current) != scene {
            return Err("changed");
        }
        recheck(client, chosen, &op)?;
        crate::indicator::mark(chosen.at);
        let token = request.offer(Instant::now())?;
        send(
            json!({"state":"review","step":step,"token":token,"app":app,"x":chosen.at.x,"y":chosen.at.y,"label":chosen.identity.label,"action":if op==Operation::Invoke{"invoke"}else{"replace"},"replacement":answer["text"]}),
        )?;
        while !request.approved(Instant::now())? {
            thread::sleep(Duration::from_millis(8))
        }
        if describe(&scan(client, hwnd, pid, request)?) != scene {
            return Err("changed");
        }
        apply(client, chosen, &op, request)?;
        crate::indicator::set(false);
        request.advance()?;
        history.push(record);
        send(json!({"state":"observing","step":step,"app":app}))?;
        // A successful UIA return is only a submission. Never retry it on ambiguity.
        let before = Instant::now();
        loop {
            wait_for(request, Duration::from_millis(125))?;
            controls = scan(client, hwnd, pid, request)?;
            if op != Operation::Invoke || describe(&controls) != scene {
                break;
            }
            if before.elapsed() >= Duration::from_secs(2) {
                return Err("unchanged");
            }
        }
    }
    Ok("limit")
}
#[test]
fn only_current_ids_and_literal_requested_text() {
    let c = [json!({"kind":"edit"}), json!({"kind":"button"})];
    for bad in [
        json!({"id":0,"text":"A"}),
        json!({"id":3,"text":""}),
        json!({"id":1,"text":"B"}),
        json!({"id":2,"text":"A"}),
        json!({"id":2,"text":"","tool":"other"}),
    ] {
        assert!(parse(&bad, &c, "A").is_err());
    }
    assert_eq!(
        parse(&json!({"id":1,"text":"A"}), &c, "type A").unwrap(),
        Some((0, Operation::Replace("A".into())))
    );
    assert_eq!(
        parse(&json!({"id":2,"text":""}), &c, "A").unwrap(),
        Some((1, Operation::Invoke))
    );
}
#[test]
fn checkpoint_is_exact_and_unambiguous() {
    let b = json!({"kind":"button","label":"Continue"});
    assert_eq!(checkpoint("doğrula Continue"), Some("Continue"));
    assert_eq!(visible(std::slice::from_ref(&b), "Continue"), Ok(()));
    assert_eq!(visible(std::slice::from_ref(&b), "Cont"), Err("notfound"));
    assert_eq!(visible(&[b.clone(), b], "Continue"), Err("ambiguous"));
}
