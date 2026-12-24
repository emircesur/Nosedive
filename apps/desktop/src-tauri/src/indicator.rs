//! Shows Dash above all windows. The mouse passes through it, it never takes the focus and
//! it stays out of the pictures that a model gets.
use crate::dash::{self, Frame, Mood, Words};
use std::{
    ptr::{null, null_mut},
    sync::{
        Mutex,
        atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{POINT, RECT, SIZE},
    Graphics::Gdi::*,
    UI::{HiDpi::*, WindowsAndMessaging::*},
};

struct State {
    /// Set by the live view. Nothing is shown without a mood or a target.
    mood: Option<(Mood, String)>,
    since: Instant,
    target: Option<(POINT, Instant)>,
    clicked: Option<Instant>,
    calm: bool,
    /// Lapses, so a lost message never leaves it on the screen.
    until: Instant,
}
static STATE: Mutex<Option<State>> = Mutex::new(None);
static RUNNING: AtomicBool = AtomicBool::new(false);
static LEVEL: AtomicU32 = AtomicU32::new(0);
/// Set while a picture is taken on systems that cannot leave the window out themselves.
static ASIDE: AtomicBool = AtomicBool::new(false);
static CAPTURED: AtomicBool = AtomicBool::new(false);
static VISIBLE: AtomicBool = AtomicBool::new(false);
static WINDOW: AtomicUsize = AtomicUsize::new(0);

const FLIGHT: Duration = Duration::from_millis(220);
/// It stays where it clicked for this long, then returns to the pointer.
const STAY: Duration = Duration::from_millis(900);
const LIFE: Duration = Duration::from_secs(100);

fn change(edit: impl FnOnce(&mut State)) {
    let now = Instant::now();
    let Ok(mut slot) = STATE.lock() else { return };
    let state = slot.get_or_insert_with(|| State {
        mood: None,
        since: now,
        target: None,
        clicked: None,
        calm: false,
        until: now,
    });
    edit(state);
    state.until = now + LIFE;
    let shown = state.mood.is_some() || state.target.is_some();
    if !shown {
        *slot = None;
        return;
    }
    // The lock is held, so a thread that is about to end sees this change or is replaced.
    if !RUNNING.swap(true, Ordering::SeqCst)
        && std::thread::Builder::new()
            .name("dash".into())
            .spawn(show)
            .is_err()
    {
        RUNNING.store(false, Ordering::SeqCst);
    }
}
/// What the live view shows, or nothing. The text is already in the person's language.
pub fn mood(next: Option<(Mood, String)>, calm: bool) {
    change(|s| {
        if s.mood.as_ref().map(|m| m.0) != next.as_ref().map(|m| m.0) {
            s.since = Instant::now();
        }
        s.mood = next;
        s.calm = calm;
    });
}
pub fn level(value: f32) {
    LEVEL.store(value.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
}
/// Single-window tasks only turn it on and off. Off also ends a marked target.
pub fn set(active: bool) {
    change(|s| {
        s.target = None;
        if active && s.mood.is_none() {
            s.mood = Some((Mood::Working, String::new()));
            s.since = Instant::now();
        } else if !active
            && s.mood
                .as_ref()
                .is_some_and(|m| m.1.is_empty() && m.0 == Mood::Working)
        {
            s.mood = None;
        }
    });
}
/// Flies to the place that is about to be used and stays there until `set`.
pub fn mark(point: POINT) {
    change(|s| {
        s.clicked = None;
        s.target = Some((point, Instant::now()));
    });
}
/// A ring spreads from the place that was just used.
pub fn click(point: POINT) {
    change(|s| {
        let now = Instant::now();
        if s.target
            .is_none_or(|(p, _)| (p.x, p.y) != (point.x, point.y))
        {
            s.target = Some((point, now));
        }
        s.clicked = Some(now);
    });
}
/// Dash is no part of any app, so it neither covers a window nor belongs to one.
pub fn is(hwnd: windows_sys::Win32::Foundation::HWND) -> bool {
    !hwnd.is_null() && hwnd as usize == WINDOW.load(Ordering::SeqCst)
}
/// Keeps Dash out of the picture that `take` copies from the screen.
pub fn without<T>(take: impl FnOnce() -> T) -> T {
    if !VISIBLE.load(Ordering::SeqCst) || !CAPTURED.load(Ordering::SeqCst) {
        return take();
    }
    ASIDE.store(true, Ordering::SeqCst);
    let start = Instant::now();
    while VISIBLE.load(Ordering::SeqCst) && start.elapsed() < Duration::from_millis(80) {
        std::thread::sleep(Duration::from_millis(2));
    }
    // The desktop has to be composed again without it.
    for _ in 0..2 {
        // SAFETY: only waits for the next frame.
        unsafe { windows_sys::Win32::Graphics::Dwm::DwmFlush() };
    }
    std::thread::sleep(Duration::from_millis(10));
    let out = take();
    ASIDE.store(false, Ordering::SeqCst);
    out
}

/// The text as gray values. Windows cannot draw text into a transparent picture itself.
fn words(text: &str, scale: f32) -> Option<Words> {
    if text.is_empty() {
        return None;
    }
    let mut wide: Vec<u16> = text.encode_utf16().take(120).collect();
    let count = wide.len() as i32;
    wide.push(0);
    let (most, high) = ((dash::TEXT * scale) as i32, (22.0 * scale) as i32);
    let info = header(most, high);
    // SAFETY: every object is released here. The bitmap is 32 bits per pixel, and it is
    // read only after GdiFlush and before it is deleted.
    unsafe {
        let dc = CreateCompatibleDC(null_mut());
        let mut bits = null_mut();
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        let font = CreateFontW(
            (-15.0 * scale) as i32,
            0,
            0,
            0,
            FW_SEMIBOLD as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            OUT_DEFAULT_PRECIS as u32,
            CLIP_DEFAULT_PRECIS as u32,
            ANTIALIASED_QUALITY as u32,
            0,
            windows_sys::w!("Segoe UI"),
        );
        let mut out = None;
        if !dc.is_null() && !bitmap.is_null() && !bits.is_null() && !font.is_null() {
            let old = (SelectObject(dc, bitmap), SelectObject(dc, font));
            SetBkMode(dc, TRANSPARENT as i32);
            SetTextColor(dc, 0x00ff_ffff);
            let style = DT_SINGLELINE | DT_NOPREFIX;
            let mut size = RECT::default();
            DrawTextW(dc, wide.as_ptr(), count, &mut size, style | DT_CALCRECT);
            let width = size.right.clamp(1, most);
            let mut area = RECT {
                left: 0,
                top: 0,
                right: width,
                bottom: high,
            };
            DrawTextW(
                dc,
                wide.as_ptr(),
                count,
                &mut area,
                style | DT_VCENTER | DT_END_ELLIPSIS,
            );
            GdiFlush();
            let all = std::slice::from_raw_parts(bits.cast::<u8>(), (most * high * 4) as usize);
            let mut ink = Vec::with_capacity((width * high) as usize);
            for y in 0..high {
                for x in 0..width {
                    ink.push(all[((y * most + x) * 4 + 1) as usize]);
                }
            }
            out = Some(Words {
                width: width as u32,
                height: high as u32,
                ink,
            });
            SelectObject(dc, old.0);
            SelectObject(dc, old.1);
        }
        DeleteObject(font);
        DeleteObject(bitmap);
        DeleteDC(dc);
        out
    }
}
fn header(width: i32, height: i32) -> BITMAPINFO {
    BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..Default::default()
        },
        ..Default::default()
    }
}
fn scale_at(point: POINT) -> f32 {
    let (mut x, mut y) = (96, 96);
    // SAFETY: two writable numbers and a monitor handle that Windows checks.
    unsafe {
        let monitor = MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST);
        GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x, &mut y);
    }
    (x as f32 / 96.0).clamp(1.0, 3.0)
}

