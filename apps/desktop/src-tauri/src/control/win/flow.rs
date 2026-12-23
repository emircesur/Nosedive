//! The worker behind live mode. It turns sentences into single actions on one window and
//! asks the session before each. Control names are read, field contents never are.
use super::*;
use crate::control::{
    notes,
    session::{Countdown, Hands, Session},
    sight::{Sight, stirred},
    spoken::{
        self, Choice, Combo, Gate, Intent, Key, Move, Point, Policy, Reverse, Risk, Routine, Touch,
    },
};
use std::{path::PathBuf, sync::Mutex};
use windows::{
    Win32::{
        Foundation::HWND as UiaWindow,
        System::Com::{COINIT_APARTMENTTHREADED, CoTaskMemFree},
        UI::Shell::*,
    },
    core::{GUID, HSTRING, w},
};

/// The window a session works on. The handle is rechecked before every use.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    hwnd: usize,
    pub(super) pid: u32,
    pub(super) app: String,
}
impl Place {
    pub(super) fn window(&self) -> HWND {
        self.hwnd as HWND
    }
    pub(super) fn of(hwnd: HWND) -> Result<Self> {
        let pid = owner(hwnd)?;
        // A test build can only touch its own fixture. Production excludes itself.
        if (pid == std::process::id()) != cfg!(test) {
            return Err("self");
        }
        let app = app_name(pid)?;
        if spoken::off_limits(&app) {
            return Err("protected");
        }
        if ["Progman", "WorkerW", "Shell_TrayWnd"].contains(&class(hwnd).as_str()) {
            return Err("desktop");
        }
        Ok(Self {
            hwnd: hwnd as usize,
            pid,
            app,
        })
    }
    pub(super) fn alive(&self) -> Result<()> {
        // SAFETY: the OS validates the borrowed handle.
        if unsafe { IsWindow(self.window()) } == 0 || owner(self.window())? != self.pid {
            return Err("closed");
        }
        Ok(())
    }
    /// The window itself or a dialog it opened.
    fn in_front(&self) -> bool {
        // SAFETY: handles are only borrowed for a comparison.
        unsafe {
            let front = GetForegroundWindow();
            front == self.window() || GetAncestor(front, GA_ROOTOWNER) == self.window()
        }
    }
}

fn class(hwnd: HWND) -> String {
    let mut name = [0u16; 64];
    // SAFETY: the buffer length is passed along.
    let len = unsafe { GetClassNameW(hwnd, name.as_mut_ptr(), name.len() as i32) };
    String::from_utf16_lossy(&name[..len.max(0) as usize])
}
pub(super) fn title(hwnd: HWND) -> String {
    let mut text = [0u16; 256];
    // SAFETY: the buffer length is passed along. A hung window only returns its cached title.
    let len = unsafe { GetWindowTextW(hwnd, text.as_mut_ptr(), text.len() as i32) };
    clean(&String::from_utf16_lossy(&text[..len.max(0) as usize]), 120)
}
/// One visible line without control or direction characters.
pub(super) fn clean(text: &str, limit: usize) -> String {
    let flat: String = text
        .chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .filter(|&c| nosedive_core::command::validate(c.encode_utf8(&mut [0; 4])).is_ok())
        .collect();
    let words = flat.split_whitespace().collect::<Vec<_>>().join(" ");
    words.chars().take(limit).collect()
}

#[derive(Clone)]
pub(super) struct Item {
    pub(super) element: IUIAutomationElement,
    kind: &'static str,
    pub(super) label: String,
}

const KINDS: [(UIA_CONTROLTYPE_ID, &str); 13] = [
    (UIA_ButtonControlTypeId, "button"),
    (UIA_SplitButtonControlTypeId, "button"),
    (UIA_HyperlinkControlTypeId, "link"),
    (UIA_MenuItemControlTypeId, "menu"),
    (UIA_TabItemControlTypeId, "tab"),
    (UIA_ListItemControlTypeId, "item"),
    (UIA_TreeItemControlTypeId, "item"),
    (UIA_DataItemControlTypeId, "item"),
    (UIA_CheckBoxControlTypeId, "checkbox"),
    (UIA_RadioButtonControlTypeId, "option"),
    (UIA_ComboBoxControlTypeId, "list"),
    (UIA_EditControlTypeId, "edit"),
    (UIA_DocumentControlTypeId, "edit"),
];
fn kind(role: UIA_CONTROLTYPE_ID) -> Option<&'static str> {
    KINDS.iter().find(|(id, _)| *id == role).map(|k| k.1)
}

/// Visible, enabled controls in reading order, fetched in one call.
pub(super) fn controls(client: &IUIAutomation2, place: &Place, limit: usize) -> Result<Vec<Item>> {
    place.alive()?;
    // SAFETY: the window was just checked. The reference stays in this apartment.
    let root = uia(unsafe { client.ElementFromHandle(UiaWindow(place.window())) })?;
    inside(client, &root, None, limit)
}
/// Research passes the page itself, so the browser's own buttons are never followed.
pub(super) fn inside(
    client: &IUIAutomation2,
    root: &IUIAutomationElement,
    only: Option<UIA_CONTROLTYPE_ID>,
    limit: usize,
) -> Result<Vec<Item>> {
    // SAFETY: every reference stays in this apartment. Password fields are filtered by the
    // provider and checked again before a name is used. Values are not requested.
    unsafe {
        let roles = KINDS
            .iter()
            .filter(|(role, _)| only.is_none_or(|o| o == *role))
            .map(|(role, _)| {
                uia(client.CreatePropertyCondition(UIA_ControlTypePropertyId, &role.0.into()))
                    .map(Some)
            })
            .collect::<Result<Vec<_>>>()?;
        let mut rules = vec![
            Some(uia(client.CreateOrConditionFromNativeArray(&roles))?),
            Some(uia(client.CreatePropertyCondition(
                UIA_IsEnabledPropertyId,
                &true.into(),
            ))?),
            Some(uia(client.CreatePropertyCondition(
                UIA_IsPasswordPropertyId,
                &false.into(),
            ))?),
        ];
        // Research also follows links further down the page.
        if only.is_none() {
            rules.push(Some(uia(client.CreatePropertyCondition(
                UIA_IsOffscreenPropertyId,
                &false.into(),
            ))?));
        }
        let rule = uia(client.CreateAndConditionFromNativeArray(&rules))?;
        let cache = uia(client.CreateCacheRequest())?;
        for property in [
            UIA_NamePropertyId,
            UIA_ControlTypePropertyId,
            UIA_IsPasswordPropertyId,
        ] {
            uia(cache.AddProperty(property))?;
        }
        let found = uia(root.FindAllBuildCache(TreeScope_Descendants, &rule, &cache))?;
        let mut items = Vec::new();
        for i in 0..uia(found.Length())?.min(1500) {
            let Ok(element) = found.GetElement(i) else {
                continue;
            };
            if element.CachedIsPassword().map_or(true, |p| p.as_bool()) {
                continue;
            }
            let Some(mut kind) = element.CachedControlType().ok().and_then(kind) else {
                continue;
            };
            // Search boxes with suggestions call themselves lists. Real lists hold no text.
            if kind == "list" && editable(&element) && holds_text(&element) {
                kind = "edit";
            }
            if kind == "edit" && !editable(&element) {
                continue;
            }
            let label = clean(&element.CachedName().unwrap_or_default().to_string(), 120);
            if label.is_empty() && kind != "edit" {
                continue;
            }
            items.push(Item {
                element,
                kind,
                label,
            });
            if items.len() >= limit {
                break;
            }
        }
        Ok(items)
    }
}
fn holds_text(element: &IUIAutomationElement) -> bool {
    // SAFETY: only asks whether the pattern exists.
    unsafe { element.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId) }.is_ok()
}
/// A web page is also a document, but a read-only one.
fn editable(element: &IUIAutomationElement) -> bool {
    // SAFETY: only the read-only flag is requested, never the value.
    unsafe {
        match element.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId) {
            Ok(value) => value.CurrentIsReadOnly().is_ok_and(|v| !v.as_bool()),
            // Word processors offer text without a value.
            Err(_) => element
                .GetCurrentPattern(UIA_TextEditPatternId)
                .is_ok_and(|p| !windows::core::Interface::as_raw(&p).is_null()),
        }
    }
}
/// Static text next to a control, such as the question a "Yes" button answers. Walks up a
/// few levels and stops at the page or window.
fn nearby(client: &IUIAutomation2, element: &IUIAutomationElement) -> Result<String> {
    // SAFETY: every reference stays in this apartment. Only names of text are read.
    unsafe {
        let walker = uia(client.ControlViewWalker())?;
        let rule = uia(client
            .CreatePropertyCondition(UIA_ControlTypePropertyId, &UIA_TextControlTypeId.0.into()))?;
        let mut out = String::new();
        let mut level = element.clone();
        for _ in 0..4 {
            let Ok(parent) = walker.GetParentElement(&level) else {
                break;
            };
            let role = uia(parent.CurrentControlType())?;
            out = uia(parent.CurrentName())?.to_string();
            let texts = uia(parent.FindAll(TreeScope_Descendants, &rule))?;
            let count = uia(texts.Length())?;
            for i in 0..count.min(40) {
                if let Ok(name) = texts.GetElement(i).and_then(|t| t.CurrentName()) {
                    out.push(' ');
                    out.push_str(&name.to_string());
                }
            }
            if count > 12 || [UIA_WindowControlTypeId, UIA_DocumentControlTypeId].contains(&role) {
                break;
            }
            level = parent;
        }
        Ok(clean(&out, 2000))
    }
}
fn describe(items: &[Item]) -> Vec<Value> {
    items
        .iter()
        .take(80)
        .enumerate()
        .map(|(i, item)| json!({"id":i+1,"kind":item.kind,"label":item.label}))
        .collect()
}

/// The control still exists, is usable and has the name that was announced.
fn unchanged(place: &Place, item: &Item) -> Result<()> {
    place.alive()?;
    if protected(&item.element)? {
        return Err("protected");
    }
    // SAFETY: same apartment. The password flag was checked first.
    unsafe {
        let name = clean(
            &item
                .element
                .CurrentName()
                .map_err(|_| "changed")?
                .to_string(),
            120,
        );
        if name != item.label || !uia(item.element.CurrentIsEnabled())?.as_bool() {
            return Err("changed");
        }
    }
    Ok(())
}

