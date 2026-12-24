//! A small card with an answer or a list, put on an empty part of the window in use. It
//! never takes the focus, is left out of the model's pictures and closes with its button.
use serde_json::{Value, json};
use std::sync::Mutex;
use tauri::{
    AppHandle, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};

type Result<T> = std::result::Result<T, &'static str>;

/// Logical size of the window. The round button hangs over the corner of the card.
const WIDTH: f64 = 334.0;
const EDGE: f64 = 14.0;
const HEIGHT: std::ops::RangeInclusive<f64> = 72.0..=380.0;
const LINE: f64 = 21.0;

#[derive(Default)]
pub struct Note(Mutex<Value>);

/// Close enough to find a place. The page measures the real height afterwards.
fn height(text: &str) -> f64 {
    let lines: usize = text
        .lines()
        .map(|l| l.chars().count().div_ceil(38).max(1))
        .sum();
    (EDGE + 30.0 + lines as f64 * LINE).clamp(*HEIGHT.start(), *HEIGHT.end())
}

#[tauri::command]
pub async fn note_show(
    app: AppHandle,
    window: WebviewWindow,
    note: tauri::State<'_, Note>,
    text: String,
    tr: bool,
) -> Result<()> {
    if window.label() != "main" {
        return Err("denied");
    }
    let text = text.trim();
    if text.is_empty() || text.len() > 8192 {
        return Err("size");
    }
    *note.0.lock().map_err(|_| "busy")? = json!({"text":text,"tr":tr});
    let screen = window
        .current_monitor()
        .map_err(|_| "screen")?
        .ok_or("screen")?;
    let scale = screen.scale_factor();
    let size = PhysicalSize::new(
        (WIDTH * scale).ceil() as u32,
        (height(text) * scale).ceil() as u32,
    );
    let area = *screen.work_area();
    let found = tauri::async_runtime::spawn_blocking(move || {
        crate::control::calm((size.width, size.height))
    })
    .await
    .ok()
    .flatten();
    let at = found.map_or_else(
        || {
            // Next to the right edge, where most windows show the least.
            let gap = (24.0 * scale) as i32;
            PhysicalPosition::new(
                area.position.x + area.size.width as i32 - size.width as i32 - gap,
                area.position.y + area.size.height as i32 / 4,
            )
        },
        |(x, y)| PhysicalPosition::new(x, y),
    );
    let card = match app.get_webview_window("note") {
        Some(card) => {
            // The page asks for the new text itself.
            card.eval("window.__note && window.__note()")
                .map_err(|_| "display")?;
            card
        }
        None => build(&app)?,
    };
    card.set_size(size)
        .and_then(|()| card.set_position(at))
        .and_then(|()| card.show())
        .map_err(|_| "display")
}
fn build(app: &AppHandle) -> Result<WebviewWindow> {
    let builder = WebviewWindowBuilder::new(app, "note", WebviewUrl::App("index.html".into()))
        .initialization_script("window.__NOSE_NOTE__ = true;")
        .title("Nosedive")
        .inner_size(WIDTH, 120.)
        .visible(false)
        .focused(false)
        .focusable(false)
        .resizable(false)
        .decorations(false)
        .shadow(false)
        .transparent(true)
        .skip_taskbar(true)
        .always_on_top(true);
    #[cfg(test)]
    let builder = builder
        .incognito(true)
        .data_directory(std::env::temp_dir().join(format!("nose-note-{}", uuid::Uuid::new_v4())))
        .initialization_script(
            r#"window.addEventListener('DOMContentLoaded',()=>setTimeout(()=>{
            const card=document.querySelector('.noteCard');
            const stage=card&&card.innerText.includes('Yedikuleli')&&document.querySelector('.noteClose')?'passed':'note missing';
            window.__TAURI_INTERNALS__.invoke('report',{stage});
          },900));"#,
        );
    let card = builder.build().map_err(|_| "build")?;
    #[cfg(windows)]
    win::adopt(&card);
    Ok(card)
}
/// What the card shows.
#[tauri::command]
pub fn note_text(note: tauri::State<'_, Note>) -> Result<Value> {
    Ok(note.0.lock().map_err(|_| "busy")?.clone())
}
/// The page knows how tall its text really is.
#[tauri::command]
pub fn note_fit(window: WebviewWindow, height: f64) -> Result<()> {
    if window.label() != "note" || !height.is_finite() {
        return Err("denied");
    }
    let screen = window
        .current_monitor()
        .map_err(|_| "screen")?
        .ok_or("screen")?;
    let scale = screen.scale_factor();
    let size = PhysicalSize::new(
        (WIDTH * scale).ceil() as u32,
        (height.clamp(*HEIGHT.start(), *HEIGHT.end()) * scale).ceil() as u32,
    );
    window.set_size(size).map_err(|_| "size")?;
    let mut at = window.outer_position().map_err(|_| "position")?;
    let area = screen.work_area();
    let end = area.position.y + area.size.height as i32;
    if at.y + size.height as i32 > end {
        at.y = (end - size.height as i32).max(area.position.y);
        window.set_position(at).map_err(|_| "position")?;
    }
    Ok(())
}
#[tauri::command]
pub fn note_close(app: AppHandle) -> Result<()> {
    match app.get_webview_window("note") {
        Some(card) => card.hide().map_err(|_| "close"),
        None => Ok(()),
    }
}

