//! Two things that must work from any window: double Escape and the talk key.
//! Escape is only looked at while Nosedive is listening, speaking or acting. The talk
//! key is a registered shortcut. There is no keyboard hook and no other key is read.
use crate::{control::Controller, turn::Turns};
use serde_json::Value;
#[cfg(windows)]
use serde_json::json;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use tauri::{State, WebviewWindow, ipc::Channel};

type Result<T> = std::result::Result<T, &'static str>;

#[derive(Default)]
pub struct Keys {
    armed: Arc<AtomicBool>,
    page: Arc<Mutex<Option<Channel<Value>>>>,
    #[cfg(windows)]
    watcher: Mutex<Option<std::thread::Thread>>,
    #[cfg(windows)]
    talk: Mutex<Option<u32>>,
}

/// The page that receives `stop`, `talk` and `release`.
#[tauri::command]
pub fn keys_listen(
    window: WebviewWindow,
    keys: State<'_, Keys>,
    control: State<'_, Controller>,
    turns: State<'_, Turns>,
    events: Channel<Value>,
) -> Result<bool> {
    if window.label() != "main" {
        return Err("denied");
    }
    *keys.page.lock().map_err(|_| "busy")? = Some(events);
    #[cfg(windows)]
    {
        let mut watcher = keys.watcher.lock().map_err(|_| "busy")?;
        if watcher.is_none() {
            let (armed, page) = (keys.armed.clone(), keys.page.clone());
            let (control, turns) = (control.inner().clone(), turns.inner().clone());
            let handle = std::thread::Builder::new()
                .name("emergency".into())
                .spawn(move || {
                    win::watch(&armed, || {
                        // Stop the work first. The page may be busy or gone.
                        control.stop();
                        turns.halt();
                        crate::indicator::mood(None, true);
                        crate::indicator::set(false);
                        tell(&page, "stop");
                    })
                })
                .map_err(|_| "busy")?;
            *watcher = Some(handle.thread().clone());
        }
        Ok(true)
    }
    #[cfg(not(windows))]
    {
        let _ = (control, turns);
        Ok(false)
    }
}

#[cfg(windows)]
fn tell(page: &Mutex<Option<Channel<Value>>>, event: &str) {
    if let Ok(page) = page.lock()
        && let Some(page) = page.as_ref()
    {
        let _ = page.send(json!(event));
    }
}

#[tauri::command]
pub fn keys_arm(keys: State<'_, Keys>, active: bool) {
    keys.armed.store(active, Ordering::Release);
    #[cfg(windows)]
    if active
        && let Ok(watcher) = keys.watcher.lock()
        && let Some(thread) = watcher.as_ref()
    {
        thread.unpark();
    }
}

/// Everything that is running, at once.
#[tauri::command]
pub fn stop_everything(control: State<'_, Controller>, turns: State<'_, Turns>) {
    control.stop();
    turns.halt();
}

/// Returns whether the shortcut now works in every window.
#[tauri::command]
pub fn talk_key(window: WebviewWindow, keys: State<'_, Keys>, choice: String) -> Result<bool> {
    if window.label() != "main" {
        return Err("denied");
    }
    if !["off", "ctrl+space", "ctrl+alt+space", "f9"].contains(&choice.as_str()) {
        return Err("invalid");
    }
    #[cfg(windows)]
    {
        let mut current = keys.talk.lock().map_err(|_| "busy")?;
        if let Some(thread) = current.take() {
            win::end(thread);
        }
        if choice == "off" {
            return Ok(false);
        }
        let page = keys.page.clone();
        let thread = win::register(&choice, move |down| {
            if down && window.is_minimized().unwrap_or(false) {
                let _ = window.unminimize();
            }
            tell(&page, if down { "talk" } else { "release" });
        })?;
        *current = Some(thread);
        Ok(true)
    }
    #[cfg(not(windows))]
    {
        let _ = keys;
        Ok(false)
    }
}

#[cfg(windows)]
mod win {
    use super::Result;
    use crate::control::Escape;
    use std::{
        ptr::null_mut,
        sync::{
            atomic::{AtomicBool, Ordering},
            mpsc,
        },
        thread,
        time::{Duration, Instant},
    };
    use windows_sys::Win32::{
        System::Threading::GetCurrentThreadId,
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    };

