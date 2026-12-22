//! Explicit local text provider. No automatic pulls, redirects, proxy, or cloud fallback.
use crate::{
    brain::{Check, Form},
    turn::{Turn, Turns},
};
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Read},
    sync::OnceLock,
    time::Duration,
};
use tauri::ipc::Channel;

type Result<T> = std::result::Result<T, &'static str>;
const LOCAL: &str = "http://127.0.0.1:11434/api";
fn http() -> &'static ureq::Agent {
    static CLIENT: OnceLock<ureq::Agent> = OnceLock::new();
    CLIENT.get_or_init(|| {
        ureq::Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .timeout_connect(Some(Duration::from_secs(2)))
            .timeout_global(Some(Duration::from_secs(90)))
            .build()
            .new_agent()
    })
}

fn local_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && !name.to_ascii_lowercase().contains("cloud")
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_:-/.".contains(&c))
        && !name.contains("..")
        && !name.contains("://")
}

fn is_local(item: &Value) -> bool {
    item.is_object()
        && ["remote_host", "remote_model"]
            .iter()
            .all(|&key| item.get(key).is_none())
}
fn list(root: &str) -> Result<Vec<String>> {
    let mut res = http()
        .get(format!("{root}/tags"))
        .call()
        .map_err(|_| "ollama")?;
    if !res.status().is_success() {
        return Err("ollama");
    }
    let data: Value = res
        .body_mut()
        .with_config()
        .limit(2 * 1024 * 1024)
        .read_json()
        .map_err(|_| "ollama")?;
    let mut models = data["models"]
        .as_array()
        .ok_or("ollama")?
        .iter()
        .filter(|item| is_local(item))
        .filter_map(|item| item["name"].as_str())
        .filter(|name| local_name(name))
        .map(String::from)
        .collect::<Vec<_>>();
    models.sort();
    models.dedup();
    Ok(models)
}

fn decode(input: impl Read, mut emit: impl FnMut(&str) -> Result<()>) -> Result<String> {
    let mut output = String::new();
    for line in BufReader::new(input.take(2 * 1024 * 1024)).lines() {
        let line = line.map_err(|_| "ollama")?;
        if line.trim().is_empty() {
            continue;
        }
        let item: Value = serde_json::from_str(&line).map_err(|_| "ollama")?;
        if !item["error"].is_null() || !item["message"]["tool_calls"].is_null() {
            return Err("ollama");
        }
        if let Some(chunk) = item["message"]["content"]
            .as_str()
            .filter(|s| !s.is_empty())
        {
            if output.len() + chunk.len() > 16384 {
                return Err("size");
            }
            output.push_str(chunk);
            emit(chunk)?;
        }
        if item["done"] == true {
            if item["done_reason"] != "stop" || output.trim().is_empty() {
                return Err("incomplete");
            }
            return Ok(output);
        }
    }
    Err("incomplete")
}
fn inspect(root: &str, model: &str) -> Result<Value> {
    if !local_name(model) {
        return Err("invalid");
    }
    if !list(root)?.iter().any(|m| m == model) {
        return Err("ollama");
    }
    let mut info = http()
        .post(format!("{root}/show"))
        .send_json(json!({"model":model}))
        .map_err(|_| "ollama")?;
    if !info.status().is_success() {
        return Err("ollama");
    }
    let info: Value = info
        .body_mut()
        .with_config()
        .limit(4 * 1024 * 1024)
        .read_json()
        .map_err(|_| "ollama")?;
    if !is_local(&info)
        || !info["capabilities"]
            .as_array()
            .is_some_and(|a| a.iter().any(|x| x == "completion"))
    {
        return Err("ollama");
    }
    Ok(info)
}

fn preload(root: &str, model: &str) -> Result<()> {
    inspect(root, model)?;
    let mut response = http()
        .post(format!("{root}/chat"))
        .send_json(json!({"model":model,"stream":false}))
        .map_err(|_| "ollama")?;
    if !response.status().is_success() {
        return Err("ollama");
    }
    let info: Value = response
        .body_mut()
        .with_config()
        .limit(65536)
        .read_json()
        .map_err(|_| "ollama")?;
    if info["done"] != true || !info["error"].is_null() {
        return Err("ollama");
    }
    Ok(())
}

