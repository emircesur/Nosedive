//! Single steps and tasks need a fresh local review for every operation. A live session
//! follows the consent rules the user chose for it. MCP never enters this path.
#[cfg_attr(not(windows), allow(dead_code))]
mod notes;
#[cfg_attr(not(windows), allow(dead_code))]
mod session;
#[cfg_attr(not(windows), allow(dead_code))]
mod sight;
#[cfg_attr(not(windows), allow(dead_code))]
mod spoken;
#[cfg(windows)]
mod win;
#[cfg(windows)]
mod workflow;

#[cfg(windows)]
pub(crate) use workflow::Escape;

use crate::{brain::Brain, chat::Account, providers::Keys};
use serde_json::Value;
use std::sync::{Arc, Mutex};
#[cfg(windows)]
use std::time::Instant;
use tauri::ipc::Channel;

#[derive(Default, Clone)]
pub struct Controller {
    #[cfg(windows)]
    active: Arc<Mutex<Option<Arc<workflow::Request>>>>,
    session: Arc<Mutex<Option<Arc<session::Session>>>>,
    /// Whether spoken words may answer a question in the current session.
    by_voice: Arc<std::sync::atomic::AtomicBool>,
    /// The model of the current session, to have its connection open in time.
    brain: Arc<Mutex<Option<Brain>>>,
    /// The window of the previous session, to continue without picking again.
    #[cfg(windows)]
    place: Arc<Mutex<Option<win::Place>>>,
}

impl Controller {
    fn session(&self) -> Result<Arc<session::Session>, &'static str> {
        let current = self.session.lock().map_err(|_| "busy")?;
        current.clone().ok_or("stopped")
    }
    pub fn stop(&self) {
        if let Ok(session) = self.session() {
            session.stop();
        }
        #[cfg(windows)]
        if let Ok(current) = self.active.lock()
            && let Some(req) = current.as_ref()
        {
            req.cancel()
        }
    }
}

#[tauri::command]
pub fn supports_live() -> bool {
    cfg!(windows)
}

#[tauri::command]
pub fn live_cancel(control: tauri::State<'_, Controller>) {
    control.stop()
}

#[tauri::command]
pub fn live_approve(
    window: tauri::WebviewWindow,
    control: tauri::State<'_, Controller>,
    token: String,
) -> Result<(), &'static str> {
    #[cfg(windows)]
    {
        if !window.is_focused().unwrap_or(false) {
            return Err("focus");
        }
        let active = control.active.lock().map_err(|_| "busy")?;
        let request = active.as_ref().ok_or("cancelled")?;
        request.approve(&token, Instant::now(), win::input_stamp()?)
    }
    #[cfg(not(windows))]
    {
        let _ = (window, control, token);
        Err("unsupported")
    }
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn live_start(
    window: tauri::WebviewWindow,
    control: tauri::State<'_, Controller>,
    action: String,
    replacement: String,
    drive_consent: bool,
    keys: tauri::State<'_, Keys>,
    account: tauri::State<'_, Account>,
    provider: String,
    model: String,
    progress: Channel<Value>,
) -> Result<(), &'static str> {
    let brain = Brain::find(&provider, &model, &keys, &account)?;
    #[cfg(windows)]
    {
        if !window.is_focused().unwrap_or(false) {
            return Err("focus");
        }
        let op = workflow::Operation::new(&action, replacement)?;
        if op.drive() != drive_consent {
            return Err("invalid");
        }
        let controller = control.inner().clone();
        let request = Arc::new(workflow::Request::new(matches!(
            op,
            workflow::Operation::Assist { .. }
        )));
        if controller.session().is_ok() {
            return Err("busy");
        }
        let mut current = controller.active.lock().map_err(|_| "busy")?;
        if current.is_some() {
            return Err("busy");
        }
        *current = Some(request.clone());
        drop(current);
        let slot = controller.active.clone();
        let result = std::thread::Builder::new()
            .name("local-action".into())
            .spawn(move || {
                let outcome = win::run(op, brain.as_ref(), request, &progress);
                if let Ok(mut active) = slot.lock() {
                    *active = None
                }
                let _ = progress.send(match outcome {
                    Ok(kind) => serde_json::json!({"state":kind}),
                    Err(reason) => serde_json::json!({"state":"error","reason":reason}),
                });
            });
        if result.is_err() {
            *controller.active.lock().map_err(|_| "busy")? = None;
            return Err("busy");
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = (
            window,
            control,
            action,
            replacement,
            drive_consent,
            brain,
            progress,
        );
        Err("unsupported")
    }
}