/// Before Windows 10 version 2004, the same setting shows a black box in pictures.
pub fn can_exclude() -> bool {
    let mut version = windows_sys::Win32::System::SystemInformation::OSVERSIONINFOW {
        dwOSVersionInfoSize: size_of::<windows_sys::Win32::System::SystemInformation::OSVERSIONINFOW>(
        ) as u32,
        ..Default::default()
    };
    // SAFETY: a writable structure that carries its size.
    let status = unsafe { windows_sys::Wdk::System::SystemServices::RtlGetVersion(&mut version) };
    status == 0 && version.dwBuildNumber >= 19041
}

/// A layered window with its own picture memory.
struct Canvas {
    hwnd: windows_sys::Win32::Foundation::HWND,
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    size: (i32, i32),
}
impl Canvas {
    fn new(scale: f32) -> Option<Self> {
        let size = (
            (dash::WIDE * scale).ceil() as i32,
            (dash::HIGH * scale).ceil() as i32,
        );
        let style =
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
        // SAFETY: a popup of a system class that this thread owns, a memory DC and a top-down
        // bitmap with 32 bits per pixel. `drop` releases them in the right order.
        unsafe {
            let hwnd = CreateWindowExW(
                style,
                windows_sys::w!("STATIC"),
                null(),
                WS_POPUP,
                0,
                0,
                size.0,
                size.1,
                null_mut(),
                null_mut(),
                null_mut(),
                null(),
            );
            if hwnd.is_null() {
                return None;
            }
            let hidden =
                can_exclude() && SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE) != 0;
            CAPTURED.store(!hidden, Ordering::SeqCst);
            WINDOW.store(hwnd as usize, Ordering::SeqCst);
            let dc = CreateCompatibleDC(null_mut());
            let mut bits = null_mut();
            let info = header(size.0, size.1);
            let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            let old = SelectObject(dc, bitmap);
            let canvas = Self {
                hwnd,
                dc,
                bitmap,
                old,
                bits: bits.cast(),
                size,
            };
            (!dc.is_null() && !bitmap.is_null() && !canvas.bits.is_null()).then_some(canvas)
        }
    }
    fn paint(&self, frame: &Frame, words: Option<&Words>) -> bool {
        let Some(map) = dash::draw(frame, words) else {
            return false;
        };
        let data = map.data();
        if data.len() != self.size.0 as usize * self.size.1 as usize * 4 {
            return false;
        }
        // SAFETY: the bitmap has exactly this many bytes and nothing else uses it.
        let out = unsafe { std::slice::from_raw_parts_mut(self.bits, data.len()) };
        for (to, from) in out
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(data.as_chunks::<4>().0)
        {
            *to = [from[2], from[1], from[0], from[3]];
        }
        true
    }
    fn place(&self, tip: (f32, f32), scale: f32) -> bool {
        let to = POINT {
            x: (tip.0 - dash::TIP.0 * scale).round() as i32,
            y: (tip.1 - dash::TIP.1 * scale).round() as i32,
        };
        let size = SIZE {
            cx: self.size.0,
            cy: self.size.1,
        };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        // SAFETY: own window and DC, and values that live during the call.
        unsafe {
            UpdateLayeredWindow(
                self.hwnd,
                null_mut(),
                &to,
                &size,
                self.dc,
                &POINT::default(),
                0,
                &blend,
                ULW_ALPHA,
            ) != 0
        }
    }
    fn show(&self, on: bool) {
        // SAFETY: own window.
        unsafe { ShowWindow(self.hwnd, if on { SW_SHOWNOACTIVATE } else { SW_HIDE }) };
        VISIBLE.store(on, Ordering::SeqCst);
    }
}
impl Drop for Canvas {
    fn drop(&mut self) {
        VISIBLE.store(false, Ordering::SeqCst);
        // SAFETY: created together above and used by this thread only.
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
            DestroyWindow(self.hwnd);
        }
    }
}