/// Accessibility actions work without the pointer or the focus.
pub(super) fn press(item: &Item) -> Result<()> {
    let el = &item.element;
    // SAFETY: each pattern is requested by its own interface. Exactly one action runs.
    unsafe {
        if let Ok(p) = el.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId) {
            return p.Invoke().map_err(|_| "partial");
        }
        if let Ok(p) =
            el.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId)
        {
            return p.Select().map_err(|_| "partial");
        }
        if let Ok(p) = el.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId) {
            return p.Toggle().map_err(|_| "partial");
        }
        if let Ok(p) = el
            .GetCurrentPatternAs::<IUIAutomationExpandCollapsePattern>(UIA_ExpandCollapsePatternId)
        {
            return p.Expand().map_err(|_| "partial");
        }
        if let Ok(p) = el.GetCurrentPatternAs::<IUIAutomationLegacyIAccessiblePattern>(
            UIA_LegacyIAccessiblePatternId,
        ) && uia(p.CurrentDefaultAction()).is_ok_and(|a| !a.is_empty())
        {
            return p.DoDefaultAction().map_err(|_| "partial");
        }
    }
    Err("unsupported")
}

fn activate(client: &IUIAutomation2, place: &Place) -> Result<()> {
    place.alive()?;
    if place.in_front() {
        return Ok(());
    }
    // SAFETY: only the chosen window is shown and activated.
    unsafe {
        if IsIconic(place.window()) != 0 {
            ShowWindow(place.window(), SW_RESTORE);
        }
        if SetForegroundWindow(place.window()) == 0 || !place.in_front() {
            // Windows may refuse this from a background program. Accessibility may not.
            let root = uia(client.ElementFromHandle(UiaWindow(place.window())))?;
            let _ = root.SetFocus();
        }
    }
    let start = Instant::now();
    while !place.in_front() {
        if start.elapsed() > Duration::from_millis(500) {
            return Err("focus");
        }
        thread::sleep(Duration::from_millis(15));
    }
    Ok(())
}
fn focused(client: &IUIAutomation2, place: &Place) -> Result<IUIAutomationElement> {
    // SAFETY: same apartment. The password flag is checked before anything else.
    let element = uia(unsafe { client.GetFocusedElement() })?;
    if protected(&element)? {
        return Err("protected");
    }
    if !place.in_front() {
        return Err("focus");
    }
    Ok(element)
}

fn stroke(key: u16, scan: u16, flags: u32) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                wScan: scan,
                dwFlags: flags,
                ..Default::default()
            },
        },
    }
}
fn chord(key: Key) -> Vec<INPUT> {
    let (mods, vk): (&[u16], u16) = match key {
        Key::NextTab => (&[VK_CONTROL], VK_TAB),
        Key::PreviousTab => (&[VK_CONTROL, VK_SHIFT], VK_TAB),
        Key::NewTab => (&[VK_CONTROL], VK_T),
        Key::CloseTab => (&[VK_CONTROL], VK_W),
        Key::ReopenTab => (&[VK_CONTROL, VK_SHIFT], VK_T),
        Key::Back => (&[VK_MENU], VK_LEFT),
        Key::Forward => (&[VK_MENU], VK_RIGHT),
        Key::Reload => (&[], VK_F5),
        Key::Find => (&[VK_CONTROL], VK_F),
        Key::Top => (&[VK_CONTROL], VK_HOME),
        Key::Bottom => (&[VK_CONTROL], VK_END),
        Key::ZoomIn => (&[VK_CONTROL], VK_ADD),
        Key::ZoomOut => (&[VK_CONTROL], VK_SUBTRACT),
        Key::Enter => (&[], VK_RETURN),
        Key::Undo => (&[VK_CONTROL], VK_Z),
        Key::Redo => (&[VK_CONTROL], VK_Y),
    };
    let extra = if [VK_LEFT, VK_RIGHT, VK_HOME, VK_END].contains(&vk) {
        KEYEVENTF_EXTENDEDKEY
    } else {
        0
    };
    let mut batch: Vec<_> = mods.iter().map(|&m| stroke(m, 0, 0)).collect();
    batch.push(stroke(vk, 0, extra));
    batch.push(stroke(vk, 0, extra | KEYEVENTF_KEYUP));
    batch.extend(mods.iter().rev().map(|&m| stroke(m, 0, KEYEVENTF_KEYUP)));
    batch
}
fn letters(text: &str) -> Vec<INPUT> {
    text.encode_utf16()
        .flat_map(|unit| {
            [
                stroke(0, unit, KEYEVENTF_UNICODE),
                stroke(0, unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP),
            ]
        })
        .collect()
}
/// One call, so the person's own keys cannot land in between.
fn inject(batch: &[INPUT]) -> Result<()> {
    // SAFETY: a sized slice of fully initialized events.
    let sent = unsafe {
        SendInput(
            batch.len() as u32,
            batch.as_ptr(),
            size_of::<INPUT>() as i32,
        )
    };
    if sent as usize == batch.len() {
        Ok(())
    } else if sent == 0 {
        Err("protected")
    } else {
        Err("partial")
    }
}

/// Holds the keys for a moment, because games look at the keyboard only now and then.
fn hold(combo: &Combo) -> Result<()> {
    let main = match combo.key.as_str() {
        "space" => VK_SPACE,
        "escape" => VK_ESCAPE,
        "tab" => VK_TAB,
        "backspace" => VK_BACK,
        "delete" => VK_DELETE,
        "insert" => VK_INSERT,
        "left" => VK_LEFT,
        "right" => VK_RIGHT,
        "up" => VK_UP,
        "down" => VK_DOWN,
        "home" => VK_HOME,
        "end" => VK_END,
        "pageup" => VK_PRIOR,
        "pagedown" => VK_NEXT,
        key if key.len() == 1 => u16::from(key.as_bytes()[0].to_ascii_uppercase()),
        key => {
            let number: u16 = key[1..].parse().map_err(|_| "invalid")?;
            VK_F1 + number - 1
        }
    };
    let extended = [
        VK_LEFT, VK_RIGHT, VK_UP, VK_DOWN, VK_HOME, VK_END, VK_PRIOR, VK_NEXT, VK_DELETE, VK_INSERT,
    ]
    .contains(&main);
    let event = |vk: u16, up: u32| {
        // SAFETY: a table lookup of the current keyboard layout.
        let scan = unsafe { MapVirtualKeyW(u32::from(vk), MAPVK_VK_TO_VSC) } as u16;
        let far = if vk == main && extended {
            KEYEVENTF_EXTENDEDKEY
        } else {
            0
        };
        stroke(vk, scan, up | far)
    };
    let mut keys = Vec::new();
    for (on, vk) in [
        (combo.ctrl, VK_CONTROL),
        (combo.alt, VK_MENU),
        (combo.shift, VK_SHIFT),
        (true, main),
    ] {
        if on {
            keys.push(vk);
        }
    }
    let down: Vec<_> = keys.iter().map(|&vk| event(vk, 0)).collect();
    let up: Vec<_> = keys
        .iter()
        .rev()
        .map(|&vk| event(vk, KEYEVENTF_KEYUP))
        .collect();
    let pressed = inject(&down);
    if pressed.is_ok() {
        thread::sleep(Duration::from_millis(45));
    }
    // Nothing stays pressed, whatever happened before.
    inject(&up).and(pressed)
}
/// Real mouse input at a place on the screen.
fn touch(kind: Touch, at: POINT, to: POINT) -> Result<()> {
    let travel = |p| Ok::<_, &'static str>(mouse_batch(p, &Operation::Click)?.swap_remove(0));
    // SAFETY: reads one system setting. Windows swaps injected buttons as well.
    let swapped = unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0;
    let (down, up) = if (kind == Touch::Right) == swapped {
        (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP)
    } else {
        (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP)
    };
    let wait = |ms| thread::sleep(Duration::from_millis(ms));
    inject(&[travel(at)?])?;
    wait(30);
    let press = || inject(&[travel(at)?, mouse(down, 0, 0, 0)]);
    let release = || inject(&[mouse(up, 0, 0, 0)]);
    // The button never stays down, whatever fails in between.
    let click = |ms| {
        let pressed = press();
        wait(ms);
        release().and(pressed)
    };
    if kind != Touch::Drag {
        click(40)?;
        if kind == Touch::Double {
            wait(40);
            click(30)?;
        }
        return Ok(());
    }
    let moved = press().and_then(|()| {
        wait(40);
        (1..=12).try_for_each(|i| {
            let part = |a: i32, b: i32| a + (b - a) * i / 12;
            inject(&[travel(POINT {
                x: part(at.x, to.x),
                y: part(at.y, to.y),
            })?])?;
            wait(14);
            Ok(())
        })
    });
    wait(60);
    release().and(moved)
}

fn scroll(place: &Place, lines: i16) -> Result<()> {
    place.alive()?;
    let start = cursor()?;
    let over = |p: POINT| {
        root(p).is_ok_and(|hwnd| {
            // SAFETY: handles are only compared.
            hwnd == place.window() || unsafe { GetAncestor(hwnd, GA_ROOTOWNER) } == place.window()
        })
    };
    if over(start) {
        return inject(&mouse_batch(start, &Operation::Wheel(lines))?);
    }
    let mut area = windows_sys::Win32::Foundation::RECT::default();
    // SAFETY: valid writable buffer.
    if unsafe { GetWindowRect(place.window(), &mut area) } == 0 {
        return Err("closed");
    }
    // The strip covers the top center, so look for an uncovered spot further down first.
    let x = area.left.midpoint(area.right);
    let middle = [2, 3, 4, 1]
        .map(|part| POINT {
            x,
            y: area.top + (area.bottom - area.top) * part / 5,
        })
        .into_iter()
        .find(|&p| over(p))
        .ok_or("covered")?;
    inject(&mouse_batch(middle, &Operation::Wheel(lines))?)?;
    // The wheel message goes to the window under the pointer when it is handled.
    thread::sleep(Duration::from_millis(40));
    // SAFETY: puts the pointer back where the person left it.
    unsafe { SetCursorPos(start.x, start.y) };
    Ok(())
}

