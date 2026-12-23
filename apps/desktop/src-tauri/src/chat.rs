//! Sign in with ChatGPT for open-source clients. Credentials never cross the webview boundary.
use crate::{
    brain::{Check, Form},
    turn::Turns,
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as BASE};
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode, decode_header, jwk::JwkSet};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tauri::Manager;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
use url::Url;
use uuid::Uuid;

const ISSUER: &str = "https://auth.openai.com";
const API: &str = "https://api.openai.com/v1";
const NEW: &str = "dynamic_agent_client";
const PLAN: &str = "chatgpt.tokens.use.direct";
const AUTH: &str = "https://auth.openai.com/api/accounts/authorize";
const TOKEN: &str = "https://auth.openai.com/api/accounts/oauth/token";
const JWKS: &str = "https://auth.openai.com/.well-known/jwks.json";
type Result<T> = std::result::Result<T, &'static str>;

struct Credentials {
    access: String,
    expires: Instant,
    models: Vec<Offer>,
}
/// One model of the account's own list.
#[derive(Clone)]
struct Offer {
    slug: String,
    sees: bool,
    /// Offers a low thinking effort.
    quick: bool,
}
impl Offer {
    fn read(entry: &Value) -> Option<Self> {
        let has = |field: &str, key: Option<&str>, wanted: &str| {
            entry[field].as_array().map(|list| {
                list.iter()
                    .any(|v| key.map_or(v, |k| &v[k]).as_str() == Some(wanted))
            })
        };
        Some(Self {
            slug: entry["slug"].as_str()?.to_owned(),
            // Listed models take pictures unless the list says otherwise.
            sees: has("input_modalities", None, "image").unwrap_or(true),
            quick: has("supported_reasoning_levels", Some("effort"), "low").unwrap_or(false),
        })
    }
}
/// Permission for one request.
pub(crate) struct Access {
    token: String,
    model: String,
    pub(crate) sees: bool,
    quick: bool,
}
#[derive(Default)]
struct Inner {
    generation: u64,
    current: Option<Credentials>,
}
#[derive(Clone, Default)]
pub struct Account(Arc<Mutex<Inner>>);
impl Account {
    pub(crate) fn token(&self, model: &str) -> Result<Access> {
        let inner = self.0.lock().map_err(|_| "busy")?;
        let auth = inner.current.as_ref().ok_or("login")?;
        let offer = auth.models.iter().find(|m| m.slug == model);
        let offer = offer
            .filter(|_| Instant::now() < auth.expires)
            .ok_or("login")?;
        Ok(Access {
            token: auth.access.clone(),
            model: offer.slug.clone(),
            sees: offer.sees,
            quick: offer.quick,
        })
    }
}
impl Access {
    pub(crate) fn warm(&self) {
        touch(
            http()
                .get(format!("{API}/models"))
                .header("Authorization", format!("Bearer {}", self.token)),
        );
    }
    pub(crate) fn ask(
        &self,
        text: &str,
        instructions: &str,
        check: Check<'_>,
        emit: impl FnMut(&str) -> Result<()>,
    ) -> Result<String> {
        self.send(
            json!({"model":self.model,"stream":true,"store":false,"instructions":instructions,
                "input":[{"role":"user","content":text}]}),
            check,
            emit,
        )
    }
    #[cfg_attr(not(windows), allow(dead_code))]
    pub(crate) fn fill(&self, form: &Form<'_>, check: Check<'_>) -> Result<String> {
        self.send(self.form(form), check, |_| Ok(()))
    }
    fn form(&self, form: &Form<'_>) -> Value {
        let mut content = Vec::new();
        if let Some(url) = form.picture() {
            content.push(json!({"type":"input_image","image_url":url,"detail":"high"}));
        }
        content.push(json!({"type":"input_text","text":form.data.to_string()}));
        let mut body = json!({"model":self.model,"stream":true,"store":false,"instructions":form.system,
            "text":{"format":{"type":"json_schema","name":"step","strict":true,"schema":form.plain_schema()}},
            "input":[{"role":"user","content":content}]});
        if self.quick {
            body["reasoning"] = json!({"effort":"low"});
        }
        body
    }
    fn send(
        &self,
        body: Value,
        check: Check<'_>,
        emit: impl FnMut(&str) -> Result<()>,
    ) -> Result<String> {
        let mut res = http()
            .post(format!("{API}/responses"))
            .header("Authorization", format!("Bearer {}", self.token))
            .send_json(body)
            .map_err(|e| match e {
                ureq::Error::StatusCode(401 | 403) => "login",
                ureq::Error::StatusCode(429 | 402) => "quota",
                ureq::Error::StatusCode(400 | 404) => "model",
                _ => "request",
            })?;
        if !res.status().is_success() {
            return Err("request");
        }
        read_answer(res.body_mut().as_reader(), check, emit)
    }
}

