//! A non-activating Windows sprite. No hooks, cursor writes or captured frames.
use std::{
    ptr::{null, null_mut},
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{POINT, SIZE},
    Graphics::Gdi::*,
    UI::WindowsAndMessaging::*,
};

static GENERATION: AtomicU64 = AtomicU64::new(0);
const SIDE: i32 = 48;

pub fn set(active: bool) {
    let ticket = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    if active {
        let _ = std::thread::Builder::new()
            .name("dash".into())
            .spawn(move || show(ticket, None));
    }
}

pub fn mark(point: POINT) {
    let ticket = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    let _ = std::thread::Builder::new()
        .name("target-ring".into())
        .spawn(move || show(ticket, Some(point)));
}

fn ring() -> Option<Vec<u8>> {
    let mut image = tiny_skia::Pixmap::new(48, 48)?;
    let path = tiny_skia::PathBuilder::from_circle(24.0, 24.0, 17.0)?;
    for (width, color) in [(6.0, [12, 31, 35]), (3.0, [129, 248, 214])] {
        let mut paint = tiny_skia::Paint::default();
        paint.set_color_rgba8(color[0], color[1], color[2], 255);
        image.stroke_path(
            &path,
            &paint,
            &tiny_skia::Stroke {
                width,
                ..Default::default()
            },
            tiny_skia::Transform::identity(),
            None,
        );
    }
    let mut pixels = image.data().to_vec();
    for p in pixels.as_chunks_mut::<4>().0 {
        p.swap(0, 2)
    }
    Some(pixels)
}

fn pixels() -> Option<Vec<u8>> {
    let sprite = tiny_skia::Pixmap::decode_png(include_bytes!("../icons/dash48.png")).ok()?;
    if (sprite.width(), sprite.height()) != (SIDE as u32, SIDE as u32) {
        return None;
    }
    let mut pixels = sprite.data().to_vec();
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2)
    }
    Some(pixels)
}

fn position(x: i32, y: i32, bounds: RECT, t: f32) -> POINT {
    let bob = (2.5 * (6.0 * t).sin() + 4.0 * (-4.0 * t).exp() * (19.0 * t).sin()).round() as i32;
    let x = if x + SIDE + 18 > bounds.right {
        x - SIDE - 14
    } else {
        x + 16
    };
    let y = if y + SIDE + 25 > bounds.bottom {
        y - SIDE - 14
    } else {
        y + 16
    };
    POINT {
        x: x.max(bounds.left),
        y: (y + bob).max(bounds.top),
    }
}

use windows_sys::Win32::Foundation::RECT;

fn show(ticket: u64, fixed: Option<POINT>) {
    let Some(bytes) = (if fixed.is_some() { ring() } else { pixels() }) else {
        return;
    };
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: SIDE,
            biHeight: -SIDE,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..Default::default()
        },
        ..Default::default()
    };
    let style =
        WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
    // SAFETY: this thread owns the static-class popup, memory DC and top-down 32-bit DIB.
    // No handles escape. The selected bitmap is restored before release. All OS pointers
    // reference live stack values or an allocation checked against the PNG dimensions.
    unsafe {
        let hwnd = CreateWindowExW(
            style,
            windows_sys::w!("STATIC"),
            null(),
            WS_POPUP,
            0,
            0,
            SIDE,
            SIDE,
            null_mut(),
            null_mut(),
            null_mut(),
            null(),
        );
        if hwnd.is_null() {
            return;
        }
        let dc = CreateCompatibleDC(null_mut());
        if dc.is_null() {
            DestroyWindow(hwnd);
            return;
        }
        let mut ptr = null_mut();
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut ptr, null_mut(), 0);
        if !bitmap.is_null() && !ptr.is_null() {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr.cast::<u8>(), bytes.len());
            let old = SelectObject(dc, bitmap);
            let dim = SIZE { cx: SIDE, cy: SIDE };
            let origin = POINT::default();
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 244,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let start = Instant::now();
            let mut msg = MSG::default();
            let mut visible = false;
            while !old.is_null()
                && GENERATION.load(Ordering::SeqCst) == ticket
                && start.elapsed() < Duration::from_secs(100)
            {
                while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                if visible && fixed.is_some() {
                    std::thread::sleep(Duration::from_millis(25));
                    continue;
                }
                let mut cursor = POINT::default();
                if GetCursorPos(&mut cursor) == 0 {
                    break;
                }
                let mut monitor = MONITORINFO {
                    cbSize: size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                if GetMonitorInfoW(
                    MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST),
                    &mut monitor,
                ) == 0
                {
                    break;
                }
                let dst = if let Some(point) = fixed {
                    POINT {
                        x: point.x - SIDE / 2,
                        y: point.y - SIDE / 2,
                    }
                } else {
                    position(
                        cursor.x,
                        cursor.y,
                        monitor.rcMonitor,
                        start.elapsed().as_secs_f32(),
                    )
                };
                if UpdateLayeredWindow(
                    hwnd,
                    null_mut(),
                    &dst,
                    &dim,
                    dc,
                    &origin,
                    0,
                    &blend,
                    ULW_ALPHA,
                ) == 0
                {
                    break;
                }
                if !visible {
                    ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                    visible = true
                }
                std::thread::sleep(Duration::from_millis(16));
            }
            if !old.is_null() {
                SelectObject(dc, old);
            }
        }
        if !bitmap.is_null() {
            DeleteObject(bitmap);
        }
        DeleteDC(dc);
        DestroyWindow(hwnd);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sprite_stays_on_left_monitor_at_its_bottom_right_corner() {
        let bytes = pixels().unwrap();
        assert_eq!(bytes.len(), 48 * 48 * 4);
        assert!(bytes.as_chunks::<4>().0.iter().any(|v| v[3] > 0));
        let bounds = RECT {
            left: -1920,
            right: 0,
            top: 0,
            bottom: 1080,
        };
        for i in 0..90 {
            let p = position(-1, 1079, bounds, i as f32 / 60.0);
            assert!(p.x + SIDE <= 0 && p.y + SIDE <= 1080);
        }
    }
}