/// Beside the real pointer, on the side where there is room.
fn beside(cursor: (f32, f32), screen: RECT, scale: f32) -> (f32, f32) {
    let away = |at: f32, end: i32, room: f32| {
        if at + room * scale > end as f32 {
            at - 46.0 * scale
        } else {
            at + 22.0 * scale
        }
    };
    (
        away(cursor.0, screen.right, 70.0).max(screen.left as f32),
        away(cursor.1, screen.bottom, 110.0).max(screen.top as f32),
    )
}
fn screen_at(point: POINT) -> Option<RECT> {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: the structure carries its size.
    let ok =
        unsafe { GetMonitorInfoW(MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST), &mut info) };
    (ok != 0).then_some(info.rcMonitor)
}

fn show() {
    struct Ended;
    impl Drop for Ended {
        fn drop(&mut self) {
            RUNNING.store(false, Ordering::SeqCst);
        }
    }
    let ended = Ended;
    let mut canvas: Option<(Canvas, f32)> = None;
    let mut text: (String, f32, Option<Words>) = Default::default();
    let mut tip: Option<(f32, f32)> = None;
    // Where the current flight began.
    let mut flight: Option<((f32, f32), Instant)> = None;
    let mut drawn = Instant::now();
    let mut painted: Option<(Mood, bool)> = None;
    loop {
        let now = Instant::now();
        let (mood, line, since, target, clicked, calm) = {
            let Ok(mut slot) = STATE.lock() else { return };
            if let Some(s) = slot.as_mut()
                && s.clicked.is_some_and(|c| now.duration_since(c) > STAY)
            {
                s.clicked = None;
                s.target = None;
            }
            let gone = slot
                .as_ref()
                .is_none_or(|s| now > s.until || s.mood.is_none() && s.target.is_none());
            if gone {
                *slot = None;
                // Under the lock, so the next change starts a new thread.
                drop(canvas);
                drop(ended);
                return;
            }
            let Some(s) = slot.as_ref() else { return };
            let (mood, line) = s.mood.clone().unwrap_or((Mood::Working, String::new()));
            (mood, line, s.since, s.target, s.clicked, s.calm)
        };
        let mut cursor = POINT::default();
        // SAFETY: a writable point.
        if unsafe { GetCursorPos(&mut cursor) } == 0 {
            // A locked screen has no pointer.
            std::thread::sleep(Duration::from_millis(200));
            continue;
        }
        let anchor = target.map_or(cursor, |t| t.0);
        let scale = scale_at(anchor);
        if canvas.as_ref().is_none_or(|c| c.1 != scale) {
            let Some(new) = Canvas::new(scale) else {
                return;
            };
            canvas = Some((new, scale));
            painted = None;
        }
        let Some((window, _)) = canvas.as_ref() else {
            return;
        };
        let mut msg = MSG::default();
        // SAFETY: messages of this thread's own window.
        unsafe {
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        if ASIDE.load(Ordering::SeqCst) {
            if VISIBLE.load(Ordering::SeqCst) {
                window.show(false);
            }
            std::thread::sleep(Duration::from_millis(3));
            continue;
        }

        let spring = 1.0 - (-14.0 * now.duration_since(drawn).as_secs_f32().min(0.1)).exp();
        drawn = now;
        let rest = beside(
            (cursor.x as f32, cursor.y as f32),
            screen_at(cursor).unwrap_or_default(),
            scale,
        );
        let from = tip.unwrap_or(rest);
        let mut tail = (0.0, 0.0);
        let next = if let Some((point, started)) = target {
            let to = (point.x as f32, point.y as f32);
            let begun = match flight {
                Some((begun, when)) if when == started => begun,
                _ => {
                    flight = Some((from, started));
                    from
                }
            };
            let part = now.duration_since(started).as_secs_f32() / FLIGHT.as_secs_f32();
            let k = if calm { 1.0 } else { dash::ease(part) };
            let at = (
                begun.0 + (to.0 - begun.0) * k,
                begun.1 + (to.1 - begun.1) * k,
            );
            if part < 1.25 {
                let left = (1.25 - part).min(1.0);
                tail = (
                    (begun.0 - at.0) / scale * left,
                    (begun.1 - at.1) / scale * left,
                );
            }
            at
        } else {
            flight = None;
            let near = (rest.0 - from.0).hypot(rest.1 - from.1) < 0.6;
            if near || calm {
                rest
            } else {
                (
                    from.0 + (rest.0 - from.0) * spring,
                    from.1 + (rest.1 - from.1) * spring,
                )
            }
        };
        let moved = tip != Some(next);
        tip = Some(next);

        // The ring waits for the pointer to land.
        let landed = target.filter(|_| !calm).map(|t| t.1 + FLIGHT);
        let ripple = clicked
            .map(|c| now.saturating_duration_since(landed.map_or(c, |l| l.max(c))))
            .filter(|_| landed.is_none_or(|l| now >= l))
            .map(|age| age.as_secs_f32())
            .filter(|a| *a < 0.5);
        let time = now.duration_since(since).as_secs_f32();
        let busy = ripple.is_some()
            || tail != (0.0, 0.0)
            || !calm && matches!(mood, Mood::Listening | Mood::Thinking)
            || time < 1.2;
        let fresh = (text.0.as_str(), text.1) != (line.as_str(), scale);
        if fresh {
            let made = words(&line, scale);
            text = (line, scale, made);
        }
        if busy || fresh || painted != Some((mood, false)) {
            let frame = Frame {
                mood,
                time,
                level: f32::from_bits(LEVEL.load(Ordering::Relaxed)),
                scale,
                tail,
                ripple,
                calm,
            };
            if !window.paint(&frame, text.2.as_ref()) {
                return;
            }
            painted = Some((mood, busy));
        } else if !moved && VISIBLE.load(Ordering::SeqCst) {
            // Nothing to do while everything stands still.
            std::thread::sleep(Duration::from_millis(30));
            continue;
        }
        if !window.place(next, scale) {
            return;
        }
        #[cfg(test)]
        if let Ok(mut tip) = TIP.lock() {
            *tip = Some((next.0.round() as i32, next.1.round() as i32));
        }
        if !VISIBLE.load(Ordering::SeqCst) {
            window.show(true);
        }
        std::thread::sleep(Duration::from_millis(14));
    }
}

/// An empty name hides it.
pub fn show_mood(name: &str, text: &str, calm: bool) -> Result<(), &'static str> {
    let next = if name.is_empty() {
        None
    } else {
        let line = text.chars().filter(|c| !c.is_control()).take(80).collect();
        Some((Mood::named(name).ok_or("invalid")?, line))
    };
    mood(next, calm);
    Ok(())
}

