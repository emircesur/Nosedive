//! Single steps and tasks need a fresh local review for every operation. A live session
//! follows the consent rules the user chose for it. MCP never enters this path.
#[cfg_attr(not(windows), allow(dead_code))]
mod session;
#[cfg_attr(not(windows), allow(dead_code))]
mod spoken;
#[cfg(windows)]
mod win;
#[cfg(windows)]
mod workflow;

#[cfg(windows)]
pub(crate) use workflow::Escape;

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
pub fn live_start(
    window: tauri::WebviewWindow,
    control: tauri::State<'_, Controller>,
    action: String,
    replacement: String,
    drive_consent: bool,
    progress: Channel<Value>,
) -> Result<(), &'static str> {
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
                let outcome = win::run(op, request, &progress);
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
            progress,
        );
        Err("unsupported")
    }
}

/// Starts listening for sentences about one window. With `resume` the previous window is
/// used again, otherwise the one under the pointer after three seconds.
#[tauri::command]
pub fn session_start(
    window: tauri::WebviewWindow,
    control: tauri::State<'_, Controller>,
    policy: Value,
    model: String,
    resume: bool,
    progress: Channel<Value>,
) -> Result<(), &'static str> {
    if window.label() != "main" {
        return Err("denied");
    }
    let policy = spoken::Policy::read(&policy)?;
    #[cfg(windows)]
    {
        if !window.is_focused().unwrap_or(false) {
            return Err("focus");
        }
        let controller = control.inner().clone();
        if controller.active.lock().map_err(|_| "busy")?.is_some() {
            return Err("busy");
        }
        let resume = if resume {
            controller.place.lock().map_err(|_| "busy")?.clone()
        } else {
            None
        };
        let session = Arc::new(session::Session::default());
        {
            // A stopped worker may still be waiting for a model. It can no longer act.
            let mut current = controller.session.lock().map_err(|_| "busy")?;
            if let Some(old) = current.replace(session.clone()) {
                old.stop();
            }
        }
        let place = controller.place.clone();
        let slot = controller.session.clone();
        let started = std::thread::Builder::new()
            .name("live-session".into())
            .spawn(move || {
                let model = (!model.is_empty()).then_some(model);
                let reason = win::converse(&session, &policy, model, resume, &place, &progress)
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
        let _ = (control, policy, model, resume, progress);
        Err("unsupported")
    }
}

#[tauri::command]
pub fn session_say(
    control: tauri::State<'_, Controller>,
    text: String,
) -> Result<(), &'static str> {
    if text.trim().is_empty() || text.len() > 2048 {
        return Err("invalid");
    }
    control.session()?.say(&text)
}
#[tauri::command]
pub fn session_hold(
    control: tauri::State<'_, Controller>,
    talking: bool,
) -> Result<(), &'static str> {
    control.session()?.hold(talking)
}
#[tauri::command]
pub fn session_cancel(control: tauri::State<'_, Controller>) -> Result<(), &'static str> {
    control.session()?.cancel()
}
/// Speech and models cannot reach this. It needs a click in the focused window.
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
