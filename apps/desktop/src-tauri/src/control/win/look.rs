//! One picture of the window a session works on, taken from the visible screen. Other
//! programs in front of it and password fields are blanked before anything else sees it.
use super::{
    flow::{Place, all_windows},
    *,
};
use crate::control::sight::{Area, Sight, quiet};
use windows_sys::Win32::Graphics::{Dwm::*, Gdi::*};

fn frame_of(hwnd: HWND) -> Option<Area> {
    let mut r = windows_sys::Win32::Foundation::RECT::default();
    // SAFETY: a writable RECT of the documented size. The first call leaves out shadows.
    unsafe {
        let size = size_of_val(&r) as u32;
        let exact = DWMWA_EXTENDED_FRAME_BOUNDS as u32;
        if DwmGetWindowAttribute(hwnd, exact, (&raw mut r).cast(), size) != 0
            && GetWindowRect(hwnd, &mut r) == 0
        {
            return None;
        }
    }
    let area = Area(r.left, r.top, r.right, r.bottom);
    (area.width() > 1 && area.height() > 1).then_some(area)
}
fn screen() -> Area {
    // SAFETY: reads the size of the virtual desktop.
    unsafe {
        let (x, y) = (
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_YVIRTUALSCREEN),
        );
        Area(
            x,
            y,
            x + GetSystemMetrics(SM_CXVIRTUALSCREEN),
            y + GetSystemMetrics(SM_CYVIRTUALSCREEN),
        )
    }
}
/// Some programs keep an invisible window over the whole screen. The mouse goes through it.
/// When that cannot be shown, the window counts as covering. `above` are the ones over it.
fn covers(hwnd: HWND, area: Area, above: &[HWND]) -> bool {
    // SAFETY: only styles are read and handles compared.
    let style = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32;
    if style & WS_EX_TRANSPARENT != 0 {
        return false;
    }
    if style & WS_EX_LAYERED == 0 {
        return true;
    }
    let mut through = false;
    for i in 0..49 {
        let at = POINT {
            x: area.0 + (area.2 - area.0) * (i % 7 * 2 + 1) / 14,
            y: area.1 + (area.3 - area.1) * (i / 7 * 2 + 1) / 14,
        };
        match root(at) {
            Ok(top) if top == hwnd => return true,
            Ok(top) if !above.contains(&top) => through = true,
            _ => {}
        }
    }
    !through
}
/// Windows from the chosen one upwards. Its own menus and dialogs are shown, the rest hides
/// what lies under it.
fn layers(place: &Place) -> Result<Vec<(Area, bool)>> {
    let all = all_windows();
    let index = all
        .iter()
        .position(|&h| h == place.window())
        .ok_or("closed")?;
    let mut out = Vec::new();
    for (i, &hwnd) in all[..=index].iter().enumerate().rev() {
        if crate::indicator::is(hwnd) || crate::note::is(hwnd) {
            continue;
        }
        let Some(area) = frame_of(hwnd) else { continue };
        let own = owner(hwnd) == Ok(place.pid);
        if own || covers(hwnd, area, &all[..i]) {
            out.push((area, own));
        }
    }
    Ok(out)
}
fn secrets(client: &IUIAutomation2, place: &Place) -> Result<Vec<Area>> {
    // SAFETY: references stay in this apartment. Only positions are read.
    unsafe {
        let window = windows::Win32::Foundation::HWND(place.window());
        let root = uia(client.ElementFromHandle(window))?;
        let rule = uia(client.CreatePropertyCondition(UIA_IsPasswordPropertyId, &true.into()))?;
        // An empty result is a list of zero. An error means that we do not know.
        let found = uia(root.FindAll(TreeScope_Descendants, &rule))?;
        let mut out = Vec::new();
        for i in 0..uia(found.Length())? {
            let r = uia(uia(found.GetElement(i))?.CurrentBoundingRectangle())?;
            out.push(Area(r.left, r.top, r.right, r.bottom));
        }
        Ok(out)
    }
}
/// A tiny picture of the window, only to see whether something still moves.
pub(super) fn glance(place: &Place) -> Result<Vec<u8>> {
    let area = frame_of(place.window()).ok_or("nopicture")?;
    let (w, h) = (96, 54);
    let mut info = BITMAPINFO::default();
    info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = w;
    info.bmiHeader.biHeight = -h;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    // SAFETY: every handle is released here, and the pixels are copied before that.
    unsafe {
        let desk = GetDC(std::ptr::null_mut());
        let dc = CreateCompatibleDC(desk);
        let mut bits = std::ptr::null_mut();
        let none = std::ptr::null_mut();
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, none, 0);
        let mut out = Err("nopicture");
        if !dc.is_null() && !bitmap.is_null() && !bits.is_null() {
            let old = SelectObject(dc, bitmap);
            SetStretchBltMode(dc, HALFTONE);
            let (from, size) = ((area.0, area.1), (area.2 - area.0, area.3 - area.1));
            if StretchBlt(
                dc, 0, 0, w, h, desk, from.0, from.1, size.0, size.1, SRCCOPY,
            ) != 0
            {
                GdiFlush();
                let bytes = (w * h * 4) as usize;
                out = Ok(std::slice::from_raw_parts(bits.cast::<u8>(), bytes).to_vec());
            }
            SelectObject(dc, old);
        }
        DeleteObject(bitmap);
        DeleteDC(dc);
        ReleaseDC(std::ptr::null_mut(), desk);
        out
    }
}
fn copy(area: Area) -> Result<Vec<u8>> {
    let (w, h) = (area.width() as i32, area.height() as i32);
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..Default::default()
        },
        ..Default::default()
    };
    // SAFETY: every handle is released here. The bitmap has 32 bits per pixel, so its rows
    // need no padding, and it is copied out before it is deleted.
    unsafe {
        let desk = GetDC(std::ptr::null_mut());
        let dc = CreateCompatibleDC(desk);
        let mut bits = std::ptr::null_mut();
        let bitmap = CreateDIBSection(
            dc,
            &info,
            DIB_RGB_COLORS,
            &mut bits,
            std::ptr::null_mut(),
            0,
        );
        let mut out = Err("nopicture");
        if !dc.is_null() && !bitmap.is_null() && !bits.is_null() {
            let old = SelectObject(dc, bitmap);
            if BitBlt(dc, 0, 0, w, h, desk, area.0, area.1, SRCCOPY | CAPTUREBLT) != 0 {
                GdiFlush();
                let size = w as usize * h as usize * 4;
                out = Ok(std::slice::from_raw_parts(bits.cast::<u8>(), size).to_vec());
            }
            SelectObject(dc, old);
        }
        if !bitmap.is_null() {
            DeleteObject(bitmap);
        }
        if !dc.is_null() {
            DeleteDC(dc);
        }
        ReleaseDC(std::ptr::null_mut(), desk);
        out
    }
}
pub(super) fn look(client: &IUIAutomation2, place: &Place) -> Result<Sight> {
    place.alive()?;
    let secrets = secrets(client, place)?;
    let mut before = layers(place)?;
    for _ in 0..3 {
        let area = before
            .iter()
            .filter(|(_, own)| *own)
            .map(|(area, _)| *area)
            .reduce(Area::joined)
            .and_then(|a| a.shared(screen()))
            .ok_or("nopicture")?;
        let pixels = crate::indicator::without(|| copy(area))?;
        // A window that opened or moved meanwhile would be in the picture without a cover.
        let after = layers(place)?;
        if after == before {
            return Sight::new(area, &pixels, &before, &secrets);
        }
        before = after;
    }
    Err("nopicture")
}
/// An empty place for a card over this window, away from the mouse and `avoid`.
pub(super) fn calm(place: &Place, card: (u32, u32), mut avoid: Vec<Area>) -> Option<(i32, i32)> {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: a writable structure that carries its size.
    let known = unsafe {
        let screen = MonitorFromWindow(place.window(), MONITOR_DEFAULTTONEAREST);
        GetMonitorInfoW(screen, &mut info) != 0
    };
    let work = info.rcWork;
    let work = known.then_some(Area(work.left, work.top, work.right, work.bottom))?;
    if let Ok(at) = cursor() {
        avoid.push(Area(at.x - 70, at.y - 50, at.x + 70, at.y + 50));
    }
    let window = frame_of(place.window()).and_then(|a| a.shared(work));
    [window, Some(work)].into_iter().flatten().find_map(|area| {
        let pixels = crate::indicator::without(|| copy(area)).ok()?;
        quiet(area, &pixels, card, &avoid)
    })
}
/// The same for the window in front. Nosedive's own windows stay free.
pub(in crate::control) fn calm_in_front(card: (u32, u32)) -> Option<(i32, i32)> {
    let own = all_windows()
        .into_iter()
        .filter(|&h| {
            owner(h) == Ok(std::process::id()) && !crate::indicator::is(h) && !crate::note::is(h)
        })
        .filter_map(frame_of)
        .collect();
    calm(&super::flow::frontmost().ok()?, card, own)
}