/// Where the tip is right now, for tests on a real screen.
#[cfg(test)]
pub fn place() -> Option<(i32, i32)> {
    VISIBLE
        .load(Ordering::SeqCst)
        .then(|| TIP.lock().ok().and_then(|t| *t))?
}
/// Whether the system leaves the window out by itself. A test can switch to hiding it.
#[cfg(test)]
pub fn hides_by_itself(change: Option<bool>) -> bool {
    if let Some(by_itself) = change {
        CAPTURED.store(!by_itself, Ordering::SeqCst);
    }
    !CAPTURED.load(Ordering::SeqCst)
}
#[cfg(test)]
static TIP: Mutex<Option<(i32, i32)>> = Mutex::new(None);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn it_stays_on_the_screen_of_the_pointer() {
        let screen = RECT {
            left: -1920,
            right: 0,
            top: 0,
            bottom: 1080,
        };
        for scale in [1.0, 1.5, 3.0] {
            let (x, y) = beside((-1.0, 1079.0), screen, scale);
            assert!(x < -40.0 && y < 1040.0);
            assert_eq!(
                beside((-900.0, 500.0), screen, scale),
                (-900.0 + 22.0 * scale, 500.0 + 22.0 * scale)
            );
        }
    }
    #[test]
    fn labels_are_drawn_and_shortened() {
        let short = words("Dinliyorum", 1.5).unwrap();
        assert!(short.width > 60 && short.ink.iter().any(|&v| v > 200));
        let long = words(&"çok uzun bir yazı ".repeat(6), 1.0).unwrap();
        assert_eq!(long.width, dash::TEXT as u32);
        assert!(words("", 1.0).is_none());
    }
}