#[cfg(all(test, windows))]
pub use win::take;
#[cfg(windows)]
pub use win::{Aside, is};
#[cfg(windows)]
mod win {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use windows_sys::Win32::{
        Foundation::{HWND, POINT, RECT},
        UI::WindowsAndMessaging::*,
    };

    /// The card's window, once it is known to stay out of screen pictures.
    static WINDOW: AtomicUsize = AtomicUsize::new(0);

    pub fn adopt(card: &tauri::WebviewWindow) {
        if let Ok(hwnd) = card.hwnd() {
            take(hwnd.0 as HWND);
        }
    }
    pub fn take(hwnd: HWND) {
        // SAFETY: a window of this process. An older Windows refuses and shows it.
        let hidden = crate::indicator::can_exclude()
            && unsafe { SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE) } != 0;
        WINDOW.store(if hidden { hwnd as usize } else { 0 }, Ordering::SeqCst);
    }
    /// The card is no part of any app and hides nothing in pictures.
    pub fn is(hwnd: HWND) -> bool {
        !hwnd.is_null() && hwnd as usize == WINDOW.load(Ordering::SeqCst)
    }
    /// Takes the card away while something under it is clicked, then shows it again.
    pub struct Aside(HWND);
    impl Aside {
        pub fn from(points: &[(i32, i32)]) -> Self {
            let hwnd = WINDOW.load(Ordering::SeqCst) as HWND;
            let mut r = RECT::default();
            // SAFETY: a window of this process. A closed one only makes the calls fail.
            unsafe {
                if hwnd.is_null() || IsWindowVisible(hwnd) == 0 || GetWindowRect(hwnd, &mut r) == 0
                {
                    return Self(std::ptr::null_mut());
                }
                let under = points.iter().any(|&(x, y)| {
                    let p = POINT { x, y };
                    (r.left..r.right).contains(&p.x) && (r.top..r.bottom).contains(&p.y)
                });
                if !under {
                    return Self(std::ptr::null_mut());
                }
                ShowWindow(hwnd, SW_HIDE);
            }
            Self(hwnd)
        }
    }
    impl Drop for Aside {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: the same window. It never takes the focus.
                unsafe { ShowWindow(self.0, SW_SHOWNOACTIVATE) };
            }
        }
    }
}

#[test]
fn the_card_grows_with_its_text() {
    assert_eq!(height("kısa"), *HEIGHT.start());
    let list = "Stokta yok:\n- Yedikuleli Mansur\n- İstrancalı Abdülharis Paşa";
    assert!(height(list) > 100.0 && height(list) < 130.0);
    assert!(height(&"uzun ".repeat(30)) > height("uzun"));
    assert_eq!(height(&"satır\n".repeat(200)), *HEIGHT.end());
}