/// Starts listening for sentences about one window. `from` is "pick" for the window under
/// the pointer after three seconds, "resume" for the previous one or "front" for the one
/// in use when the wake phrase was heard.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn session_start(
    window: tauri::WebviewWindow,
    control: tauri::State<'_, Controller>,
    keys: tauri::State<'_, Keys>,
    account: tauri::State<'_, Account>,
    policy: Value,
    provider: String,
    model: String,
    routines: Value,
    from: String,
    progress: Channel<Value>,
) -> Result<(), &'static str> {
    if window.label() != "main" {
        return Err("denied");
    }
    let policy = spoken::Policy::read(&policy)?;
    let brain = Brain::find(&provider, &model, &keys, &account)?;
    #[cfg(windows)]
    {
        use tauri::Manager;
        // The wake phrase is spoken while another window has the focus.
        if from != "front" && !window.is_focused().unwrap_or(false) {
            return Err("focus");
        }
        let controller = control.inner().clone();
        if controller.active.lock().map_err(|_| "busy")?.is_some() {
            return Err("busy");
        }
        let start = match from.as_str() {
            "pick" => win::Start::Pick,
            "resume" => win::Start::Resume(controller.place.lock().map_err(|_| "busy")?.clone()),
            "front" => win::Start::Front,
            _ => return Err("invalid"),
        };
        if from == "front" && window.is_minimized().unwrap_or(false) {
            // The strip has to be visible before anything happens.
            window.unminimize().map_err(|_| "focus")?;
        }
        controller
            .by_voice
            .store(policy.voice, std::sync::atomic::Ordering::Relaxed);
        let setup = win::Setup {
            policy,
            brain,
            routines: spoken::routines(&routines),
            folder: window
                .path()
                .document_dir()
                .ok()
                .map(|d| d.join("Nosedive")),
            start,
        };
        let session = Arc::new(session::Session::default());
        {
            // A stopped worker may still be waiting for a model. It can no longer act.
            let mut current = controller.session.lock().map_err(|_| "busy")?;
            if let Some(old) = current.replace(session.clone()) {
                old.stop();
            }
        }
        if let Ok(mut current) = controller.brain.lock() {
            current.clone_from(&setup.brain);
        }
        if let Some(brain) = setup.brain.clone() {
            // A failure shows up with the first sentence that needs the model.
            std::thread::spawn(move || brain.warm());
        }
        let place = controller.place.clone();
        let slot = controller.session.clone();
        let started = std::thread::Builder::new()
            .name("live-session".into())
            .spawn(move || {
                let reason = win::converse(&session, setup, &place, &progress)
                    .err()
                    .unwrap_or("stopped");
                session.stop();
                if let Ok(mut current) = slot.lock()
                    && current.as_ref().is_some_and(|s| Arc::ptr_eq(s, &session))
                {
                    *current = None;
                }
                let _ = progress.send(serde_json::json!({"state":"stopped","reason":reason}));
            });
        if started.is_err() {
            *controller.session.lock().map_err(|_| "busy")? = None;
            return Err("busy");
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = (control, policy, brain, routines, from, progress);
        Err("unsupported")
    }
}

#[tauri::command]
pub fn session_say(
    control: tauri::State<'_, Controller>,
    text: String,
    spoken: bool,
    relayed: Option<bool>,
) -> Result<(), &'static str> {
    if text.trim().is_empty() || text.len() > 2048 {
        return Err("invalid");
    }
    // A voice service passes on requests. It can never pass on a yes.
    let by_voice =
        !relayed.unwrap_or(false) && control.by_voice.load(std::sync::atomic::Ordering::Relaxed);
    control.session()?.say(&text, spoken, by_voice)
}
/// The person's own words as a voice service wrote them down. True if they were an answer.
#[tauri::command]
pub fn session_answer(
    control: tauri::State<'_, Controller>,
    text: String,
) -> Result<bool, &'static str> {
    if text.trim().is_empty() || text.len() > 2048 {
        return Err("invalid");
    }
    let by_voice = control.by_voice.load(std::sync::atomic::Ordering::Relaxed);
    control.session()?.answer(&text, by_voice)
}
/// Which parts of a saved command would not work. 0 is the name, then come the steps.
#[tauri::command]
pub fn routine_check(name: String, steps: Vec<String>) -> Vec<usize> {
    spoken::problems(&name, &steps)
}
#[tauri::command]
pub fn session_hold(
    control: tauri::State<'_, Controller>,
    talking: bool,
) -> Result<(), &'static str> {
    control.session()?.hold(talking)
}
/// The person starts to speak or type. A service that was quiet for a while closed the
/// connection, and opening it takes longer than the first words.
#[tauri::command]
pub fn session_warm(control: tauri::State<'_, Controller>) {
    let brain = control.brain.lock().ok().and_then(|b| b.clone());
    if let Some(brain) = brain.filter(|b| !b.local() && control.session().is_ok()) {
        std::thread::spawn(move || brain.warm());
    }
}
/// An empty place on the screen for a card of this size in pixels.
pub fn calm(card: (u32, u32)) -> Option<(i32, i32)> {
    #[cfg(windows)]
    {
        win::calm_in_front(card)
    }
    #[cfg(not(windows))]
    {
        let _ = card;
        None
    }
}
#[tauri::command]
pub fn session_cancel(control: tauri::State<'_, Controller>) -> Result<(), &'static str> {
    control.session()?.cancel()
}
/// A click in the focused window. A spoken yes goes through `session_say` instead, and a
/// model reaches neither.
#[tauri::command]
pub fn session_approve(
    window: tauri::WebviewWindow,
    control: tauri::State<'_, Controller>,
    token: String,
) -> Result<(), &'static str> {
    if window.label() != "main" || !window.is_focused().unwrap_or(false) {
        return Err("focus");
    }
    control.session()?.approve(&token)
}
#[tauri::command]
pub fn session_stop(control: tauri::State<'_, Controller>) {
    if let Ok(session) = control.session() {
        session.stop();
    }
}