/// Everything visible on the screen, front to back.
pub(super) fn all_windows() -> Vec<HWND> {
    all_windows_and_minimized()
        .into_iter()
        // SAFETY: only described.
        .filter(|&hwnd| unsafe { IsIconic(hwnd) } == 0)
        .collect()
}
fn all_windows_and_minimized() -> Vec<HWND> {
    use windows_sys::Win32::{
        Foundation::LPARAM,
        Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute},
    };
    unsafe extern "system" fn add(hwnd: HWND, list: LPARAM) -> i32 {
        // SAFETY: `list` is the vector below, alive for the whole enumeration.
        unsafe { (*(list as *mut Vec<HWND>)).push(hwnd) };
        1
    }
    let mut all: Vec<HWND> = Vec::new();
    // SAFETY: the callback only runs during this call.
    unsafe { EnumWindows(Some(add), &raw mut all as LPARAM) };
    all.into_iter()
        .filter(|&hwnd| {
            let mut cloaked = 0u32;
            // SAFETY: a writable value of the documented size.
            unsafe {
                DwmGetWindowAttribute(
                    hwnd,
                    DWMWA_CLOAKED as u32,
                    (&raw mut cloaked).cast(),
                    size_of::<u32>() as u32,
                );
                IsWindowVisible(hwnd) != 0 && cloaked == 0
            }
        })
        .collect()
}
/// Main windows of other programs, front to back.
fn windows_in_order() -> Vec<HWND> {
    all_windows_and_minimized()
        .into_iter()
        // SAFETY: only described.
        .filter(|&hwnd| unsafe {
            GetWindow(hwnd, GW_OWNER).is_null()
                && GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW == 0
        })
        .filter(|&hwnd| !title(hwnd).is_empty())
        .take(60)
        .collect()
}
/// The window the person is looking at, even when Nosedive itself has the focus.
pub(super) fn frontmost() -> Result<Place> {
    // SAFETY: only described. `Place` refuses Nosedive, the desktop and protected apps.
    let front = unsafe { GetForegroundWindow() };
    match Place::of(front) {
        // Between two windows, Windows may report none at all for a moment.
        Err("self" | "changed") => windows_in_order()
            .into_iter()
            // SAFETY: the handle was just listed.
            .filter(|&hwnd| unsafe { IsIconic(hwnd) } == 0)
            .find_map(|hwnd| match Place::of(hwnd) {
                Err("self") => None,
                other => Some(other),
            })
            .unwrap_or(Err("desktop")),
        other => other,
    }
}
fn today() -> String {
    let mut now = windows_sys::Win32::Foundation::SYSTEMTIME::default();
    // SAFETY: a valid writable value.
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut now) };
    format!("{:04}-{:02}-{:02}", now.wYear, now.wMonth, now.wDay)
}
fn find_window(name: &str) -> Result<Place> {
    let mut places: Vec<(Place, String)> = Vec::new();
    for hwnd in windows_in_order() {
        if let Ok(place) = Place::of(hwnd)
            && !places.iter().any(|(p, _)| p.pid == place.pid)
        {
            let title = title(hwnd);
            places.push((place, title));
        }
    }
    let stem = |p: &(Place, String)| p.0.app.trim_end_matches(".exe").to_owned();
    let stems: Vec<_> = places.iter().map(stem).collect();
    let i = match spoken::matching(name, stems.iter().map(String::as_str)) {
        Err("notfound") => spoken::matching(name, places.iter().map(|p| p.1.as_str()))?,
        other => other?,
    };
    Ok(places.swap_remove(i).0)
}

/// Installed programs as the Start menu names them. Runs in its own shell apartment.
fn in_shell<T: Send + 'static>(work: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    thread::spawn(move || {
        // SAFETY: a fresh thread with its own apartment, closed after the work.
        unsafe {
            uia(CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok())?;
            let result = work();
            CoUninitialize();
            result
        }
    })
    .join()
    .map_err(|_| "unavailable")?
}
fn programs() -> Result<Vec<(String, String)>> {
    let list = listed(&FOLDERID_AppsFolder, SIGDN_PARENTRELATIVEPARSING)?;
    Ok(list
        .into_iter()
        .map(|(name, id)| (name, format!("shell:AppsFolder\\{id}")))
        .collect())
}
/// Icons on the desktop, including shortcuts for all users.
fn icons() -> Result<Vec<(String, String)>> {
    listed(&FOLDERID_Desktop, SIGDN_DESKTOPABSOLUTEPARSING)
}
/// Names and shell addresses of one folder, as Explorer shows them.
fn listed(folder: &'static GUID, form: SIGDN) -> Result<Vec<(String, String)>> {
    in_shell(move || {
        // SAFETY: shell strings are copied and released right away.
        unsafe {
            let folder: IShellItem = uia(SHGetKnownFolderItem(folder, KF_FLAG_DEFAULT, None))?;
            let items: IEnumShellItems = uia(folder.BindToHandler(None, &BHID_EnumItems))?;
            let text = |item: &IShellItem, form| {
                let raw = item.GetDisplayName(form).ok()?;
                let text = raw.to_string().ok();
                CoTaskMemFree(Some(raw.0.cast()));
                text
            };
            let mut out = Vec::new();
            let mut slot = [None];
            while out.len() < 2000 && items.Next(&mut slot, None).is_ok() {
                let Some(item) = slot[0].take() else { break };
                if let (Some(name), Some(id)) =
                    (text(&item, SIGDN_NORMALDISPLAY), text(&item, form))
                {
                    out.push((clean(&name, 100), id));
                }
            }
            Ok(out)
        }
    })
}
/// The person's own folders by their spoken names.
fn folders() -> Vec<(String, String)> {
    [
        ("indirilenler", "Downloads"),
        ("indirilenler klasörü", "Downloads"),
        ("downloads", "Downloads"),
        ("belgeler", "Personal"),
        ("belgeler klasörü", "Personal"),
        ("belgelerim", "Personal"),
        ("documents", "Personal"),
        ("resimler", "My Pictures"),
        ("resimler klasörü", "My Pictures"),
        ("pictures", "My Pictures"),
        ("videolar", "My Video"),
        ("videolar klasörü", "My Video"),
        ("videos", "My Video"),
        ("müzikler", "My Music"),
        ("müzik klasörü", "My Music"),
        ("masaüstü", "Desktop"),
        ("masaüstü klasörü", "Desktop"),
        ("desktop", "Desktop"),
    ]
    .map(|(name, id)| (name.to_owned(), format!("shell:{id}")))
    .into()
}
/// `target` comes from the shell's own lists above, never from a sentence.
fn launch(target: String) -> Result<()> {
    in_shell(move || {
        let target = HSTRING::from(target);
        // SAFETY: opens an entry that the shell itself listed, without arguments.
        let code = unsafe {
            ShellExecuteW(
                None,
                w!("open"),
                &target,
                None,
                None,
                windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL,
            )
        };
        // Give the shell a moment to hand over before the apartment closes.
        thread::sleep(Duration::from_millis(300));
        if code.0 as usize > 32 {
            Ok(())
        } else {
            Err("unavailable")
        }
    })
}

pub(super) struct Worker<'a> {
    pub(super) client: IUIAutomation2,
    pub(super) session: &'a Session,
    pub(super) policy: &'a Policy,
    pub(super) brain: Option<Brain>,
    /// The model takes pictures and the person allows it.
    pub(super) eyes: bool,
    /// What the model was shown last. Positions only make sense together with it.
    sight: Option<Sight>,
    pub(super) place: Option<Place>,
    pub(super) progress: &'a dyn Fn(Value) -> Result<()>,
    talk: Vec<String>,
    routines: Vec<Routine>,
    /// Where answers are saved.
    folder: Option<PathBuf>,
    /// The last answer with its topic and sources.
    pub(super) answer: Option<(String, String, Vec<Value>)>,
    done: Option<Done>,
    /// Why there is no window right now.
    blocked: &'static str,
    /// The model wrote the text of this step, so it is treated like sending something.
    composed: bool,
    /// Where the time went since the last finished action.
    spent: std::cell::Cell<Spent>,
    /// Planned steps for tests, in place of the model.
    #[cfg(test)]
    script: std::cell::RefCell<std::collections::VecDeque<Value>>,
}
/// Milliseconds for reading the window, for the model and for countdowns or questions.
#[derive(Clone, Copy, Default)]
struct Spent {
    look: u64,
    model: u64,
    wait: u64,
}
/// What a task did so far.
struct Trail {
    done: Vec<String>,
    last: String,
    repeats: usize,
}
/// What the last action was, for "undo".
struct Done {
    intent: Intent,
    kind: String,
    label: String,
    before: Option<Place>,
    after: Option<Place>,
}
/// How a session finds its first window.
pub enum Start {
    /// The window under the pointer after three seconds.
    Pick,
    /// The one from last time.
    Resume(Option<Place>),
    /// The one in front, after "Hey Nose".
    Front,
}
pub struct Setup {
    pub policy: Policy,
    pub brain: Option<Brain>,
    pub routines: Vec<Routine>,
    pub folder: Option<PathBuf>,
    pub start: Start,
}

