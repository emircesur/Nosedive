//! Explicit, session-only API destinations. No custom URLs, hidden retries or billing fallback.
use crate::{
    brain::{Check, Form},
    turn::Turns,
};
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Read},
    sync::{Arc, Mutex},
};
use tauri::ipc::Channel;

type Result<T> = std::result::Result<T, &'static str>;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Vendor {
    Claude,
    DeepSeek,
    Gemini,
    MiMo,
    Plan,
}
#[derive(Clone)]
pub(crate) struct Connection {
    vendor: Vendor,
    endpoint: &'static str,
    key: String,
    model: String,
}
#[derive(Clone, Default)]
pub struct Keys(Arc<Mutex<Option<Connection>>>);
impl Keys {
    pub(crate) fn set(&self, id: &str, model: &str, key: &str) -> Result<()> {
        let current = Connection::new(id, model.to_owned(), key.to_owned())?;
        *self.0.lock().map_err(|_| "busy")? = Some(current);
        Ok(())
    }
    /// Another model of the same service, with the key that is already there.
    fn switch(&self, id: &str, model: &str) -> Result<()> {
        let mut current = self.0.lock().map_err(|_| "busy")?;
        let old = current.as_ref().ok_or("key")?;
        if destination(id)?.1 != old.endpoint {
            return Err("destination");
        }
        *current = Some(Connection::new(id, model.to_owned(), old.key.clone())?);
        Ok(())
    }
    pub(crate) fn clear(&self) -> Result<()> {
        *self.0.lock().map_err(|_| "busy")? = None;
        Ok(())
    }
    /// The stored connection, as long as it is still the one that was chosen.
    pub(crate) fn current(&self, id: &str, model: &str) -> Result<Connection> {
        let current = self.0.lock().map_err(|_| "busy")?.clone().ok_or("key")?;
        if destination(id)?.1 != current.endpoint || current.model != model {
            return Err("destination");
        }
        Ok(current)
    }
}

fn destination(id: &str) -> Result<(Vendor, &'static str)> {
    Ok(match id {
        "anthropic" => (Vendor::Claude, "https://api.anthropic.com/v1/messages"),
        "deepseek" => (
            Vendor::DeepSeek,
            "https://api.deepseek.com/chat/completions",
        ),
        "gemini" => (
            Vendor::Gemini,
            "https://generativelanguage.googleapis.com/v1beta/openai/chat/completions",
        ),
        "mimo" => (
            Vendor::MiMo,
            "https://api.xiaomimimo.com/v1/chat/completions",
        ),
        "mimo-ams" => (
            Vendor::Plan,
            "https://token-plan-ams.xiaomimimo.com/v1/chat/completions",
        ),
        "mimo-sgp" => (
            Vendor::Plan,
            "https://token-plan-sgp.xiaomimimo.com/v1/chat/completions",
        ),
        "mimo-cn" => (
            Vendor::Plan,
            "https://token-plan-cn.xiaomimimo.com/v1/chat/completions",
        ),
        _ => return Err("destination"),
    })
}

fn valid_model(vendor: Vendor, model: &str) -> bool {
    let prefix = match vendor {
        Vendor::Claude => "claude-",
        Vendor::DeepSeek => "deepseek-",
        Vendor::Gemini => "gemini-",
        _ => "mimo-",
    };
    model.starts_with(prefix)
        && model.len() > prefix.len()
        && model.len() <= 96
        && model
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
}
/// Models that take pictures, from each service's own documentation.
fn pictures(vendor: Vendor, model: &str) -> bool {
    match vendor {
        Vendor::Claude | Vendor::Gemini => true,
        Vendor::DeepSeek => model == "deepseek-flash" || model.contains("vision"),
        Vendor::MiMo | Vendor::Plan => {
            model.starts_with("mimo-v2.6") || model.contains("omni") || model == "mimo-v2.5"
        }
    }
}

