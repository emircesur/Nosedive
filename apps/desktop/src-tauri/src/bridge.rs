//! Optional USB companion. Loopback only, one time code, preview grammar and opt-in chat with
//! the model chosen on this computer.
use crate::{brain::Brain, chat::Account, providers::Keys};
use nosedive_brain::{FIXTURE, Session};
use nosedive_core::instant::InstantCommands;
use nosedive_safety::Mode;
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};
const ADDRESS: &str = "127.0.0.1:17846";
#[derive(Default)]
pub struct Bridge(Arc<Mutex<Option<Pair>>>);
struct Pair {
    code: String,
    token: Option<String>,
    until: Instant,
    tries: u8,
    brain: Option<Brain>,
}
impl Pair {
    fn new() -> Self {
        let n = uuid::Uuid::new_v4().as_u128() % 100000000;
        Self {
            code: format!("{n:08}"),
            token: None,
            until: Instant::now() + Duration::from_secs(120),
            tries: 5,
            brain: None,
        }
    }
    fn alive(&self) -> bool {
        self.tries > 0 && Instant::now() < self.until
    }
    fn chat(&self, msg: &Value) -> Option<(String, Brain, String)> {
        let token = self.token.as_ref()?;
        let brain = self.brain.as_ref()?;
        if !self.alive() || msg["token"].as_str() != Some(token.as_str()) || msg["mode"] != "chat" {
            return None;
        }
        let text = msg["text"]
            .as_str()
            .filter(|s| !s.trim().is_empty() && s.len() <= 3000)?;
        Some((token.to_owned(), brain.clone(), text.to_owned()))
    }
    fn handle(&mut self, msg: Value) -> Value {
        let no = json!({"ok":false});
        if !self.alive() {
            return no;
        }
        let Some(token) = &self.token else {
            if msg["pair"] != self.code {
                self.tries -= 1;
                return no;
            }
            self.code.clear();
            self.token = Some(uuid::Uuid::new_v4().to_string());
            self.until = Instant::now() + Duration::from_secs(1200);
            return json!({"ok":true,"token":self.token,"chat":self.brain.is_some()});
        };
        if msg["token"].as_str() != Some(token.as_str()) {
            return no;
        }
        if msg["mode"] == "close" {
            self.tries = 0;
            return json!({"ok":true});
        }
        if msg["mode"] != "preview" {
            return no;
        }
        let Some(text) = msg["text"].as_str().filter(|t| t.len() <= 512) else {
            return no;
        };
        let Ok(cmd) = InstantCommands::default().interpret(text, Instant::now()) else {
            return json!({"ok":false,"invalid":true});
        };
        let event = Session::new(Mode::DryRun, FIXTURE).preview(&cmd);
        json!({"ok":true,"verb":event.verb,"decision":event.decision,"executed":false})
    }
}
// Android closes the stream after the reply. Let that endpoint finish first
// so that Windows can bind a new pairing listener immediately after disconnect.
fn respond(socket: &mut std::net::TcpStream, value: &Value) {
    if writeln!(socket, "{value}").is_ok() {
        let _ = socket.read(&mut [0u8; 1]);
    }
}
impl Bridge {
    fn start(&self, brain: Option<Brain>) -> Result<String, &'static str> {
        let mut state = self.0.lock().map_err(|_| "busy")?;
        if state.as_ref().is_some_and(Pair::alive) {
            return Err("busy");
        }
        let listener = TcpListener::bind(ADDRESS).map_err(|_| "port")?;
        listener.set_nonblocking(true).map_err(|_| "port")?;
        let mut pair = Pair::new();
        pair.brain = brain;
        let code = pair.code.clone();
        *state = Some(pair);
        let saved = self.0.clone();
        thread::spawn(move || {
            loop {
                let Ok(mut guard) = saved.lock() else { break };
                if !guard.as_ref().is_some_and(Pair::alive) {
                    *guard = None;
                    break;
                }
                drop(guard);
                let (mut socket, _) = match listener.accept() {
                    Ok(connection) => connection,
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(15));
                        continue;
                    }
                    Err(_) => break,
                };
                let limit = Some(Duration::from_secs(1));
                if socket.set_read_timeout(limit).is_err()
                    || socket.set_write_timeout(limit).is_err()
                {
                    continue;
                }
                let mut bytes = Vec::new();
                if BufReader::new((&socket).take(4096))
                    .read_until(b'\n', &mut bytes)
                    .is_err()
                    || bytes.last() != Some(&b'\n')
                {
                    continue;
                }
                let Ok(msg) = serde_json::from_slice(&bytes) else {
                    continue;
                };
                let Ok(mut g) = saved.lock() else { break };
                let Some(p) = g.as_mut() else { break };
                if let Some((token, brain, text)) = p.chat(&msg) {
                    drop(g);
                    let answer = brain.phone(&text);
                    let Ok(g) = saved.lock() else { break };
                    if !g
                        .as_ref()
                        .is_some_and(|p| p.alive() && p.token.as_ref() == Some(&token))
                    {
                        continue;
                    }
                    let reply = match answer {
                        Ok(text) => json!({"ok":true,"answer":text}),
                        Err(_) => json!({"ok":false,"model":true}),
                    };
                    drop(g);
                    respond(&mut socket, &reply);
                    continue;
                }
                let reply = p.handle(msg);
                drop(g);
                respond(&mut socket, &reply);
            }
        });
        Ok(code)
    }
}