/// Live mode uses one context size throughout. Loading with it up front keeps the first
/// command from waiting for a reload, and the model stays ready between commands.
#[cfg_attr(not(windows), allow(dead_code))]
const LIVE_CONTEXT: u32 = 8192;
#[cfg_attr(not(windows), allow(dead_code))]
const STAY: &str = "30m";
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn warm(model: &str) -> Result<()> {
    inspect(LOCAL, model)?;
    http()
        .post(format!("{LOCAL}/chat"))
        .send_json(json!({"model":model,"stream":false,"keep_alive":STAY,"options":{"num_ctx":LIVE_CONTEXT}}))
        .map(|_| ())
        .map_err(|_| "ollama")
}

#[tauri::command]
pub async fn ollama_prepare(model: String) -> Result<()> {
    tauri::async_runtime::spawn_blocking(move || preload(LOCAL, &model))
        .await
        .map_err(|_| "worker")?
}

pub(crate) fn phone(model: &str, text: &str) -> Result<String> {
    let turn = Turns::default().begin();
    let root = if cfg!(test) {
        "http://127.0.0.1:17856/api"
    } else {
        LOCAL
    };
    let reply = ask(root, model, text, false, &turn, |_| Ok(()))?;
    Ok(reply["answer"]
        .as_str()
        .ok_or("ollama")?
        .chars()
        .take(900)
        .collect())
}
fn ask(
    root: &str,
    model: &str,
    text: &str,
    plan: bool,
    turn: &Turn,
    mut emit: impl FnMut(&str) -> Result<()>,
) -> Result<Value> {
    if text.trim().is_empty() || text.len() > 4096 {
        return Err("invalid");
    }
    let info = inspect(root, model)?;
    turn.check()?;
    let mut body = json!({"model":model,"stream":true,"messages":[
        {"role":"system","content":crate::providers::instructions(plan)},
        {"role":"user","content":text}],"options":{"num_predict":if plan{256}else{1024},"temperature":0}});
    if info["capabilities"]
        .as_array()
        .is_some_and(|a| a.iter().any(|x| x == "thinking"))
    {
        body["think"] = json!(false);
    }
    let mut res = http()
        .post(format!("{root}/chat"))
        .send_json(body)
        .map_err(|_| "ollama")?;
    if !res.status().is_success() {
        return Err("ollama");
    }
    let answer = decode(res.body_mut().as_reader(), |chunk| {
        turn.check()?;
        emit(chunk)
    })?;
    crate::providers::finish(answer, plan)
}

#[tauri::command]
pub async fn ollama_list() -> Result<Vec<String>> {
    tauri::async_runtime::spawn_blocking(|| list(LOCAL))
        .await
        .map_err(|_| "worker")?
}
#[tauri::command]
pub async fn ollama_ask(
    turns: tauri::State<'_, Turns>,
    model: String,
    text: String,
    plan: bool,
    progress: Channel<String>,
) -> Result<Value> {
    let turn = turns.begin();
    tauri::async_runtime::spawn_blocking(move || {
        ask(LOCAL, &model, &text, plan, &turn, |chunk| {
            if !plan {
                progress.send(chunk.to_owned()).map_err(|_| "cancelled")?
            }
            Ok(())
        })
    })
    .await
    .map_err(|_| "worker")?
}