impl Worker<'_> {
    fn count(&self, add: impl FnOnce(&mut Spent)) {
        let mut spent = self.spent.get();
        add(&mut spent);
        self.spent.set(spent);
    }
    /// Reports a finished action together with the time it took.
    fn finished(&self, mut what: Value) -> Result<()> {
        let t = self.spent.take();
        what["state"] = json!("done");
        what["spent"] = json!({"look":t.look,"model":t.model,"wait":t.wait});
        (self.progress)(what)
    }
    pub(super) fn here(&self) -> Result<&Place> {
        let place = self.place.as_ref().ok_or(self.blocked)?;
        place.alive()?;
        Ok(place)
    }
    /// In whole computer mode, each command goes to the window in front at that moment.
    fn follow(&mut self) -> Result<()> {
        if !self.policy.everywhere {
            return Ok(());
        }
        match frontmost() {
            Ok(place) if self.place.as_ref() == Some(&place) => Ok(()),
            Ok(place) => self.attach(place),
            // A password manager or an empty desktop. Opening and switching still work.
            Err(reason) => {
                self.place = None;
                self.blocked = reason;
                (self.progress)(json!({"state":"window","app":"","title":""}))
            }
        }
    }
    pub(super) fn attach(&mut self, place: Place) -> Result<()> {
        (self.progress)(json!({"state":"window","app":place.app,"title":title(place.window())}))?;
        self.place = Some(place);
        Ok(())
    }

    /// Announce, wait for the consent this risk needs, and return ready to act.
    pub(super) fn consent(&self, turn: u64, gate: Gate, risk: Risk, mut what: Value) -> Result<()> {
        if gate == Gate::Now {
            return self.session.current(turn);
        }
        // Actions without a label are approved by their own name, such as "enter".
        let name = match what["label"].as_str() {
            Some(label) if !label.is_empty() => label,
            _ => what["action"].as_str().unwrap_or(""),
        };
        let token = self.session.offer(turn, name, risk == Risk::Critical)?;
        what["state"] = json!("pending");
        what["token"] = json!(token);
        what["risk"] = json!(match risk {
            Risk::Critical => "critical",
            Risk::High => "high",
            _ => "medium",
        });
        what["ms"] = json!(match gate {
            Gate::Countdown(time) => Some(time.as_millis() as u64),
            _ => None,
        });
        (self.progress)(what)?;
        let asked = Instant::now();
        let mut count = Countdown::new(gate, asked);
        let at = cursor()?;
        let mut hands = Hands::new((at.x, at.y), input_stamp()?, Instant::now());
        // Answering a question needs the mouse, so only a countdown watches for it.
        let watch = matches!(gate, Gate::Countdown(_)) && !self.policy.together;
        let result = loop {
            let now = Instant::now();
            if watch {
                let at = cursor()?;
                if hands.took_over((at.x, at.y), input_stamp()?, now) {
                    break Err("takeover");
                }
            }
            if let Some(done) = self.session.poll(turn, &mut count, now) {
                break done;
            }
            thread::sleep(Duration::from_millis(8));
        };
        self.session.settle();
        self.count(|t| t.wait += asked.elapsed().as_millis() as u64);
        result?;
        self.session.current(turn)
    }

    /// Shared mouse and keyboard: wait for a free moment.
    fn free_hands(&self, turn: u64) -> Result<()> {
        let start = Instant::now();
        let mut stamp = input_stamp()?;
        let mut quiet = Instant::now();
        let need = Duration::from_millis(if self.policy.together { 700 } else { 60 });
        loop {
            self.session.current(turn)?;
            let latest = input_stamp()?;
            if latest != stamp || interaction_held() {
                stamp = latest;
                quiet = Instant::now();
            }
            if quiet.elapsed() >= need {
                return Ok(());
            }
            let patience = if self.policy.together { 20 } else { 2 };
            if start.elapsed() > Duration::from_secs(patience) {
                return Err("takeover");
            }
            thread::sleep(Duration::from_millis(8));
        }
    }
    /// Bring the window forward, act, and in shared work give the person theirs back.
    fn with_focus(&self, turn: u64, act: impl FnOnce(&Place) -> Result<()>) -> Result<()> {
        let place = self.here()?;
        self.free_hands(turn)?;
        // SAFETY: the handle is only used to restore the person's own window.
        let before = unsafe { GetForegroundWindow() };
        activate(&self.client, place)?;
        self.session.current(turn)?;
        let result = act(place);
        if self.policy.together && before != place.window() && !before.is_null() {
            thread::sleep(Duration::from_millis(60));
            // SAFETY: a stale handle is simply refused.
            unsafe { SetForegroundWindow(before) };
        }
        result
    }

    /// Closes the tab in front as long as it shows a page that was opened for research.
    pub(super) fn close_visited(&self, turn: u64, visited: &[String]) -> Result<()> {
        for _ in 0..visited.len().min(6) {
            self.yield_to_person(turn)?;
            match self.address() {
                Ok(url) if visited.contains(&url) => {}
                _ => break,
            }
            self.with_focus(turn, |place| {
                focused(&self.client, place)?;
                inject(&chord(Key::CloseTab))
            })?;
            self.pause(turn, 500)?;
        }
        Ok(())
    }
    pub(super) fn go_back(&self, turn: u64) -> Result<()> {
        self.with_focus(turn, |place| {
            focused(&self.client, place)?;
            inject(&chord(Key::Back))
        })
    }
    fn rate(&self, intent: &Intent, label: &str) -> (Gate, Risk) {
        self.rate_with(intent, label, "")
    }
    fn rate_with(&self, intent: &Intent, label: &str, around: &str) -> (Gate, Risk) {
        let app = self.place.as_ref().map_or("", |p| p.app.as_str());
        let risk = spoken::risk(intent, label, app, around);
        (self.policy.gate(intent, risk, app), risk)
    }
    /// The question a button or Enter would answer: window title and nearby text.
    fn question(&self, place: &Place, element: Option<&IUIAutomationElement>) -> String {
        // SAFETY: only described. The front window may be a dialog of the chosen one.
        let front = unsafe { GetForegroundWindow() };
        let mut out = title(if place.in_front() {
            front
        } else {
            place.window()
        });
        if let Some(text) = element.and_then(|e| nearby(&self.client, e).ok()) {
            out.push(' ');
            out.push_str(&text);
        }
        out
    }
    /// Enter acts on whatever has the focus, so that is what gets rated.
    fn enter(&self, place: &Place) -> (Gate, Risk) {
        let mut label = String::new();
        let mut around = self.question(place, None);
        if place.in_front()
            && let Ok(element) = focused(&self.client, place)
        {
            // SAFETY: the password flag was checked by `focused`.
            label = unsafe { element.CurrentName() }
                .map(|n| clean(&n.to_string(), 120))
                .unwrap_or_default();
            if !editable(&element) {
                around = self.question(place, Some(&element));
            }
        }
        self.rate_with(&Intent::Key(Key::Enter), &label, &around)
    }

    fn typing(
        &self,
        turn: u64,
        text: &str,
        field: Option<&str>,
        chosen: Option<Item>,
    ) -> Result<Value> {
        let place = self.here()?;
        let mut blind = false;
        let item = if let Some(item) = chosen {
            item
        } else {
            let mut fields: Vec<_> = controls(&self.client, place, 400)?
                .into_iter()
                .filter(|i| i.kind == "edit")
                .collect();
            if let Some(name) = field {
                let i = spoken::matching(name, fields.iter().map(|f| f.label.as_str()))?;
                fields.swap_remove(i)
            } else if place.in_front()
                && let Ok(element) = focused(&self.client, place)
                && editable(&element)
            {
                // SAFETY: the password flag was checked by `focused`.
                let name = uia(unsafe { element.CurrentName() })?.to_string();
                Item {
                    element,
                    kind: "edit",
                    label: clean(&name, 120),
                }
            } else if self.sight.is_some() && place.in_front() {
                // The model saw where the text goes, for example on a canvas.
                blind = true;
                let element = focused(&self.client, place)?;
                // SAFETY: the password flag was checked by `focused`.
                let name = uia(unsafe { element.CurrentName() })?.to_string();
                Item {
                    element,
                    kind: "edit",
                    label: clean(&name, 120),
                }
            } else {
                match fields.len() {
                    0 => return Err("nofield"),
                    1 => fields.swap_remove(0),
                    _ => return Err("whichfield"),
                }
            }
        };
        let intent = Intent::Type {
            text: text.to_owned(),
            field: None,
        };
        let (mut gate, mut risk) = self.rate(&intent, &item.label);
        if (self.composed || blind) && risk == Risk::Medium {
            risk = Risk::High;
            gate = self.policy.gate(&intent, risk, &place.app);
        }
        let what = json!({"action":"type","label":item.label,"text":text,"app":place.app});
        self.consent(turn, gate, risk, what.clone())?;
        unchanged(place, &item)?;
        self.with_focus(turn, |place| {
            if !blind {
                // SAFETY: focuses the announced field only.
                uia(unsafe { item.element.SetFocus() })?;
            }
            self.entered(place, &item)?;
            self.session.current(turn)?;
            inject(&letters(text))
        })?;
        Ok(what)
    }
    /// Waits until the announced field has the focus.
    fn entered(&self, place: &Place, item: &Item) -> Result<()> {
        let start = Instant::now();
        loop {
            let now = focused(&self.client, place)?;
            // SAFETY: both references belong to this apartment.
            if uia(unsafe { self.client.CompareElements(&now, &item.element) })?.as_bool() {
                return Ok(());
            }
            if start.elapsed() > Duration::from_millis(400) {
                return Err("focus");
            }
            thread::sleep(Duration::from_millis(15));
        }
    }
    /// The search box of the page or app in front. The browser's address bar is left out.
    fn search_field(&self, place: &Place) -> Result<Item> {
        let mut fields = if spoken::browser(&place.app) {
            inside(&self.client, &self.document()?, None, 600)?
        } else {
            controls(&self.client, place, 600)?
        };
        fields.retain(|i| i.kind == "edit");
        let labels: Vec<_> = fields
            .iter()
            .map(|i| {
                // SAFETY: describes the field, never its text.
                let (role, id) = unsafe {
                    (
                        i.element.CurrentAriaRole().unwrap_or_default(),
                        i.element.CurrentAutomationId().unwrap_or_default(),
                    )
                };
                let role = role.to_string();
                let role = if role.contains("search") {
                    "search"
                } else {
                    ""
                };
                let id = id.to_string().to_lowercase();
                let id = if id.contains("search") { "search" } else { "" };
                format!("{} {role} {id}", i.label)
            })
            .collect();
        let i = spoken::search_box(&labels).ok_or("nofield")?;
        Ok(fields.swap_remove(i))
    }
    /// Words and Enter under one consent, because both are announced together.
    pub(super) fn searching(&self, turn: u64, text: &str, chosen: Option<Item>) -> Result<Value> {
        let place = self.here()?;
        let item = match chosen {
            Some(item) => item,
            None => self.search_field(place)?,
        };
        let intent = Intent::Search(text.to_owned());
        let around = self.question(place, None);
        let (mut gate, mut risk) = self.rate_with(&intent, &item.label, &around);
        if self.composed && risk == Risk::Medium {
            risk = Risk::High;
            gate = self.policy.gate(&intent, risk, &place.app);
        }
        let what = json!({"action":"search","label":item.label,"text":text,"app":place.app});
        self.mark(&item);
        self.consent(turn, gate, risk, what.clone())
            .and_then(|()| unchanged(place, &item))
            .inspect_err(|_| crate::indicator::set(false))?;
        self.with_focus(turn, |place| {
            // SAFETY: focuses the announced field only.
            uia(unsafe { item.element.SetFocus() })?;
            self.entered(place, &item)?;
            self.session.current(turn)?;
            // Older words in the box are replaced.
            for keys in ["home", "shift+end"] {
                hold(&Combo::read(keys, Risk::Low).ok_or("invalid")?)?;
            }
            inject(&letters(text))?;
            self.clicked(&item);
            // Pages read the box after each letter. Enter only goes to the same box.
            thread::sleep(Duration::from_millis(120));
            self.session.current(turn)?;
            self.entered(place, &item)?;
            inject(&chord(Key::Enter))
        })?;
        Ok(what)
    }

    fn pressing(&self, turn: u64, name: &str, chosen: Option<Item>) -> Result<Value> {
        let place = self.here()?;
        let item = match chosen {
            Some(item) => item,
            None => {
                let mut items: Vec<_> = controls(&self.client, place, 600)?
                    .into_iter()
                    .filter(|i| i.kind != "edit")
                    .collect();
                let i = match spoken::matching(name, items.iter().map(|c| c.label.as_str())) {
                    // A real button is a better guess than a list entry with the same name.
                    Err("ambiguous") => {
                        items.retain(|i| i.kind == "button");
                        spoken::matching(name, items.iter().map(|c| c.label.as_str()))
                            .map_err(|_| "ambiguous")?
                    }
                    other => other?,
                };
                items.swap_remove(i)
            }
        };
        let around = if spoken::agrees(&item.label) {
            self.question(place, Some(&item.element))
        } else {
            String::new()
        };
        let (gate, risk) = self.rate_with(&Intent::Press(name.to_owned()), &item.label, &around);
        let what = json!({"action":"press","kind":item.kind,"label":item.label,"app":place.app});
        self.mark(&item);
        self.consent(turn, gate, risk, what.clone())
            .and_then(|()| unchanged(place, &item))
            .and_then(|()| self.session.current(turn))
            .and_then(|()| press(&item))
            .inspect_err(|_| crate::indicator::set(false))?;
        self.clicked(&item);
        Ok(what)
    }
    /// Uses a place the model saw. What is really there decides about the consent, together
    /// with the model's own words for it.
    fn pointing(&self, turn: u64, p: &Point) -> Result<Value> {
        let place = self.here()?;
        let sight = self.sight.as_ref().ok_or("changed")?;
        let ends = if p.touch == Touch::Drag {
            vec![p.at, p.to]
        } else {
            vec![p.at]
        };
        // The note card may lie over the target. It comes back afterwards.
        let _aside = crate::note::Aside::from(&ends);
        let spot = |(x, y): (i32, i32)| POINT { x, y };
        let ours = || {
            ends.iter()
                .all(|&at| root(spot(at)).and_then(owner) == Ok(place.pid))
        };
        let read = || -> Result<String> {
            if !ours() {
                return Err("covered");
            }
            let mut names = Vec::new();
            for &at in &ends {
                names.extend(self.named_at(spot(at))?);
            }
            Ok(names.join(" "))
        };
        let real = read()?;
        let rated = format!("{real} {}", p.label);
        let around = if spoken::agrees(&rated) {
            let at = windows::Win32::Foundation::POINT {
                x: p.at.0,
                y: p.at.1,
            };
            // SAFETY: same apartment. Only names of texts are read from it.
            let element = unsafe { self.client.ElementFromPoint(at) }.ok();
            self.question(place, element.as_ref())
        } else {
            String::new()
        };
        let (gate, risk) = self.rate_with(&Intent::Point(p.clone()), &rated, &around);
        let label = if real.is_empty() { &p.label } else { &real };
        let what = json!({"action":p.touch.name(),"label":label,"app":place.app});
        crate::indicator::mark(spot(p.at));
        self.consent(turn, gate, risk, what.clone())
            .inspect_err(|_| crate::indicator::set(false))?;
        if read()? != real {
            return Err("changed");
        }
        let now = look::look(&self.client, place)?;
        if ends.iter().any(|&at| sight.differs(&now, at)) {
            return Err("changed");
        }
        self.with_focus(turn, |_| {
            if !ours() {
                return Err("covered");
            }
            let before = cursor()?;
            touch(p.touch, spot(p.at), spot(p.to))?;
            crate::indicator::click(spot(p.to));
            if self.policy.together {
                thread::sleep(Duration::from_millis(40));
                // SAFETY: puts the pointer back where the person left it.
                unsafe { SetCursorPos(before.x, before.y) };
            }
            Ok(())
        })?;
        Ok(what)
    }
    fn keying(&self, turn: u64, combo: &Combo) -> Result<Value> {
        let place = self.here()?;
        let (mut label, mut around) = (String::new(), String::new());
        // Space presses the focused button.
        if combo.key == "space"
            && place.in_front()
            && let Ok(element) = focused(&self.client, place)
            && !editable(&element)
        {
            // SAFETY: the password flag was checked by `focused`.
            label = unsafe { element.CurrentName() }
                .map(|n| clean(&n.to_string(), 120))
                .unwrap_or_default();
            around = self.question(place, Some(&element));
        }
        let (gate, risk) = self.rate_with(&Intent::Combo(combo.clone()), &label, &around);
        let what = json!({"action":"key","label":combo.name(),"app":place.app});
        self.consent(turn, gate, risk, what.clone())?;
        self.with_focus(turn, |place| {
            match focused(&self.client, place) {
                // Games often have no focused element to describe.
                Ok(_) | Err("unavailable") => {}
                Err(reason) => return Err(reason),
            }
            hold(combo)
        })?;
        Ok(what)
    }
    /// Takes a picture for the model. Without one, control names have to do.
    fn see(&mut self, turn: u64, bring: bool) -> Result<Option<String>> {
        self.sight = None;
        if !self.eyes {
            return Ok(None);
        }
        let Ok(place) = self.here().cloned() else {
            return Ok(None);
        };
        let mut found = look::look(&self.client, &place);
        let hidden = found.as_ref().map_or(true, |s| s.shown() < 0.6);
        if hidden && bring && !self.policy.together && !place.in_front() {
            match self.free_hands(turn) {
                Ok(()) => {
                    if activate(&self.client, &place).is_ok() {
                        self.pause(turn, 200)?;
                        found = look::look(&self.client, &place);
                    }
                }
                Err("takeover") => {}
                Err(reason) => return Err(reason),
            }
        }
        let Ok(mut sight) = found else {
            return Ok(None);
        };
        let size = sight.size();
        sight.grid = self.brain.as_ref().map_or(size, |b| b.grid(size));
        let picture = sight.picture()?;
        self.sight = Some(sight);
        Ok(Some(picture))
    }
    fn screenshot(&self) -> Value {
        self.sight
            .as_ref()
            .map_or(Value::Null, |s| json!({"width":s.grid.0,"height":s.grid.1}))
    }
    fn middle(item: &Item) -> Option<POINT> {
        // SAFETY: reads a rectangle for the pointer on screen.
        let b = unsafe { item.element.CurrentBoundingRectangle() }.ok()?;
        (b.right > b.left).then(|| POINT {
            x: b.left.midpoint(b.right),
            y: b.top.midpoint(b.bottom),
        })
    }
    fn mark(&self, item: &Item) {
        if let Some(at) = Self::middle(item) {
            crate::indicator::mark(at);
        }
    }
    fn clicked(&self, item: &Item) {
        match Self::middle(item) {
            Some(at) => crate::indicator::click(at),
            // It went away with the click, for example with its dialog.
            None => crate::indicator::set(false),
        }
    }
    /// Waits until the window reacted and stands still again. A page that keeps moving is
    /// not waited for longer than this.
    fn settle(&self, turn: u64) -> Result<()> {
        let start = Instant::now();
        let at = |ms| start.elapsed() >= Duration::from_millis(ms);
        let glance = || {
            frontmost()
                .and_then(|p| look::glance(&p))
                .unwrap_or_default()
        };
        let mut last = glance();
        let mut moved: Option<Instant> = None;
        loop {
            self.pause(turn, 50)?;
            let now = glance();
            if stirred(&last, &now) {
                moved = Some(Instant::now());
            }
            last = now;
            let still = moved.is_some_and(|m| m.elapsed() >= Duration::from_millis(160));
            if still || moved.is_none() && at(300) || at(1400) {
                return Ok(());
            }
        }
    }

    /// Follow the window that comes forward after starting something.
    pub(super) fn arrive(
        &mut self,
        turn: u64,
        before: HWND,
        patience: Duration,
        accept: impl Fn(&Place) -> bool,
    ) -> Result<bool> {
        let start = Instant::now();
        let mut seen = null_window();
        let mut since = Instant::now();
        while start.elapsed() < patience {
            self.session.current(turn)?;
            // SAFETY: only compared and described.
            let front = unsafe { GetForegroundWindow() };
            if front != seen {
                seen = front;
                since = Instant::now();
            } else if since.elapsed() > Duration::from_millis(220)
                && (front != before || start.elapsed() > Duration::from_millis(2500))
                && let Ok(place) = Place::of(front)
                && accept(&place)
            {
                self.attach(place)?;
                return Ok(true);
            }
            thread::sleep(Duration::from_millis(25));
        }
        Ok(false)
    }
    fn opening(&mut self, turn: u64, name: &str) -> Result<Value> {
        let pick = |list: Vec<(String, String)>| {
            let i = spoken::matching(name, list.iter().map(|p| p.0.as_str()))?;
            Ok(list[i].clone())
        };
        // A program wins over a desktop shortcut or folder with the same name.
        let found = match pick(programs()?) {
            Err("notfound") => match pick(icons()?) {
                Err("notfound") => pick(folders()),
                other => other,
            },
            other => other,
        };
        match found {
            Ok((label, id)) => self.launching(turn, Intent::Open(label.clone()), &label, id),
            Err("notfound") => {
                let address = spoken::site(name).ok_or("notfound")?;
                let (gate, risk) = self.rate(&Intent::Open(address.clone()), &address);
                let what = json!({"action":"open","label":address});
                self.consent(turn, gate, risk, what.clone())?;
                // SAFETY: only compared later.
                let before = unsafe { GetForegroundWindow() };
                webbrowser::open(&address).map_err(|_| "browser")?;
                self.arrive(turn, before, Duration::from_secs(8), |p| {
                    spoken::browser(&p.app)
                })?;
                Ok(what)
            }
            Err(reason) => Err(reason),
        }
    }
    fn icon(&mut self, turn: u64, name: &str) -> Result<Value> {
        let list = icons()?;
        let i = spoken::matching(name, list.iter().map(|p| p.0.as_str()))?;
        let (label, id) = list[i].clone();
        self.launching(turn, Intent::Desktop(label.clone()), &label, id)
    }
    fn launching(&mut self, turn: u64, intent: Intent, label: &str, id: String) -> Result<Value> {
        // Explorer may hide the extension, so the real file name is rated as well.
        let file = id.rsplit('\\').next().unwrap_or("");
        let rated = if id.starts_with("shell:") {
            label.to_owned()
        } else {
            format!("{label} {file}")
        };
        let (gate, risk) = self.rate(&intent, &rated);
        let what = json!({"action":"open","label":label});
        self.consent(turn, gate, risk, what.clone())?;
        // SAFETY: only compared later.
        let before = unsafe { GetForegroundWindow() };
        launch(id)?;
        self.arrive(turn, before, Duration::from_secs(8), |_| true)?;
        Ok(what)
    }

    fn act(&mut self, turn: u64, intent: Intent, chosen: Option<Item>) -> Result<Value> {
        match intent {
            Intent::Stop | Intent::Cancel => Err("cancelled"),
            Intent::Scroll(lines) => {
                let place = self.here()?;
                let (gate, risk) = self.rate(&intent, "");
                let what = json!({"action":if lines>0{"down"}else{"up"},"app":place.app});
                self.consent(turn, gate, risk, what.clone())?;
                self.free_hands(turn)?;
                scroll(place, lines)?;
                Ok(what)
            }
            Intent::Key(key) => {
                let place = self.here()?;
                let (gate, risk) = if key == Key::Enter {
                    self.enter(place)
                } else {
                    self.rate(&intent, "")
                };
                let what = json!({"action":key.name(),"app":place.app});
                self.consent(turn, gate, risk, what.clone())?;
                self.with_focus(turn, |place| {
                    focused(&self.client, place)?;
                    inject(&chord(key))
                })?;
                Ok(what)
            }
            // With the desktop in front, its icons are the only thing to press.
            Intent::Press(name)
                if chosen.is_none() && self.place.is_none() && self.blocked == "desktop" =>
            {
                self.icon(turn, &name)
            }
            Intent::Desktop(name) => self.icon(turn, &name),
            Intent::Task(goal) => self.task(turn, &goal, None),
            Intent::Show(name) => self.show(turn, &name, chosen),
            Intent::Search(text) => self.searching(turn, &text, chosen),
            Intent::Explain { name, english } => self.explain(turn, name, english),
            Intent::Press(name) => self.pressing(turn, &name, chosen),
            Intent::Point(point) => self.pointing(turn, &point),
            Intent::Combo(combo) => self.keying(turn, &combo),
            Intent::Type { text, field } => self.typing(turn, &text, field.as_deref(), chosen),
            Intent::Open(name) => self.opening(turn, &name),
            Intent::Switch(name) => {
                let place = find_window(&name)?;
                self.go_to(turn, place)
            }
            Intent::Research(topic) => self.research(turn, &topic),
            Intent::TakeBack => self.take_back(turn),
            Intent::Note => self.save_note(),
        }
    }
    /// The name of the control at a place on the screen. Fields are left out, because their
    /// names or contents may be private.
    fn named_at(&self, at: POINT) -> Result<Option<String>> {
        // SAFETY: same apartment. The password flag is checked before a name is read.
        unsafe {
            let point = windows::Win32::Foundation::POINT { x: at.x, y: at.y };
            let Ok(mut element) = self.client.ElementFromPoint(point) else {
                return Ok(None);
            };
            let walker = uia(self.client.ControlViewWalker())?;
            for _ in 0..3 {
                if protected(&element)? {
                    return Err("protected");
                }
                let role = uia(element.CurrentControlType())?;
                if kind(role) == Some("edit")
                    || [UIA_WindowControlTypeId, UIA_PaneControlTypeId].contains(&role)
                {
                    break;
                }
                for text in [element.CurrentName(), element.CurrentHelpText()] {
                    let text = clean(&text.unwrap_or_default().to_string(), 60);
                    if text.chars().any(char::is_alphabetic) {
                        return Ok(Some(text));
                    }
                }
                match walker.GetParentElement(&element) {
                    Ok(parent) => element = parent,
                    Err(_) => break,
                }
            }
        }
        Ok(None)
    }
    /// The control under the pointer and its window. The name is missing for many icons in
    /// editing programs and games.
    fn pointed(&self) -> Result<(Option<String>, Place, POINT)> {
        let at = cursor()?;
        let place = Place::of(root(at)?).map_err(|reason| match reason {
            "self" | "desktop" => "pointat",
            other => other,
        })?;
        Ok((self.named_at(at)?, place, at))
    }
    /// Asks the model what the icon under the pointer is.
    fn recognise(&self, turn: u64, place: &Place, at: POINT) -> Result<String> {
        let brain = self.brain.as_ref().filter(|_| self.eyes).ok_or("noname")?;
        let picture = look::look(&self.client, place)
            .and_then(|s| s.around((at.x, at.y)))
            .map_err(|_| "noname")?;
        (self.progress)(json!({"state":"thinking"}))?;
        let answer = brain.name_icon(&place.app, &picture, &|| self.session.current(turn))?;
        let name = clean(answer["name"].as_str().unwrap_or(""), 60);
        if name.is_empty() {
            return Err("noname");
        }
        Ok(name)
    }
    /// Looks the feature up on the web, closes the tab again and returns to the app.
    fn explain(&mut self, turn: u64, name: Option<String>, english: bool) -> Result<Value> {
        let (label, origin) = match name {
            Some(name) => (name, self.here()?.clone()),
            None => {
                let (name, place, at) = self.pointed()?;
                let name = match name {
                    Some(name) => name,
                    None => self.recognise(turn, &place, at)?,
                };
                (name, place)
            }
        };
        let app = origin.app.trim_end_matches(".exe").trim_end_matches(".EXE");
        // Only the program and the control name are searched, never the window title.
        let topic = if english {
            format!("{app} \"{label}\" what does it do")
        } else {
            format!("{app} \"{label}\" ne işe yarar")
        };
        let what = json!({"action":"explain","label":label});
        let visited = self.look_up(turn, &topic, what.clone())?;
        if !visited.is_empty() {
            self.close_visited(turn, &visited)?;
            self.free_hands(turn)?;
            // The person may have closed the app meanwhile. The answer is there already.
            if activate(&self.client, &origin).is_ok() {
                self.attach(origin)?;
            }
        }
        Ok(what)
    }
    fn go_to(&mut self, turn: u64, place: Place) -> Result<Value> {
        place.alive()?;
        let what = json!({"action":"switch","label":title(place.window())});
        let (gate, risk) = self.rate(&Intent::Switch(String::new()), "");
        self.consent(turn, gate, risk, what.clone())?;
        self.free_hands(turn)?;
        activate(&self.client, &place)?;
        self.attach(place)?;
        Ok(what)
    }
    /// Act and remember enough to reverse it once.
    fn perform(&mut self, turn: u64, intent: Intent, chosen: Option<Item>) -> Result<Value> {
        self.follow()?;
        self.perform_here(turn, intent, chosen)
    }
    fn perform_here(&mut self, turn: u64, intent: Intent, chosen: Option<Item>) -> Result<Value> {
        let before = self.place.clone();
        // Without a result the pointer must not stay at a target.
        let what = self
            .act(turn, intent.clone(), chosen)
            .inspect_err(|_| crate::indicator::set(false))?;
        self.done = match intent {
            Intent::TakeBack | Intent::Note | Intent::Task(_) | Intent::Show(_) => None,
            intent => Some(Done {
                intent,
                kind: what["kind"].as_str().unwrap_or("").to_owned(),
                label: what["label"].as_str().unwrap_or("").to_owned(),
                before,
                after: self.place.clone(),
            }),
        };
        Ok(what)
    }
    fn take_back(&mut self, turn: u64) -> Result<Value> {
        let undo = Intent::Key(Key::Undo);
        // In another window than before, only its own undo makes sense.
        let Some(done) = self.done.take().filter(|d| d.after == self.place) else {
            return self.act(turn, undo, None);
        };
        let app = done.before.as_ref().map_or("", |p| p.app.as_str());
        match spoken::take_back(&done.intent, &done.kind, &done.label, app) {
            Reverse::Act(intent) => self.act(turn, intent, None),
            Reverse::Window => {
                let place = done.before.filter(|b| Some(b) != done.after.as_ref());
                self.go_to(turn, place.ok_or("noundo")?)
            }
            Reverse::Nothing => Err("noundo"),
        }
    }
    pub(super) fn save_note(&self) -> Result<Value> {
        let (topic, text, sources) = self.answer.as_ref().ok_or("noanswer")?;
        let folder = self.folder.as_ref().ok_or("note")?;
        let name = notes::save(folder, &today(), topic, text, sources)?;
        Ok(json!({"action":"note","label":name}))
    }

    /// Rings the control for a few seconds. Nothing is pressed.
    fn show(&self, turn: u64, name: &str, chosen: Option<Item>) -> Result<Value> {
        let item = match chosen {
            Some(item) => item,
            None => {
                let mut items = controls(&self.client, self.here()?, 600)?;
                let i = spoken::matching(name, items.iter().map(|i| i.label.as_str()))?;
                items.swap_remove(i)
            }
        };
        self.mark(&item);
        let shown = self.pause(turn, 4000);
        crate::indicator::set(false);
        shown?;
        Ok(json!({"action":"show","label":item.label}))
    }
    /// Look, choose one step, do it with its own consent, look again. The person can keep
    /// talking to change course. `first` is a step the model already chose.
    fn task(
        &mut self,
        turn: u64,
        goal: &str,
        first: Option<(Intent, Option<Item>)>,
    ) -> Result<Value> {
        self.session.working(true)?;
        let result = self.work(turn, goal, first);
        self.composed = false;
        crate::indicator::set(false);
        self.session.working(false)?;
        result?;
        Ok(json!({"action":"task","label":goal}))
    }
    fn plan(&self, turn: u64, data: Value, image: Option<&str>) -> Result<Value> {
        #[cfg(test)]
        if let Some(step) = self.script.borrow_mut().pop_front() {
            return Ok(step);
        }
        let brain = self.brain.as_ref().ok_or("nomodel")?;
        let start = Instant::now();
        let answer = brain.plan_step(data, image, &|| self.session.current(turn));
        self.count(|t| t.model += start.elapsed().as_millis() as u64);
        answer
    }
    /// One planned step. An error ends the task, everything else is in the trail.
    /// False means that the steps planned after this one no longer fit.
    fn carry(
        &mut self,
        turn: u64,
        (intent, chosen, own): (Intent, Option<Item>, bool),
        trail: &mut Trail,
    ) -> Result<bool> {
        self.composed = own;
        let label = chosen.as_ref().map_or(String::new(), |c| c.label.clone());
        let (what, patience) = match &intent {
            // Pressing the same arrow a few times is normal, forever is not.
            Intent::Point(p) => (format!("{} {}", p.touch.name(), p.label), 6),
            Intent::Combo(c) => (format!("key {}", c.name()), 12),
            _ => (format!("{intent:?} {label}"), 3),
        };
        // The same step again and again means the plan does not work.
        trail.repeats = if trail.done.last() == Some(&what) {
            trail.repeats + 1
        } else {
            0
        };
        if trail.repeats >= patience {
            return Err("stuck");
        }
        match self.perform_here(turn, intent, chosen) {
            Ok(event) => {
                self.finished(event)?;
                trail.last = "done".into();
                trail.done.push(what);
                Ok(true)
            }
            // Moving the mouse during a countdown hands control back completely.
            Err(reason @ ("stopped" | "cancelled" | "takeover" | "expired")) => Err(reason),
            Err("steered") => {
                trail.last = "the user spoke before this step ran".into();
                Ok(false)
            }
            Err(reason) => {
                trail.last = format!("{what} failed: {reason}");
                trail.done.push(what);
                Ok(false)
            }
        }
    }
    fn work(&mut self, turn: u64, goal: &str, first: Option<(Intent, Option<Item>)>) -> Result<()> {
        // Work by picture takes more and smaller steps.
        let limit = if self.eyes { 60 } else { 30 };
        let start = Instant::now();
        let mut said: Vec<String> = Vec::new();
        let mut trail = Trail {
            done: Vec::new(),
            last: String::from("nothing yet"),
            repeats: 0,
        };
        let mut mistakes = 0;
        if let Some((intent, item)) = first {
            (self.progress)(json!({"state":"task","title":goal,"step":1,"limit":limit}))?;
            self.carry(turn, (intent, item, false), &mut trail)?;
            self.settle(turn)?;
        }
        for step in 1 + trail.done.len()..=limit {
            self.session.current(turn)?;
            if start.elapsed() > Duration::from_secs(15 * 60) {
                return Err("tasklimit");
            }
            for words in self.session.advice()? {
                // A clear command during a task is done right away, then the plan goes on.
                if let Some(intent) = spoken::interpret(&words)
                    && !matches!(intent, Intent::Task(_) | Intent::Research(_))
                {
                    self.composed = false;
                    self.sight = None;
                    trail.last = match self.perform(turn, intent, None) {
                        Ok(what) => {
                            self.finished(what)?;
                            format!("the user had this done: {words}")
                        }
                        Err(reason @ ("stopped" | "cancelled")) => return Err(reason),
                        Err(reason) => format!("{words}: {reason}"),
                    };
                }
                said.push(words);
                let old = said.len().saturating_sub(8);
                said.drain(..old);
            }
            (self.progress)(json!({"state":"task","title":goal,"step":step,"limit":limit}))?;
            let looking = Instant::now();
            self.follow()?;
            let (app, name, items) = match self.here() {
                Ok(place) => (
                    place.app.clone(),
                    title(place.window()),
                    controls(&self.client, place, 80).unwrap_or_default(),
                ),
                Err(_) => Default::default(),
            };
            let scene = describe(&items);
            let image = self.see(turn, true)?;
            self.count(|t| t.look += looking.elapsed().as_millis() as u64);
            let data = json!({"goal":goal,"what_user_said_since":said,"steps_done":trail.done,"last_result":trail.last,"app":app,"window":name,"controls":scene,"screenshot":self.screenshot(),"steps_left":limit-step});
            let words = format!("{goal} {}", said.join(" "));
            let answer = self.plan(turn, data, image.as_deref()).and_then(|raw| {
                let next = spoken::step(&raw, &words, &scene, self.sight.as_ref())?;
                Ok((next, spoken::ahead(&raw, &words, &scene)))
            });
            let (next, ahead) = match answer {
                Ok(found) => found,
                Err(reason @ ("invalid" | "notfound" | "unknown" | "incomplete" | "covered"))
                    if mistakes < 3 =>
                {
                    mistakes += 1;
                    trail.last = spoken::hint(reason, self.sight.is_some());
                    continue;
                }
                Err(reason) => return Err(reason),
            };
            let first = match next {
                Move::Finish(text) => {
                    if !text.is_empty() {
                        self.answer = Some((goal.to_owned(), text.clone(), Vec::new()));
                        (self.progress)(json!({"state":"reply","text":text}))?;
                    }
                    return Ok(());
                }
                Move::Note(text) => {
                    self.answer = Some((goal.to_owned(), text.clone(), Vec::new()));
                    (self.progress)(json!({"state":"note","text":text}))?;
                    trail.last = "the note is on the screen".into();
                    trail.done.push(format!("note: {text}"));
                    continue;
                }
                Move::Ask(text) => {
                    (self.progress)(json!({"state":"reply","text":text}))?;
                    let answer = self.wait_for_advice(turn)?;
                    trail.last = format!("you asked: {text}. The user answered: {answer}");
                    said.push(answer);
                    continue;
                }
                Move::Wait => {
                    self.pause(turn, 1500)?;
                    trail.last = "waited".into();
                    continue;
                }
                Move::Act(intent, i, own) => (intent, i.map(|i| items[i].clone()), own),
            };
            // SAFETY: only compared, to notice a new dialog or page window.
            let front = || unsafe { GetForegroundWindow() } as usize;
            let before = (front(), name);
            let mut going = self.carry(turn, first, &mut trail)?;
            for (intent, i, own) in ahead {
                self.pause(turn, 40)?;
                // Each step checks its control again. A new window or title ends the row.
                let same = self
                    .here()
                    .is_ok_and(|p| (front(), title(p.window())) == before);
                if !going || !same || self.session.waiting() {
                    break;
                }
                going = self.carry(turn, (intent, Some(items[i].clone()), own), &mut trail)?;
            }
            self.settle(turn)?;
        }
        Err("tasklimit")
    }
    fn wait_for_advice(&self, turn: u64) -> Result<String> {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(90) {
            self.session.current(turn)?;
            let words = self.session.advice()?;
            if !words.is_empty() {
                return Ok(words.join(" "));
            }
            thread::sleep(Duration::from_millis(50));
        }
        Err("noanswerback")
    }

    /// Steps run in order, each with the consent it needs on its own. The first problem
    /// ends the rest.
    fn run_routine(&mut self, turn: u64, routine: &Routine) -> Result<Value> {
        let limit = routine.steps.len();
        for (i, step) in routine.steps.iter().enumerate() {
            let step = step.clone();
            (self.progress)(
                json!({"state":"routine","title":routine.name,"step":i+1,"limit":limit}),
            )?;
            // Background talk must not end the routine. Research clears this flag.
            self.session.reading(true)?;
            let start = Instant::now();
            let what = loop {
                match self.perform(turn, step.clone(), None) {
                    // The window or page may still be loading.
                    Err("notfound" | "nofield" | "changed" | "covered")
                        if i > 0 && start.elapsed() < Duration::from_secs(6) =>
                    {
                        self.pause(turn, 400)?;
                    }
                    other => break other?,
                }
            };
            self.finished(what)?;
            self.settle(turn)?;
        }
        Ok(json!({"action":"routine","label":routine.name}))
    }
    fn pause(&self, turn: u64, ms: u64) -> Result<()> {
        let end = Instant::now() + Duration::from_millis(ms);
        while Instant::now() < end {
            self.session.current(turn)?;
            thread::sleep(Duration::from_millis(20));
        }
        Ok(())
    }

    /// Rules first. The model only sees sentences the rules do not know.
    fn sentence(&mut self, turn: u64, heard: &str) -> Result<Option<Value>> {
        self.sight = None;
        if let Some(found) = spoken::routine(heard, &self.routines) {
            let routine = self.routines[found?].clone();
            let result = self.run_routine(turn, &routine);
            self.session.reading(false)?;
            return result.map(Some);
        }
        if let Some(intent) = spoken::interpret(heard) {
            // "Show me the books of ..." reads like "show me Save", so with a model the
            // model decides. The rules may also misread a name, so nothing found is no end.
            let known = self.brain.is_some();
            let vague = matches!(intent, Intent::Show(_)) && spoken::may_ask_to_see(heard);
            if !(known && vague) {
                match self.perform(turn, intent, None) {
                    Err(reason) if known && lost(reason) => {}
                    other => return other.map(Some),
                }
            }
        }
        let Some(brain) = self.brain.clone() else {
            return Err("unknown");
        };
        (self.progress)(json!({"state":"thinking"}))?;
        let looking = Instant::now();
        self.follow()?;
        let (app, mut items) = match self.here() {
            Ok(place) => (
                place.app.clone(),
                controls(&self.client, place, 60).unwrap_or_default(),
            ),
            Err(_) => (String::new(), Vec::new()),
        };
        let scene = describe(&items);
        let image = self.see(turn, false)?;
        self.count(|t| t.look += looking.elapsed().as_millis() as u64);
        let data = json!({"sentence":heard,"earlier":self.talk,"app":app,"controls":scene,"screenshot":self.screenshot()});
        let ask = |data: Value| {
            let start = Instant::now();
            let answer = brain.understand(data, image.as_deref(), &|| self.session.current(turn));
            self.count(|t| t.model += start.elapsed().as_millis() as u64);
            let answer = answer?;
            self.session.current(turn)?;
            let choice = spoken::choice(&answer, heard, &scene, self.sight.as_ref())?;
            Ok((choice, answer["more"] == true))
        };
        let mut found = ask(data.clone());
        // One more try, now knowing what was wrong. Nothing has happened yet.
        if let Err(reason @ ("invalid" | "notfound" | "covered")) = found {
            let mut data = data;
            data["problem"] = json!(format!(
                "{} If something has to be opened first, use task.",
                spoken::hint(reason, self.sight.is_some())
            ));
            found = ask(data);
        }
        // The task loop can look again and take another way.
        if matches!(found, Err("invalid" | "notfound" | "covered" | "unsaid")) {
            found = Ok((Choice::Act(Intent::Task(heard.to_owned()), None), false));
        }
        let (choice, more) = found?;
        match choice {
            Choice::Say(text) => {
                self.talk.push(format!("User: {heard}"));
                self.talk.push(format!("Assistant: {text}"));
                let old = self.talk.len().saturating_sub(6);
                self.talk.drain(..old);
                (self.progress)(json!({"state":"reply","text":text}))?;
                self.answer = Some((heard.to_owned(), text, Vec::new()));
                Ok(None)
            }
            Choice::Act(intent, i) => {
                let item = i.map(|i| items.swap_remove(i));
                let whole = matches!(
                    intent,
                    Intent::Task(_) | Intent::Research(_) | Intent::Explain { .. }
                );
                // The first of several steps is known, so the task starts with it.
                if more && !whole && !matches!(intent, Intent::Show(_)) {
                    return self.task(turn, heard, Some((intent, item))).map(Some);
                }
                // The chosen control belongs to the window that was described.
                match self.perform_here(turn, intent, item) {
                    Err(reason) if !whole && lost(reason) => self
                        .perform(turn, Intent::Task(heard.to_owned()), None)
                        .map(Some),
                    other => other.map(Some),
                }
            }
        }
    }
}
/// The target was not there or not clear. Nothing happened, so another way may be tried.
fn lost(reason: &str) -> bool {
    [
        "notfound",
        "ambiguous",
        "nofield",
        "whichfield",
        "changed",
        "covered",
    ]
    .contains(&reason)
}
fn null_window() -> HWND {
    std::ptr::null_mut()
}

