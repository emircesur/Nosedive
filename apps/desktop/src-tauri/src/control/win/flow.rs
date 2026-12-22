//! The worker behind live mode. It turns sentences into single actions on one window and
//! asks the session before each. Control names are read, field contents never are.
use super::*;
use crate::control::{
    session::{Countdown, Hands, Session},
    spoken::{self, Choice, Gate, Intent, Key, Policy, Risk},
};
use std::sync::Mutex;
use windows::{
    Win32::{
        Foundation::HWND as UiaWindow,
        System::Com::{COINIT_APARTMENTTHREADED, CoTaskMemFree},
        UI::Shell::*,
    },
    core::{HSTRING, w},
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
            let Some(kind) = element.CachedControlType().ok().and_then(kind) else {
                continue;
            };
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
fn describe(items: &[Item]) -> Vec<Value> {
    items
        .iter()
        .take(60)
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

/// Visible windows of other programs, front to back.
fn windows_in_order() -> Vec<HWND> {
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
                IsWindowVisible(hwnd) != 0
                    && cloaked == 0
                    && GetWindow(hwnd, GW_OWNER).is_null()
                    && GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW == 0
            }
        })
        .filter(|&hwnd| !title(hwnd).is_empty())
        .take(60)
        .collect()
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
    in_shell(|| {
        // SAFETY: shell strings are copied and released right away.
        unsafe {
            let folder: IShellItem = uia(SHGetKnownFolderItem(
                &FOLDERID_AppsFolder,
                KF_FLAG_DEFAULT,
                None,
            ))?;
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
                if let (Some(name), Some(id)) = (
                    text(&item, SIGDN_NORMALDISPLAY),
                    text(&item, SIGDN_PARENTRELATIVEPARSING),
                ) {
                    out.push((clean(&name, 100), id));
                }
            }
            Ok(out)
        }
    })
}
fn launch(id: String) -> Result<()> {
    in_shell(move || {
        let target = HSTRING::from(format!("shell:AppsFolder\\{id}"));
        // SAFETY: opens an entry that the Start menu itself listed, without arguments.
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
    pub(super) model: Option<String>,
    pub(super) place: Option<Place>,
    pub(super) progress: &'a dyn Fn(Value) -> Result<()>,
    talk: Vec<String>,
}

impl Worker<'_> {
    pub(super) fn here(&self) -> Result<&Place> {
        let place = self.place.as_ref().ok_or("closed")?;
        place.alive()?;
        Ok(place)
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
        let token = self.session.offer(turn)?;
        what["state"] = json!("pending");
        what["token"] = json!(token);
        what["risk"] = json!(if risk == Risk::High { "high" } else { "medium" });
        what["ms"] = json!(match gate {
            Gate::Countdown(time) => Some(time.as_millis() as u64),
            _ => None,
        });
        (self.progress)(what)?;
        let mut count = Countdown::new(gate, Instant::now());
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

    pub(super) fn go_back(&self, turn: u64) -> Result<()> {
        self.with_focus(turn, |place| {
            focused(&self.client, place)?;
            inject(&chord(Key::Back))
        })
    }
    fn rate(&self, intent: &Intent, label: &str) -> (Gate, Risk) {
        let app = self.place.as_ref().map_or("", |p| p.app.as_str());
        let risk = spoken::risk(intent, label, app);
        (self.policy.gate(intent, risk), risk)
    }

    fn typing(
        &self,
        turn: u64,
        text: &str,
        field: Option<&str>,
        chosen: Option<Item>,
    ) -> Result<Value> {
        let place = self.here()?;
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
        let (gate, risk) = self.rate(&intent, &item.label);
        let what = json!({"action":"type","label":item.label,"text":text,"app":place.app});
        self.consent(turn, gate, risk, what.clone())?;
        unchanged(place, &item)?;
        self.with_focus(turn, |place| {
            // SAFETY: focuses the announced field only.
            uia(unsafe { item.element.SetFocus() })?;
            let start = Instant::now();
            loop {
                let now = focused(&self.client, place)?;
                // SAFETY: both references belong to this apartment.
                if uia(unsafe { self.client.CompareElements(&now, &item.element) })?.as_bool() {
                    break;
                }
                if start.elapsed() > Duration::from_millis(400) {
                    return Err("focus");
                }
                thread::sleep(Duration::from_millis(15));
            }
            self.session.current(turn)?;
            inject(&letters(text))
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
        let (gate, risk) = self.rate(&Intent::Press(name.to_owned()), &item.label);
        let what = json!({"action":"press","label":item.label,"app":place.app});
        self.mark(&item);
        let agreed = self.consent(turn, gate, risk, what.clone());
        crate::indicator::set(false);
        agreed?;
        unchanged(place, &item)?;
        self.session.current(turn)?;
        press(&item)?;
        Ok(what)
    }
    fn mark(&self, item: &Item) {
        // SAFETY: reads a rectangle for the ring on screen.
        if let Ok(b) = unsafe { item.element.CurrentBoundingRectangle() }
            && b.right > b.left
        {
            crate::indicator::mark(POINT {
                x: b.left.midpoint(b.right),
                y: b.top.midpoint(b.bottom),
            });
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
            } else if since.elapsed() > Duration::from_millis(350)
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
        let list = programs()?;
        let i = spoken::matching(name, list.iter().map(|p| p.0.as_str()))?;
        let (label, id) = list[i].clone();
        let (gate, risk) = self.rate(&Intent::Open(label.clone()), &label);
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
                let (gate, risk) = self.rate(&intent, "");
                let what = json!({"action":key.name(),"app":place.app});
                self.consent(turn, gate, risk, what.clone())?;
                self.with_focus(turn, |place| {
                    focused(&self.client, place)?;
                    inject(&chord(key))
                })?;
                Ok(what)
            }
            Intent::Press(name) => self.pressing(turn, &name, chosen),
            Intent::Type { text, field } => self.typing(turn, &text, field.as_deref(), chosen),
            Intent::Open(name) => self.opening(turn, &name),
            Intent::Switch(name) => {
                let place = find_window(&name)?;
                let what = json!({"action":"switch","label":title(place.window())});
                let (gate, risk) = self.rate(&Intent::Switch(name), "");
                self.consent(turn, gate, risk, what.clone())?;
                self.free_hands(turn)?;
                activate(&self.client, &place)?;
                self.attach(place)?;
                Ok(what)
            }
            Intent::Research(topic) => self.research(turn, &topic),
        }
    }

    /// Rules first. The model only sees sentences the rules do not know.
    fn sentence(&mut self, turn: u64, heard: &str) -> Result<Option<Value>> {
        if let Some(intent) = spoken::interpret(heard) {
            // "Mavi yaz" may be a name the rules misread, so a failed match can still go
            // to the model below.
            let retry = matches!(
                intent,
                Intent::Press(_) | Intent::Open(_) | Intent::Switch(_)
            );
            match self.act(turn, intent, None) {
                Err("notfound") if retry && self.model.is_some() => {}
                other => return other.map(Some),
            }
        }
        let Some(model) = self.model.clone() else {
            return Err("unknown");
        };
        (self.progress)(json!({"state":"thinking"}))?;
        let (app, mut items) = match self.here() {
            Ok(place) => (
                place.app.clone(),
                controls(&self.client, place, 60).unwrap_or_default(),
            ),
            Err(_) => (String::new(), Vec::new()),
        };
        let scene = describe(&items);
        let answer = crate::ollama::understand(&model, heard, &app, &scene, &self.talk, &|| {
            self.session.current(turn)
        })?;
        self.session.current(turn)?;
        match spoken::choice(&answer, heard, &scene)? {
            Choice::Say(text) => {
                self.talk.push(format!("User: {heard}"));
                self.talk.push(format!("Assistant: {text}"));
                let old = self.talk.len().saturating_sub(6);
                self.talk.drain(..old);
                (self.progress)(json!({"state":"reply","text":text}))?;
                Ok(None)
            }
            Choice::Act(intent, i) => {
                let item = i.map(|i| items.swap_remove(i));
                self.act(turn, intent, item).map(Some)
            }
        }
    }
}
fn null_window() -> HWND {
    std::ptr::null_mut()
}

pub(in crate::control) fn converse(
    session: &Session,
    policy: &Policy,
    model: Option<String>,
    resume: Option<Place>,
    memory: &Mutex<Option<Place>>,
    progress: &Channel<Value>,
) -> Result<()> {
    let apartment = Apartment::open()?;
    let client = apartment.client()?;
    // SAFETY: larger windows and web pages answer more slowly than a single control.
    uia(unsafe { client.SetTransactionTimeout(4000) })?;
    let send = |event: Value| progress.send(event).map_err(|_| "stopped");
    let place = match resume {
        Some(place) => {
            place.alive()?;
            place
        }
        None => {
            send(json!({"state":"picking"}))?;
            let start = Instant::now();
            while start.elapsed() < PICK {
                session.current(0)?;
                thread::sleep(Duration::from_millis(15));
            }
            Place::of(root(cursor()?)?)?
        }
    };
    let mut worker = Worker {
        client,
        session,
        policy,
        model,
        place: None,
        progress: &send,
        talk: Vec::new(),
    };
    worker.attach(place)?;
    serve(&mut worker, memory)
}
fn serve(worker: &mut Worker<'_>, memory: &Mutex<Option<Place>>) -> Result<()> {
    loop {
        if let Ok(mut last) = memory.lock() {
            last.clone_from(&worker.place);
        }
        let Some(heard) = worker.session.next(Duration::from_secs(1)) else {
            return Ok(());
        };
        let Some((text, turn)) = heard else { continue };
        match worker.sentence(turn, &text) {
            Ok(Some(mut what)) => {
                what["state"] = json!("done");
                (worker.progress)(what)?;
            }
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
        model: None,
        place: None,
        progress,
        talk: Vec::new(),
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
    session.say("test").unwrap();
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
    assert!(spoken::browser(&worker.here().unwrap().app));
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