#[tauri::command]
pub fn bridge_open(
    bridge: tauri::State<'_, Bridge>,
    keys: tauri::State<'_, Keys>,
    account: tauri::State<'_, Account>,
    provider: String,
    model: String,
) -> Result<String, &'static str> {
    bridge.start(Brain::find(&provider, &model, &keys, &account)?)
}
#[tauri::command]
pub fn bridge_code(bridge: tauri::State<'_, Bridge>) -> Option<String> {
    bridge
        .0
        .lock()
        .ok()?
        .as_ref()
        .filter(|p| p.alive() && p.token.is_none())
        .map(|p| p.code.clone())
}
#[tauri::command]
pub fn bridge_close(bridge: tauri::State<'_, Bridge>) {
    if let Ok(mut p) = bridge.0.lock() {
        *p = None
    }
}
#[tauri::command]
pub fn bridge_status(bridge: tauri::State<'_, Bridge>) -> &'static str {
    match bridge
        .0
        .lock()
        .ok()
        .as_deref()
        .and_then(|p| p.as_ref())
        .filter(|p| p.alive())
    {
        Some(p) if p.token.is_some() => "paired",
        Some(_) => "waiting",
        None => "closed",
    }
}
#[test]
fn single_pair_preview_only() {
    let mut p = Pair::new();
    let code = p.code.clone();
    let pair = json!({"pair":code});
    let token = p.handle(pair.clone())["token"].clone();
    assert!(token.is_string());
    assert_eq!(p.handle(pair)["ok"], false);
    assert_eq!(
        p.handle(json!({"token":token,"mode":"drive","text":"scroll down"}))["ok"],
        false
    );
    let chat = json!({"token":token,"mode":"chat","text":"hello"});
    assert!(p.chat(&chat).is_none());
    p.brain = Some(Brain::Local("test".to_owned()));
    assert!(p.chat(&chat).is_some());
    assert!(
        p.chat(&json!({"mode":"chat","text":"hello","token":"wrong"}))
            .is_none()
    );
    let request = json!({"token":token,"mode":"preview","text":"scroll down"});
    let result = p.handle(request.clone());
    assert_eq!(result["executed"], false);
    assert_eq!(result["verb"], "scroll");
    assert!(result.get("text").is_none());
    p.until = Instant::now();
    assert_eq!(p.handle(request)["ok"], false);
    let mut p = Pair::new();
    for _ in 0..5 {
        p.handle(json!({"pair":"no"}));
    }
    assert!(!p.alive());
}
#[test]
#[ignore = "Manual Android emulator pairing test. Local-only for two minutes."]
fn usb_roundtrip() {
    let bridge = Bridge::default();
    let code = bridge
        .start(std::env::var("NOSE_USB_TEST_MODEL").ok().map(Brain::Local))
        .unwrap();
    eprintln!("Temporary test code {code}");
    for _ in 0..1200 {
        thread::sleep(Duration::from_millis(100));
        if bridge
            .0
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|p| p.token.is_some())
        {
            thread::sleep(Duration::from_secs(65));
            return;
        }
    }
    panic!("Pairing timed out")
}