fn valid_key(vendor: Vendor, key: &str) -> bool {
    let start = match vendor {
        Vendor::Plan => key.starts_with("tp-") || key.starts_with("ttp-"),
        Vendor::Claude => key.starts_with("sk-ant-api"),
        Vendor::Gemini => !key.starts_with("sk-") && !key.starts_with("tp-"),
        _ => key.starts_with("sk-") && !key.starts_with("sk-ant-"),
    };
    start && (12..=1024).contains(&key.len()) && key.bytes().all(|b| b.is_ascii_graphic())
}
/// Whether a stored key looks like one of this service.
pub fn fits(id: &str, key: &str) -> bool {
    match id {
        "openai" => crate::audio::valid_key(key),
        _ => destination(id).is_ok_and(|(vendor, _)| valid_key(vendor, key)),
    }
}

impl Connection {
    fn new(id: &str, model: String, key: String) -> Result<Self> {
        let (vendor, endpoint) = destination(id)?;
        if !valid_model(vendor, &model) {
            return Err("model");
        }
        if !valid_key(vendor, &key) {
            return Err("key");
        }
        Ok(Self {
            vendor,
            endpoint,
            key,
            model,
        })
    }
    fn payload(&self, text: &str, system: &str) -> Value {
        if self.vendor == Vendor::Claude {
            return json!({"model":self.model,"max_tokens":2048,"stream":true,"system":system,
                "messages":[{"role":"user","content":text}]});
        }
        let mut payload = json!({"model":self.model,"stream":true,
            "messages":[{"role":"system","content":system},{"role":"user","content":text}]});
        if self.vendor == Vendor::DeepSeek {
            payload["max_tokens"] = json!(2048);
            payload["thinking"] = json!({"type":"disabled"});
        } else {
            payload["max_completion_tokens"] = json!(4096);
        }
        payload
    }
    pub(crate) fn warm(&self) {
        crate::chat::touch(self.signed(crate::chat::http().get(self.listing())));
    }
    fn listing(&self) -> String {
        match self.vendor {
            Vendor::Claude => "https://api.anthropic.com/v1/models?limit=100".into(),
            _ => self.endpoint.replace("/chat/completions", "/models"),
        }
    }

    #[cfg_attr(not(windows), allow(dead_code))]
    pub(crate) fn sees(&self) -> bool {
        pictures(self.vendor, &self.model)
    }
    /// The models this key can use, as the service lists them.
    fn models(&self) -> Result<Vec<String>> {
        let mut res = self
            .signed(crate::chat::http().get(self.listing()))
            .call()
            .map_err(|e| match e {
                ureq::Error::StatusCode(401 | 403) => "access",
                _ => "request",
            })?;
        if !res.status().is_success() {
            return Err("request");
        }
        let list: Value = res
            .body_mut()
            .with_config()
            .limit(1 << 20)
            .read_json()
            .map_err(|_| "request")?;
        Ok(self.usable(&list))
    }
    /// Text models only. Speech models share the list on some services.
    fn usable(&self, list: &Value) -> Vec<String> {
        let mut found: Vec<String> = list["data"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|m| m["id"].as_str())
            // Google writes them with a folder in front.
            .map(|m| m.strip_prefix("models/").unwrap_or(m))
            .filter(|m| valid_model(self.vendor, m))
            .filter(|m| {
                !["tts", "asr", "audio", "embed", "image", "live"]
                    .iter()
                    .any(|w| m.contains(w))
            })
            .map(str::to_owned)
            .take(60)
            .collect();
        found.dedup();
        found
    }
    fn signed<B>(&self, request: ureq::RequestBuilder<B>) -> ureq::RequestBuilder<B> {
        if self.vendor == Vendor::Claude {
            request
                .header("x-api-key", &self.key)
                .header("anthropic-version", "2026-10-21")
        } else {
            request.header("Authorization", format!("Bearer {}", self.key))
        }
    }
    fn form(&self, form: &Form<'_>) -> Value {
        let data = form.data.to_string();
        if self.vendor == Vendor::Claude {
            let mut content = Vec::new();
            if let Some(image) = form.image {
                content.push(json!({"type":"image","source":{"type":"base64","media_type":"image/jpeg","data":image}}));
            }
            content.push(json!({"type":"text","text":data}));
            let mut output = json!({"format":{"type":"json_schema","schema":form.plain_schema()}});
            // Quick answers matter more than long thinking. The 4.5 models have no such dial.
            if !self.model.contains("-4-5") {
                output["effort"] = json!("low");
            }
            return json!({"model":self.model,"max_tokens":8000,"stream":true,"system":form.system,
                "output_config":output,"messages":[{"role":"user","content":content}]});
        }
        // These services promise valid JSON but no schema, so the prompt carries it.
        let system = format!(
            "{}\nReturn only one JSON object with every field of this JSON schema:\n{}",
            form.system,
            form.plain_schema()
        );
        let content = match form.picture() {
            Some(url) => {
                json!([{"type":"image_url","image_url":{"url":url}},{"type":"text","text":data}])
            }
            None => json!(data),
        };
        let mut payload = json!({"model":self.model,"stream":true,
            "response_format":{"type":"json_object"},
            "messages":[{"role":"system","content":system},{"role":"user","content":content}]});
        if self.vendor == Vendor::Gemini {
            payload["reasoning_effort"] = json!("low");
        } else {
            payload["thinking"] = json!({"type":"disabled"});
        }
        let limit = if matches!(self.vendor, Vendor::DeepSeek | Vendor::Gemini) {
            "max_tokens"
        } else {
            "max_completion_tokens"
        };
        payload[limit] = json!(4096);
        payload
    }

