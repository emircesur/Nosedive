//! Every operation needs a fresh local review. MCP never enters this path.
#[cfg(windows)]
mod win;
#[cfg(windows)]
mod workflow;

use serde_json::Value;
#[cfg(windows)]
use std::{
    sync::{Arc, Mutex},
    time::Instant,
};
use tauri::ipc::Channel;

#[derive(Default, Clone)]
pub struct Controller {
    #[cfg(windows)]
    active: Arc<Mutex<Option<Arc<workflow::Request>>>>,
}

impl Controller {
    pub fn stop(&self) {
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