    fn held(key: u16) -> bool {
        // SAFETY: reads the state of one fixed key. No text is available here.
        unsafe { GetAsyncKeyState(i32::from(key)) < 0 }
    }
    pub fn watch(armed: &AtomicBool, stop: impl Fn()) {
        let mut escape = Escape::default();
        loop {
            if !armed.load(Ordering::Acquire) {
                escape = Escape::default();
                thread::park();
                continue;
            }
            if escape.sample(held(VK_ESCAPE), Instant::now()) {
                stop();
                escape = Escape::default();
            }
            thread::sleep(Duration::from_millis(8));
        }
    }
    pub fn register(choice: &str, event: impl Fn(bool) + Send + 'static) -> Result<u32> {
        let (mods, key) = match choice {
            "ctrl+space" => (MOD_CONTROL, VK_SPACE),
            "ctrl+alt+space" => (MOD_CONTROL | MOD_ALT, VK_SPACE),
            _ => (0, VK_F9),
        };
        let (ready, answer) = mpsc::channel();
        thread::Builder::new()
            .name("talk-key".into())
            .spawn(move || {
                let mut msg = MSG::default();
                // SAFETY: this thread owns the shortcut and its message queue. The queue
                // exists before the id is published, so a later quit message arrives.
                unsafe {
                    PeekMessageW(&mut msg, null_mut(), WM_USER, WM_USER, PM_NOREMOVE);
                    if RegisterHotKey(null_mut(), 1, mods | MOD_NOREPEAT, u32::from(key)) == 0 {
                        let _ = ready.send(None);
                        return;
                    }
                    let _ = ready.send(Some(GetCurrentThreadId()));
                    while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                        if msg.message == WM_HOTKEY {
                            event(true);
                            let start = Instant::now();
                            while held(key) && start.elapsed() < Duration::from_secs(60) {
                                thread::sleep(Duration::from_millis(10));
                            }
                            event(false);
                        }
                    }
                    UnregisterHotKey(null_mut(), 1);
                }
            })
            .map_err(|_| "busy")?;
        answer
            .recv_timeout(Duration::from_secs(2))
            .ok()
            .flatten()
            .ok_or("taken")
    }
    pub fn end(thread: u32) {
        // SAFETY: posts only to the shortcut thread created above.
        unsafe { PostThreadMessageW(thread, WM_QUIT, 0, 0) };
        // Give the old registration time to end before a new one is made.
        std::thread::sleep(Duration::from_millis(40));
    }

    #[cfg(test)]
    fn tap(key: u16, hold: u64) {
        for flags in [0, KEYEVENTF_KEYUP] {
            let event = INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: key,
                        dwFlags: flags,
                        ..Default::default()
                    },
                },
            };
            // SAFETY: one initialized event for the test desktop.
            unsafe { SendInput(1, &event, size_of::<INPUT>() as i32) };
            thread::sleep(Duration::from_millis(hold));
        }
    }
    #[test]
    #[ignore = "Presses Escape and F9 on the test desktop."]
    fn stop_and_talk_work_without_a_window() {
        let armed = std::sync::Arc::new(AtomicBool::new(false));
        let (stop, stops) = mpsc::channel();
        let flag = armed.clone();
        let watcher = thread::spawn(move || watch(&flag, || stop.send(()).unwrap()));
        let double = || {
            tap(VK_ESCAPE, 60);
            tap(VK_ESCAPE, 60);
        };
        double();
        assert!(stops.recv_timeout(Duration::from_millis(400)).is_err());
        armed.store(true, Ordering::Release);
        watcher.thread().unpark();
        thread::sleep(Duration::from_millis(50));
        tap(VK_ESCAPE, 60);
        assert!(stops.recv_timeout(Duration::from_millis(1300)).is_err());
        double();
        stops.recv_timeout(Duration::from_millis(400)).unwrap();

        let (event, events) = mpsc::channel();
        let id = register("f9", move |down| event.send(down).unwrap()).unwrap();
        assert_eq!(register("f9", |_| {}), Err("taken"));
        tap(VK_F9, 250);
        let wait = Duration::from_millis(800);
        assert_eq!(events.recv_timeout(wait), Ok(true));
        assert_eq!(events.recv_timeout(wait), Ok(false));
        end(id);
        let again = register("f9", |_| {}).unwrap();
        end(again);
    }
}