pub(super) fn tls() -> TlsConfig {
    TlsConfig::builder()
        .provider(TlsProvider::NativeTls)
        .root_certs(RootCerts::PlatformVerifier)
        .build()
}
/// Opens the connection before it is needed. The answer does not matter.
pub(super) fn touch(request: ureq::RequestBuilder<ureq::typestate::WithoutBody>) {
    let answer = request
        .config()
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(8)))
        .build()
        .call();
    if let Ok(mut answer) = answer {
        // Only a finished answer leaves the connection open for the next request.
        let _ = answer.body_mut().with_config().limit(1 << 20).read_to_vec();
    }
}
pub(super) fn http() -> &'static ureq::Agent {
    static SHARED: std::sync::OnceLock<ureq::Agent> = std::sync::OnceLock::new();
    SHARED.get_or_init(|| {
        ureq::Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .timeout_global(Some(Duration::from_secs(60)))
            // The next sentence reuses the open connection. A closed one is noticed.
            .max_idle_age(Duration::from_secs(55))
            .tls_config(tls())
            .build()
            .new_agent()
    })
}
fn random() -> String {
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}
fn digest(text: &str) -> String {
    BASE.encode(Sha256::digest(text.as_bytes()))
}
fn callback(target: &str, state: &str, known: Option<&str>) -> Result<(String, String)> {
    let query = target.strip_prefix("/auth/callback?").ok_or("callback")?;
    let mut pairs = BTreeMap::new();
    for (k, v) in url::form_urlencoded::parse(query.as_bytes()) {
        if pairs.insert(k.to_string(), v.to_string()).is_some() {
            return Err("duplicate");
        }
    }
    if pairs.get("state").map(String::as_str) != Some(state) {
        return Err("state");
    }
    if pairs.contains_key("error") {
        return Err("declined");
    }
    let client = pairs
        .remove("client_id")
        .or_else(|| known.map(String::from))
        .ok_or("registration")?;
    if client.is_empty()
        || client.len() > 512
        || client == NEW
        || known.is_some_and(|s| s != client)
    {
        return Err("registration");
    }
    let code = pairs
        .remove("code")
        .filter(|v| !v.is_empty())
        .ok_or("code")?;
    Ok((client, code))
}
fn receive(stream: &mut TcpStream, state: &str, known: Option<&str>) -> Result<(String, String)> {
    stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .map_err(|_| "timeout")?;
    let mut buf = BufReader::new(stream.take(16384));
    let mut line = String::new();
    buf.read_line(&mut line).map_err(|_| "callback")?;
    let target = line
        .strip_prefix("GET ")
        .and_then(|s| s.split_once(' '))
        .ok_or("callback")?
        .0;
    callback(target, state, known)
}
fn metadata(path: &Path) -> Result<(String, Option<String>, Option<String>)> {
    fs::create_dir_all(path).map_err(|_| "settings")?;
    let host_path = path.join("host-id");
    if !host_path.exists() {
        fs::File::create_new(&host_path)
            .and_then(|mut f| f.write_all(Uuid::new_v4().urn().to_string().as_bytes()))
            .map_err(|_| "settings")?;
    }
    let host = fs::read_to_string(host_path).map_err(|_| "settings")?;
    if !host.starts_with("urn:uuid:") || Uuid::parse_str(&host).is_err() {
        return Err("settings");
    }
    let saved = path.join("registration.json");
    if !saved.exists() {
        return Ok((host, None, None));
    }
    let item: Value = serde_json::from_slice(&fs::read(saved).map_err(|_| "settings")?)
        .map_err(|_| "settings")?;
    Ok((
        host,
        Some(item["client"].as_str().ok_or("settings")?.into()),
        Some(item["subject_hash"].as_str().ok_or("settings")?.into()),
    ))
}
fn validated_subject(raw: &str, client: &str, nonce: &str, keys: &JwkSet) -> Result<String> {
    let header = decode_header(raw).map_err(|_| "identity")?;
    if header.alg != Algorithm::RS256 {
        return Err("algorithm");
    }
    let jwk = keys
        .find(header.kid.as_deref().ok_or("identity")?)
        .ok_or("identity")?;
    let key = DecodingKey::from_jwk(jwk).map_err(|_| "identity")?;
    let mut rules = Validation::new(Algorithm::RS256);
    rules.set_issuer(&[ISSUER]);
    rules.set_audience(&[client]);
    rules.set_required_spec_claims(&["sub", "iss", "exp", "aud"]);
    rules.leeway = 0;
    rules.validate_nbf = true;
    let claims = decode::<Value>(raw, &key, &rules)
        .map_err(|_| "identity")?
        .claims;
    if claims["nonce"] != nonce || claims.get("azp").is_some_and(|v| v != client) {
        return Err("identity");
    }
    Ok(digest(
        claims["sub"]
            .as_str()
            .filter(|v| !v.is_empty())
            .ok_or("identity")?,
    ))
}