/// Fills a form with a local model.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn fill(model: &str, form: &Form<'_>, check: Check<'_>) -> Result<String> {
    fill_at(LOCAL, model, form, check)
}
fn fill_at(root: &str, model: &str, form: &Form<'_>, check: Check<'_>) -> Result<String> {
    let info = inspect(root, model)?;
    check()?;
    let mut question = json!({"role":"user","content":form.data.to_string()});
    if let Some(image) = form.image {
        question["images"] = json!([image]);
    }
    let mut body = json!({"model":model,"stream":true,"format":form.schema,
        "messages":[{"role":"system","content":form.system},question],
        "options":{"temperature":0,"num_predict":form.predict}});
    if form.live {
        body["options"]["num_ctx"] = json!(LIVE_CONTEXT);
        body["keep_alive"] = json!(STAY);
    }
    if able(&info, "thinking") {
        body["think"] = json!(false);
    }
    let mut r = http()
        .post(format!("{root}/chat"))
        .send_json(body)
        .map_err(|_| "ollama")?;
    decode(r.body_mut().as_reader(), |_| check())
}
fn able(info: &Value, skill: &str) -> bool {
    info["capabilities"]
        .as_array()
        .is_some_and(|a| a.iter().any(|x| x == skill))
}
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn sees(model: &str) -> bool {
    inspect(LOCAL, model).is_ok_and(|info| able(&info, "vision"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_installed_local_models() {
        for name in [
            "",
            "bad\n",
            "qwen:cloud",
            "remote-Cloud:3b",
            "https://example.com",
            "../foo",
        ] {
            assert!(!local_name(name))
        }
        assert!(local_name("qwen3-vl:2b-instruct"));
        assert!(!is_local(&json!({"remote_host":"example"})));
        assert!(!is_local(&json!({"remote_model":"model"})));
    }
    #[test]
    fn no_partial_replies_or_private_chunks() {
        let first = "{\"message\":{\"thinking\":\"secret\",\"content\":\"yes\"},\"done\":false}\n";
        assert!(decode(first.as_bytes(), |_| Ok(())).is_err());
        let mut shown = String::new();
        let data = format!("{first}{{\"done\":true,\"done_reason\":\"stop\"}}\n");
        let output = decode(data.as_bytes(), |part| {
            shown.push_str(part);
            Ok(())
        })
        .unwrap();
        assert_eq!(shown, "yes");
        assert_eq!(shown, output);
        assert!(decode(data.replace("stop", "length").as_bytes(), |_| Ok(())).is_err());
    }
    #[test]
    #[ignore = "Requires an isolated local Ollama server with qwen3-vl:2b-instruct on port 17856"]
    fn local_roundtrip() {
        let root = "http://127.0.0.1:17856/api";
        let model = "qwen3-vl:2b-instruct";
        let prepare = std::time::Instant::now();
        preload(root, model).unwrap();
        eprintln!("Model preload took {:?}", prepare.elapsed());
        let mut emitted = String::new();
        let start = std::time::Instant::now();
        let reply = ask(
            root,
            model,
            "Reply only with the number equal to 16 + 26.",
            false,
            &Turns::default().begin(),
            |part| {
                emitted.push_str(part);
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(reply["answer"], emitted);
        assert_eq!(
            emitted.trim().lines().next_back().unwrap().trim(),
            "42",
            "Unexpected answer to the arithmetic probe: {emitted}"
        );
        eprintln!("Verified streamed answer in {:?}", start.elapsed());
        let start = std::time::Instant::now();
        let plan = ask(
            root,
            model,
            "Point to the Search field. Output the single command point #1",
            true,
            &Turns::default().begin(),
            |_| Ok(()),
        )
        .unwrap();
        assert_eq!(plan["executed"], false);
        assert_eq!(plan["steps"][0]["verb"], "point");
        eprintln!("Verified local plan in {:?}", start.elapsed());
        let form = Form {
            system: "Choose the control id that achieves the goal.",
            data: json!({"goal":"Press Search","controls":[
              {"kind":"button","id":1,"label":"Cancel"},{"kind":"button","id":2,"label":"Search"}
            ]}),
            schema: json!({"type":"object","properties":{"id":{"type":"integer"}},"additionalProperties":false,"required":["id"]}),
            predict: 64,
            live: false,
            image: None,
        };
        let next = fill_at(root, model, &form, &|| Ok(())).unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&next).unwrap(),
            json!({"id":2})
        );
        eprintln!("Verified structured next target on an isolated scene.");
    }
}