    #[cfg_attr(not(windows), allow(dead_code))]
    pub(crate) fn fill(&self, form: &Form<'_>, check: Check<'_>) -> Result<String> {
        self.send(self.form(form), check, |_| Ok(()))
    }
    pub(crate) fn ask(
        &self,
        text: &str,
        instructions: &str,
        check: Check<'_>,
        emit: impl FnMut(&str) -> Result<()>,
    ) -> Result<String> {
        self.send(self.payload(text, instructions), check, emit)
    }
    fn send(
        &self,
        payload: Value,
        check: Check<'_>,
        emit: impl FnMut(&str) -> Result<()>,
    ) -> Result<String> {
        let request = self.signed(crate::chat::http().post(self.endpoint));
        let mut res = request.send_json(payload).map_err(|e| match e {
            ureq::Error::StatusCode(401 | 403) => "access",
            ureq::Error::StatusCode(429 | 402) => "quota",
            ureq::Error::StatusCode(400 | 404) => "model",
            _ => "request",
        })?;
        if !res.status().is_success() {
            return Err("request");
        }
        decode(res.body_mut().as_reader(), self.vendor, check, emit)
    }
}

fn decode(
    input: impl Read,
    vendor: Vendor,
    check: Check<'_>,
    mut emit: impl FnMut(&str) -> Result<()>,
) -> Result<String> {
    let mut output = String::new();
    let mut stopped = false;
    for line in BufReader::new(input.take(2 * 1024 * 1024)).lines() {
        check()?;
        let line = line.map_err(|_| "stream")?;
        let Some(raw) = line.strip_prefix("data:") else {
            continue;
        };
        let data = raw.trim();
        if data == "[DONE]" && vendor != Vendor::Claude {
            break;
        }
        let value: Value = serde_json::from_str(data).map_err(|_| "stream")?;
        if !value["error"].is_null() {
            return Err("request");
        }
        let delta = if vendor == Vendor::Claude {
            match value["type"].as_str() {
                Some("content_block_delta") if value["delta"]["type"] == "text_delta" => {
                    value["delta"]["text"].as_str()
                }
                Some("message_delta") => {
                    if value["delta"]["stop_reason"] == "refusal" {
                        return Err("refused");
                    }
                    stopped = matches!(
                        value["delta"]["stop_reason"].as_str(),
                        Some("end_turn" | "stop_sequence")
                    );
                    None
                }
                Some("message_stop") => break,
                Some("error") => return Err("request"),
                _ => None,
            }
        } else {
            let item = &value["choices"][0];
            if let Some(reason) = item["finish_reason"].as_str() {
                if reason != "stop" {
                    return Err("incomplete");
                }
                stopped = true;
            }
            item["delta"]["content"].as_str()
        };
        if let Some(chunk) = delta.filter(|s| !s.is_empty()) {
            if output.len() + chunk.len() > 16384 {
                return Err("size");
            }
            output.push_str(chunk);
            emit(chunk)?;
        }
    }
    if !stopped || output.trim().is_empty() {
        return Err("incomplete");
    }
    Ok(output)
}