fn authorize(folder: PathBuf, state: Account, generation: u64, new_account: bool) -> Result<Value> {
    let (host, client, subject) = metadata(&folder)?;
    let (client, subject) = if new_account {
        (None, None)
    } else {
        (client, subject)
    };
    let listener = TcpListener::bind(("127.0.0.1", 0)).map_err(|_| "listener")?;
    listener.set_nonblocking(true).map_err(|_| "listener")?;
    let redirect = format!(
        "http://{}/auth/callback",
        listener.local_addr().map_err(|_| "listener")?
    );
    let (csrf, nonce, verifier) = (random(), random(), random());
    let challenge = digest(&verifier);
    let mut url = Url::parse(AUTH).map_err(|_| "url")?;
    url.query_pairs_mut().extend_pairs([
        ("client_id", client.as_deref().unwrap_or(NEW)),
        ("ext_agent_host_id", host.as_str()),
        ("response_type", "code"),
        ("redirect_uri", &redirect),
        ("resource", API),
        (
            "scope",
            "openid profile email offline_access resource.invoke chatgpt.tokens.use.direct",
        ),
        ("code_challenge_method", "S256"),
        ("code_challenge", &challenge),
        ("state", &csrf),
        ("nonce", &nonce),
    ]);
    if client.is_none() {
        url.query_pairs_mut()
            .append_pair("agent_name_hint", "Nosedive");
    }
    webbrowser::open(url.as_str()).map_err(|_| "browser")?;
    let end = Instant::now() + Duration::from_secs(180);
    let (client, code) = loop {
        if Instant::now() > end || state.0.lock().map_err(|_| "busy")?.generation != generation {
            return Err("cancelled");
        }
        match listener.accept() {
            Ok((mut stream, _)) => {
                let reply = receive(&mut stream, &csrf, client.as_deref());
                let _=stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\nReturn to Nosedive to check sign-in.");
                match reply {
                    Err("callback" | "state") => continue,
                    other => break other?,
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(50))
            }
            _ => return Err("listener"),
        }
    };
    drop(listener);
    let http = http();
    let form = url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs([
            ("grant_type", "authorization_code"),
            ("client_id", &client),
            ("code", &code),
            ("code_verifier", &verifier),
            ("redirect_uri", &redirect),
            ("resource", API),
        ])
        .finish();
    let token: Value = http
        .post(TOKEN)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .send(form.as_bytes())
        .map_err(|_| "token")?
        .body_mut()
        .with_config()
        .limit(65536)
        .read_json()
        .map_err(|_| "token")?;
    let scope = token["scope"].as_str().ok_or("scope")?;
    if ![PLAN, "resource.invoke"]
        .iter()
        .all(|k| scope.split_whitespace().any(|s| s == *k))
    {
        return Err("scope");
    }
    let keys: JwkSet = http
        .get(JWKS)
        .call()
        .map_err(|_| "identity")?
        .body_mut()
        .with_config()
        .limit(512000)
        .read_json()
        .map_err(|_| "identity")?;
    let identity = validated_subject(
        token["id_token"].as_str().ok_or("identity")?,
        &client,
        &nonce,
        &keys,
    )?;
    if subject.is_some_and(|v| v != identity) {
        return Err("identity");
    }
    let access = token["access_token"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or("token")?
        .to_owned();
    let expiry = token["expires_in"].as_u64().ok_or("token")?.min(86400);
    let catalog: Value = http
        .get(format!("{API}/models"))
        .header("Authorization", format!("Bearer {access}"))
        .call()
        .map_err(|_| "catalog")?
        .body_mut()
        .with_config()
        .limit(4 * 1024 * 1024)
        .read_json()
        .map_err(|_| "catalog")?;
    let listed: Vec<&Value> = catalog["models"]
        .as_array()
        .ok_or("catalog")?
        .iter()
        .filter(|m| m["visibility"] == "list" && m["slug"].is_string())
        .collect();
    let models: Vec<Value> = listed
        .iter()
        .map(|m| json!({"slug":m["slug"],"name":m["display_name"]}))
        .collect();
    if models.is_empty() {
        return Err("catalog");
    }
    let mut inner = state.0.lock().map_err(|_| "busy")?;
    if inner.generation != generation {
        return Err("cancelled");
    }
    fs::write(
        folder.join("registration.json"),
        json!({"client":client,"subject_hash":identity}).to_string(),
    )
    .map_err(|_| "settings")?;
    inner.current = Some(Credentials {
        access,
        expires: Instant::now() + Duration::from_secs(expiry),
        models: listed.into_iter().filter_map(Offer::read).collect(),
    });
    Ok(json!(models))
}

#[tauri::command]
pub async fn sign_in(
    app: tauri::AppHandle,
    account: tauri::State<'_, Account>,
    new_account: bool,
) -> Result<Value> {
    let dir = app.path().app_local_data_dir().map_err(|_| "settings")?;
    let state = account.inner().clone();
    let gen_id = {
        let mut inner = state.0.lock().map_err(|_| "busy")?;
        inner.generation += 1;
        inner.generation
    };
    tauri::async_runtime::spawn_blocking(move || authorize(dir, state, gen_id, new_account))
        .await
        .map_err(|_| "worker")?
}

#[tauri::command]
pub fn sign_out(account: tauri::State<'_, Account>) -> Result<()> {
    let mut inner = account.0.lock().map_err(|_| "busy")?;
    inner.current = None;
    inner.generation += 1;
    Ok(())
}

fn read_answer(
    input: impl Read,
    check: Check<'_>,
    mut emit: impl FnMut(&str) -> Result<()>,
) -> Result<String> {
    let mut answer = String::new();
    for line in BufReader::new(input.take(2 * 1024 * 1024)).lines() {
        check()?;
        let line = line.map_err(|_| "stream")?;
        let Some(payload) = line.strip_prefix("data:") else {
            continue;
        };
        let data: Value = serde_json::from_str(payload.trim()).map_err(|_| "stream")?;
        match data["type"].as_str() {
            Some("response.output_text.delta") => {
                let delta = data["delta"].as_str().ok_or("stream")?;
                answer.push_str(delta);
                emit(delta)?;
            }
            Some("response.refusal.delta") => return Err("refused"),
            Some("response.completed") if !answer.trim().is_empty() => return Ok(answer),
            Some("response.incomplete") => return Err("incomplete"),
            Some("error" | "response.failed") => return Err("stream"),
            _ => {}
        }
        if answer.len() > 16384 {
            return Err("size");
        }
    }
    Err("incomplete")
}

#[tauri::command]
pub async fn ask(
    account: tauri::State<'_, Account>,
    turns: tauri::State<'_, Turns>,
    model: String,
    text: String,
    plan: bool,
    progress: tauri::ipc::Channel<String>,
) -> Result<Value> {
    if text.trim().is_empty() || text.len() > 4096 {
        return Err("size");
    }
    let access = account.token(&model)?;
    let turn = turns.begin();
    tauri::async_runtime::spawn_blocking(move || {
        let output = access.ask(
            &text,
            &crate::providers::instructions(plan),
            &|| turn.check(),
            |chunk| {
                if !plan {
                    progress.send(chunk.to_owned()).map_err(|_| "cancel")?
                }
                Ok(())
            },
        )?;
        crate::providers::finish(output, plan)
    })
    .await
    .map_err(|_| "worker")?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn registration_checks() {
        for invalid in [
            "/auth/callback?code=x&client_id=id",
            "/auth/callback?state=ok&code=x",
            "/auth/callback?state=ok&state=ok&code=x&client_id=id",
            "/auth/callback?state=ok&error=access_denied",
            "/callback?state=ok&code=x&client_id=id",
        ] {
            assert!(callback(invalid, "ok", None).is_err())
        }
        assert!(
            callback(
                "/auth/callback?state=ok&code=x&client_id=other",
                "ok",
                Some("saved")
            )
            .is_err()
        );
        assert_eq!(
            callback("/auth/callback?state=ok&code=x", "ok", Some("saved")).unwrap(),
            ("saved".to_owned(), "x".to_owned())
        );
    }
    #[test]
    fn pkce_vector() {
        assert_eq!(
            digest("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        )
    }
    #[test]
    fn no_partial_success() {
        let fine = || Ok(());
        let delta = "data: {\"type\":\"response.output_text.delta\",\"delta\":\"Hi\"}\n";
        assert!(read_answer(delta.as_bytes(), &fine, |_| Ok(())).is_err());
        assert_eq!(
            read_answer(
                format!("{delta}data: {{\"type\":\"response.completed\"}}\n").as_bytes(),
                &fine,
                |_| Ok(())
            )
            .unwrap(),
            "Hi"
        );
    }
    #[test]
    fn listed_models_say_what_they_can_do() {
        let read = |v: Value| Offer::read(&v).map(|o| (o.slug, o.sees, o.quick));
        assert_eq!(read(json!({"slug":"a"})), Some(("a".into(), true, false)));
        assert_eq!(
            read(
                json!({"slug":"b","input_modalities":["text"],"supported_reasoning_levels":[{"effort":"low"}]})
            ),
            Some(("b".into(), false, true))
        );
        assert_eq!(read(json!({})), None);
        let access = Access {
            token: "secret-token".into(),
            model: "b".into(),
            sees: true,
            quick: true,
        };
        let form = Form {
            system: "Pick.",
            data: json!({"goal":"x"}),
            schema: json!({"type":"object","properties":{"id":{"type":"integer","minimum":0}},"additionalProperties":false,"required":["id"]}),
            predict: 1,
            live: true,
            image: Some("QUJD"),
        };
        let body = access.form(&form);
        assert_eq!(body["input"][0]["content"][0]["type"], "input_image");
        assert_eq!(body["text"]["format"]["strict"], true);
        assert_eq!(body["reasoning"]["effort"], "low");
        assert!(!body.to_string().contains("secret-token"));
    }
}