pub(in crate::control) fn converse(
    session: &Session,
    setup: Setup,
    memory: &Mutex<Option<Place>>,
    progress: &Channel<Value>,
) -> Result<()> {
    let apartment = Apartment::open()?;
    let client = apartment.client()?;
    // SAFETY: larger windows and web pages answer more slowly than a single control.
    uia(unsafe { client.SetTransactionTimeout(4000) })?;
    let send = |event: Value| progress.send(event).map_err(|_| "stopped");
    let place = match setup.start {
        // The first command looks for the window itself.
        Start::Front if setup.policy.everywhere => None,
        Start::Front => Some(frontmost()?),
        Start::Resume(Some(place)) => {
            place.alive()?;
            Some(place)
        }
        Start::Pick | Start::Resume(None) => {
            send(json!({"state":"picking"}))?;
            let start = Instant::now();
            while start.elapsed() < PICK {
                session.current(0)?;
                thread::sleep(Duration::from_millis(15));
            }
            Some(Place::of(root(cursor()?)?)?)
        }
    };
    let mut worker = Worker {
        client,
        session,
        policy: &setup.policy,
        eyes: false,
        sight: None,
        brain: setup.brain,
        place: None,
        progress: &send,
        talk: Vec::new(),
        routines: setup.routines,
        folder: setup.folder,
        answer: None,
        done: None,
        blocked: "closed",
        composed: false,
        spent: std::cell::Cell::default(),
        #[cfg(test)]
        script: std::cell::RefCell::default(),
    };
    match place {
        Some(place) => worker.attach(place)?,
        None => send(json!({"state":"window","app":"","title":""}))?,
    }
    let able = worker.brain.as_ref().is_some_and(Brain::sees);
    worker.eyes = able && setup.policy.look;
    send(json!({"state":"sight","able":able,"on":worker.eyes}))?;
    serve(&mut worker, memory)
}
fn serve(worker: &mut Worker<'_>, memory: &Mutex<Option<Place>>) -> Result<()> {
    loop {
        if worker.place.is_some()
            && let Ok(mut last) = memory.lock()
        {
            last.clone_from(&worker.place);
        }
        let Some(heard) = worker.session.next(Duration::from_secs(1)) else {
            return Ok(());
        };
        let Some((text, turn)) = heard else { continue };
        worker.spent.take();
        match worker.sentence(turn, &text) {
            Ok(Some(what)) => worker.finished(what)?,
            Ok(None) => {}
            Err("stopped") => return Ok(()),
            // The next sentence is already waiting.
            Err("replaced") => {}
            Err(reason) => (worker.progress)(json!({"state":"failed","reason":reason}))?,
        }
    }
}