#[tauri::command]
pub fn use_key(
    keys: tauri::State<'_, Keys>,
    provider: String,
    model: String,
    key: String,
    keep: Option<bool>,
) -> Result<()> {
    // Without a new key, the saved one or the one from the environment is used.
    if key.is_empty() {
        let saved = crate::shelf::find(&provider).ok_or("key")?;
        return keys.set(&provider, &model, &saved);
    }
    keys.set(&provider, &model, &key)?;
    if keep.unwrap_or(false) {
        crate::shelf::keep(&provider, Some(&key))?;
    }
    Ok(())
}

/// Another model with the key that is already in memory.
#[tauri::command]
pub fn use_model(keys: tauri::State<'_, Keys>, provider: String, model: String) -> Result<()> {
    keys.switch(&provider, &model)
}

/// Which of these models take pictures.
#[tauri::command]
pub fn models_see(provider: String, models: Vec<String>) -> Result<Vec<bool>> {
    let vendor = destination(&provider)?.0;
    Ok(models.iter().map(|m| pictures(vendor, m)).collect())
}

/// Asks the service for its models. This costs nothing.
#[tauri::command]
pub async fn key_models(
    keys: tauri::State<'_, Keys>,
    provider: String,
    model: String,
) -> Result<Vec<String>> {
    let current = keys.current(&provider, &model)?;
    tauri::async_runtime::spawn_blocking(move || current.models())
        .await
        .map_err(|_| "worker")?
}

#[tauri::command]
pub fn forget_key(keys: tauri::State<'_, Keys>) -> Result<()> {
    keys.clear()
}

pub fn instructions(plan: bool) -> String {
    if plan {
        format!(
            "Propose a dry-run for the synthetic fixture. Return only 1-8 literal Nosedive commands, one per line. No code fences. Use these examples as syntax. If unsure output inspect.\n{}",
            nosedive_brain::plans::search("*")
        )
    } else {
        "Answer the user's request directly, in their language. Check facts and arithmetic carefully before giving the final answer. Follow the requested output format. You are Nosedive in preview mode, without screen access or tools. Never claim to have acted.".into()
    }
}

pub fn finish(answer: String, plan: bool) -> Result<Value> {
    if plan {
        let steps = nosedive_brain::plans::preview(&answer).map_err(|_| "plan")?;
        Ok(json!({"steps":steps,"executed":false}))
    } else {
        Ok(json!({"answer":answer}))
    }
}

#[tauri::command]
pub async fn api_ask(
    keys: tauri::State<'_, Keys>,
    turns: tauri::State<'_, Turns>,
    provider: String,
    model: String,
    text: String,
    plan: bool,
    progress: Channel<String>,
) -> Result<Value> {
    if text.trim().is_empty() || text.len() > 4096 {
        return Err("size");
    }
    let current = keys.current(&provider, &model)?;
    let turn = turns.begin();
    tauri::async_runtime::spawn_blocking(move || {
        let answer = current.ask(&text, &instructions(plan), &|| turn.check(), |chunk| {
            if !plan {
                progress.send(chunk.to_owned()).map_err(|_| "cancel")?
            }
            Ok(())
        })?;
        finish(answer, plan)
    })
    .await
    .map_err(|_| "worker")?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn routes_are_fixed_and_billing_is_separate() {
        for (id, host) in [
            ("mimo-cn", "token-plan-cn"),
            ("mimo-ams", "token-plan-ams"),
            ("mimo-sgp", "token-plan-sgp"),
        ] {
            let plan = Connection::new(id, "mimo-v2.6-pro".into(), "ttp-test-only-example".into())
                .unwrap();
            assert!(plan.endpoint.starts_with(&format!("https://{host}.")));
            assert!(Connection::new(id, plan.model, "sk-example-for-tests".into()).is_err());
            assert!(Connection::new(id, "mimo-test".into(), "tp-one\r\ntwo1234".into()).is_err());
        }
        assert!(Connection::new("mimo", "mimo-v2.6-pro".into(), "tp-test-example".into()).is_err());
        assert!(
            Connection::new(
                "anthropic",
                "claude-sonnet-5".into(),
                "sk-ant-oat-example".into()
            )
            .is_err()
        );
        assert!(destination("https://example.com").is_err());
    }
    #[test]
    fn payloads_isolate_keys_and_roles() {
        for (id, m, k) in [
            ("deepseek", "deepseek-flash", "sk-example-only"),
            ("anthropic", "claude-sonnet-5", "sk-ant-api-example"),
            ("mimo", "mimo-v2.6-flash", "sk-example-only"),
            ("gemini", "gemini-flash-latest", "AIzaExampleOnly"),
        ] {
            let c = Connection::new(id, m.to_owned(), k.to_owned()).unwrap();
            let body = c.payload("hello", "instructions");
            assert_eq!(body["model"], m);
            assert!(!body.to_string().contains(k));
            assert_eq!(
                body["messages"].as_array().unwrap().last().unwrap()["content"],
                "hello"
            );
        }
    }
    #[test]
    fn forms_carry_the_schema_and_the_picture() {
        let form = Form {
            system: "Pick one.",
            data: json!({"goal":"x"}),
            schema: json!({"type":"object","properties":{"id":{"type":"integer","maximum":9}},"additionalProperties":false,"required":["id"]}),
            predict: 10,
            live: true,
            image: Some("QUJD"),
        };
        let made = |id: &str, model: &str, key: &str| {
            let c = Connection::new(id, model.into(), key.into()).unwrap();
            (c.form(&form), c.sees())
        };
        let (body, sees) = made("anthropic", "claude-opus-5-6", "sk-ant-api-example");
        assert!(sees);
        assert_eq!(body["output_config"]["effort"], "low");
        let schema = &body["output_config"]["format"]["schema"];
        assert!(schema["properties"]["id"]["maximum"].is_null());
        let content = &body["messages"][0]["content"];
        assert_eq!(content[0]["source"]["data"], "QUJD");
        assert_eq!(content[1]["text"], "{\"goal\":\"x\"}");
        let (body, _) = made("anthropic", "claude-haiku-4-5", "sk-ant-api-example");
        assert!(body["output_config"]["effort"].is_null());
        for (id, model, key, expected) in [
            ("deepseek", "deepseek-flash", "sk-example-only", true),
            ("deepseek", "deepseek-v4-pro", "sk-example-only", false),
            ("mimo", "mimo-v2.6-pro", "sk-example-only", true),
            ("mimo", "mimo-v2.5-pro", "sk-example-only", false),
        ] {
            let (body, sees) = made(id, model, key);
            assert_eq!(sees, expected, "{model}");
            assert_eq!(body["response_format"]["type"], "json_object");
            let system = body["messages"][0]["content"].as_str().unwrap();
            assert!(system.contains("JSON schema") && system.contains("\"id\""));
            let url = &body["messages"][1]["content"][0]["image_url"]["url"];
            assert_eq!(url, "data:image/jpeg;base64,QUJD");
        }
    }
    #[test]
    fn the_model_changes_without_the_key() {
        let keys = Keys::default();
        assert_eq!(keys.switch("deepseek", "deepseek-flash"), Err("key"));
        keys.set("deepseek", "deepseek-v4-pro", "sk-example-only")
            .unwrap();
        assert!(!keys.current("deepseek", "deepseek-v4-pro").unwrap().sees());
        keys.switch("deepseek", "deepseek-flash").unwrap();
        let now = keys.current("deepseek", "deepseek-flash").unwrap();
        assert!(now.sees() && now.key == "sk-example-only");
        // The key never moves to another service.
        assert_eq!(keys.switch("mimo", "mimo-v2.6-pro"), Err("destination"));
        assert_eq!(keys.switch("deepseek", "gpt-5"), Err("model"));
        let list = json!({"data":[{"id":"deepseek-flash"},{"id":"deepseek-tts-1"},{"id":"other"},{"id":7}]});
        assert_eq!(now.usable(&list), ["deepseek-flash"]);
        assert!(now.usable(&json!({"error":"x"})).is_empty());
    }
    #[test]
    fn gemini_uses_its_own_words() {
        assert!(!fits("gemini", "sk-example-only") && fits("gemini", "AIzaExampleOnly"));
        assert!(fits("openai", "sk-proj-example-only") && !fits("openai", "sk-ant-api-example"));
        assert!(!fits("nowhere", "sk-example-only"));
        let form = Form {
            system: "Pick one.",
            data: json!({}),
            schema: json!({"type":"object"}),
            predict: 10,
            live: true,
            image: Some("QUJD"),
        };
        let c = Connection::new(
            "gemini",
            "gemini-flash-latest".into(),
            "AIzaExampleOnly".into(),
        )
        .unwrap();
        let body = c.form(&form);
        assert!(c.sees() && body["thinking"].is_null() && body["max_tokens"].is_number());
        assert_eq!(body["reasoning_effort"], "low");
        assert!(c.listing().ends_with("/v1beta/openai/models"));
        let list = json!({"data":[{"id":"models/gemini-3.8-flash"},{"id":"models/gemini-3.8-live"},{"id":"models/imagen"}]});
        assert_eq!(c.usable(&list), ["gemini-3.8-flash"]);
    }
    #[test]
    fn a_refusal_is_named() {
        let raw = "data: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"refusal\"}}\n";
        assert_eq!(
            decode(raw.as_bytes(), Vendor::Claude, &|| Ok(()), |_| Ok(())),
            Err("refused")
        );
    }
    #[test]
    fn stream_rejects_truncation_and_never_forwards_private_blocks() {
        let turns = Turns::default();
        let running = turns.begin();
        let turn = || running.check();
        let start = "data: {\"choices\":[{\"delta\":{\"content\":\"Hi\",\"reasoning_content\":\"hidden\"}}]}\n";
        assert!(decode(start.as_bytes(), Vendor::DeepSeek, &turn, |_| Ok(())).is_err());
        let end = "data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}]}\ndata: [DONE]\n";
        let mut chunks = String::new();
        let result = decode(
            format!("{start}{end}").as_bytes(),
            Vendor::Plan,
            &turn,
            |s| {
                chunks.push_str(s);
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(result, "Hi");
        assert_eq!(chunks, "Hi");
        let raw = "data: {\"type\":\"content_block_delta\",\"delta\":{\"type\":\"text_delta\",\"text\":\"ok\"}}\ndata: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"end_turn\"}}\ndata: {\"type\":\"message_stop\"}\n";
        assert_eq!(
            decode(raw.as_bytes(), Vendor::Claude, &turn, |_| Ok(())).unwrap(),
            "ok"
        );
    }
    #[test]
    fn a_model_cannot_bypass_local_review() {
        assert!(finish("exec('bad')".into(), true).is_err());
        let result = finish("type #4 example\nclick #2".into(), true).unwrap();
        assert_eq!(result["steps"][0]["decision"], "deny");
        assert_eq!(result["steps"].as_array().unwrap().len(), 1);
    }
}