#[cfg(test)]
pub(super) fn test_worker<'a>(
    client: IUIAutomation2,
    session: &'a Session,
    policy: &'a Policy,
    progress: &'a dyn Fn(Value) -> Result<()>,
) -> Worker<'a> {
    Worker {
        client,
        session,
        policy,
        eyes: false,
        sight: None,
        brain: None,
        place: None,
        progress,
        talk: Vec::new(),
        routines: spoken::routines(&json!([
            {"name":"Deneme rutini","steps":["Elif yaz","Nosedive test button'a bas"]}
        ])),
        folder: Some(std::env::temp_dir()),
        answer: None,
        done: None,
        blocked: "closed",
        composed: false,
        spent: std::cell::Cell::default(),
        #[cfg(test)]
        script: std::cell::RefCell::default(),
    }
}
#[cfg(test)]
pub(super) fn test_turn(worker: &mut Worker<'_>) {
    let (text, turn) = worker.session.next(Duration::ZERO).unwrap().unwrap();
    let event = match worker.sentence(turn, &text) {
        Ok(Some(mut what)) => {
            what["state"] = json!("done");
            what
        }
        Ok(None) => return,
        Err(reason) => json!({"state":"failed","reason":reason}),
    };
    (worker.progress)(event).unwrap();
}
#[cfg(test)]
pub(super) fn test_programs() -> Result<Vec<String>> {
    Ok(programs()?.into_iter().map(|p| p.0).collect())
}
/// Reads the page that `installed_programs_and_a_browser_page` opened and follows its link.
#[cfg(test)]
pub(super) fn test_reading(client: IUIAutomation2) {
    let find = || {
        windows_in_order()
            .into_iter()
            .find(|&h| title(h).contains("Nosedive page"))
    };
    let start = Instant::now();
    let hwnd = loop {
        if let Some(hwnd) = find() {
            break hwnd;
        }
        assert!(
            start.elapsed() < Duration::from_secs(25),
            "no browser window"
        );
        thread::sleep(Duration::from_millis(200));
    };
    let session = Session::default();
    session.say("test", false, true).unwrap();
    let turn = session.next(Duration::ZERO).unwrap().unwrap().1;
    let policy = Policy::default();
    let quiet = |_| Ok(());
    let mut worker = test_worker(client, &session, &policy, &quiet);
    let pid = owner(hwnd).unwrap();
    worker.place = Some(Place {
        hwnd: hwnd as usize,
        pid,
        app: app_name(pid).unwrap(),
    });
    let place = worker.here().unwrap();
    assert!(spoken::browser(&place.app));
    let start = Instant::now();
    let yes = loop {
        let items = controls(&worker.client, place, 600).unwrap();
        if let Some(item) = items.into_iter().find(|i| i.label == "Evet") {
            break item;
        }
        assert!(start.elapsed() < Duration::from_secs(15), "no page button");
        thread::sleep(Duration::from_millis(200));
    };
    // Where the time of one step goes, apart from the model.
    let time = |what: &str, work: &dyn Fn() -> bool| {
        let start = Instant::now();
        let fine = work();
        eprintln!("{what}: {:?} {fine}", start.elapsed());
    };
    for _ in 0..2 {
        time("80 controls of a page", &|| {
            controls(&worker.client, place, 80).is_ok()
        });
        time("picture of the window", &|| {
            look::look(&worker.client, place).is_ok_and(|s| s.picture().is_ok())
        });
        time("place for a note", &|| {
            look::calm(place, (340, 140), Vec::new()).is_some()
        });
    }
    let around = worker.question(place, Some(&yes.element));
    assert!(around.contains("silmek istiyor musun"), "{around}");
    super::research::test_follow(&worker, turn);
}
/// Starts one accessory from the Start menu list and closes its window again.
#[cfg(test)]
pub(super) fn test_launch() {
    let list = programs().unwrap();
    let (name, id) = ["Notepad", "Paint", "Character Map", "WordPad"]
        .iter()
        .find_map(|n| list.iter().find(|p| p.0 == *n))
        .expect("a Windows accessory");
    eprintln!("Opening {name}");
    let before = windows_in_order();
    launch(id.clone()).unwrap();
    let start = Instant::now();
    let opened = loop {
        let fresh = windows_in_order()
            .into_iter()
            .find(|h| !before.contains(h) && title(*h).contains(name.as_str()));
        if let Some(hwnd) = fresh {
            break hwnd;
        }
        assert!(start.elapsed() < Duration::from_secs(20), "no window");
        thread::sleep(Duration::from_millis(100));
    };
    // The same lookup that "switch to" uses, before its test-only ownership check.
    let names = [title(opened)];
    assert_eq!(
        spoken::matching(name, names.iter().map(String::as_str)),
        Ok(0)
    );
    // SAFETY: asks the window this test opened to close.
    unsafe { PostMessageW(opened, WM_CLOSE, 0, 0) };
}
/// What "what does this button do" would look up right now.
#[cfg(test)]
pub(super) fn test_pointed(client: IUIAutomation2) -> Result<String> {
    let session = Session::default();
    let policy = Policy::default();
    let quiet = |_| Ok(());
    test_worker(client, &session, &policy, &quiet)
        .pointed()
        .and_then(|found| found.0.ok_or("noname"))
}
#[cfg(test)]
pub(super) fn test_icons() -> Result<Vec<(String, String)>> {
    icons()
}
/// The planner's answers for `live` in the native tests.
#[cfg(test)]
pub(super) fn test_script(worker: &mut Worker<'_>, steps: Vec<Value>, eyes: bool) {
    worker.eyes = eyes;
    worker.script.replace(steps.into());
}
