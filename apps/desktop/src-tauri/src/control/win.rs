//! Windows UI Automation backend. COM references never leave the worker apartment.
use super::workflow::{Escape, Operation, PICK, Request, Result};
use crate::brain::Brain;
use serde_json::{Value, json};
use std::{
    sync::Arc,
    thread,
    time::{Duration, Instant},
};
use tauri::ipc::Channel;
use windows::{
    Win32::{
        Foundation::{POINT as UiaPoint, RECT},
        System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
            CoUninitialize,
        },
        UI::Accessibility::*,
    },
    core::BSTR,
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HWND, POINT},
    System::Threading::{
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
    },
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

fn uia<T>(result: windows::core::Result<T>) -> Result<T> {
    result.map_err(|_| "unavailable")
}

struct Apartment;
impl Apartment {
    fn open() -> Result<Self> {
        // SAFETY: only called on the dedicated worker, never on the GUI thread.
        uia(unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.ok())?;
        Ok(Self)
    }
    fn client(&self) -> Result<IUIAutomation2> {
        // SAFETY: COM remains active through the lifetime of the operation.
        unsafe {
            let client: IUIAutomation2 = uia(CoCreateInstance(
                &CUIAutomation8,
                None,
                CLSCTX_INPROC_SERVER,
            ))?;
            uia(client.SetConnectionTimeout(800))?;
            uia(client.SetTransactionTimeout(800))?;
            Ok(client)
        }
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: pairs with successful CoInitializeEx on this worker.
        unsafe { CoUninitialize() }
    }
}

pub(super) fn input_stamp() -> Result<u32> {
    let mut info = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    // SAFETY: the caller supplies a sized buffer. No key or text content is inspected.
    if unsafe { GetLastInputInfo(&mut info) } == 0 {
        Err("unavailable")
    } else {
        Ok(info.dwTime)
    }
}

fn held(key: u16) -> bool {
    // SAFETY: only the emergency key and modifier/button states are sampled.
    unsafe { GetAsyncKeyState(i32::from(key)) < 0 }
}

fn cursor() -> Result<POINT> {
    let mut point = POINT::default();
    // SAFETY: valid writable POINT.
    if unsafe { GetCursorPos(&mut point) } == 0 {
        Err("unavailable")
    } else {
        Ok(point)
    }
}

fn owner(hwnd: HWND) -> Result<u32> {
    let mut pid = 0;
    // SAFETY: the OS validates the borrowed handle. No lifetime is assumed.
    if hwnd.is_null() || unsafe { GetWindowThreadProcessId(hwnd, &mut pid) } == 0 || pid == 0 {
        return Err("changed");
    }
    Ok(pid)
}
fn root(at: POINT) -> Result<HWND> {
    // SAFETY: handles are only borrowed, never destroyed.
    let hwnd = unsafe { GetAncestor(WindowFromPoint(at), GA_ROOT) };
    if hwnd.is_null() || unsafe { IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 } {
        return Err("changed");
    }
    Ok(hwnd)
}

fn app_name(pid: u32) -> Result<String> {
    let mut buf = [0u16; 1024];
    let mut size = buf.len() as u32;
    // SAFETY: query only the executable path of the selected window. Release immediately.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return Err("protected");
        }
        let ok = QueryFullProcessImageNameW(process, 0, buf.as_mut_ptr(), &mut size);
        CloseHandle(process);
        if ok == 0 {
            return Err("protected");
        }
    }
    let path = String::from_utf16_lossy(&buf[..size as usize]);
    let name = path.rsplit('\\').next().ok_or("unavailable")?;
    if name.is_empty() || name.len() > 100 || nosedive_core::command::validate(name).is_err() {
        return Err("protected");
    }
    Ok(name.to_owned())
}

#[derive(PartialEq)]
struct Identity {
    pid: u32,
    window: HWND,
    app: String,
    role: UIA_CONTROLTYPE_ID,
    bounds: RECT,
    label: String,
    automation: String,
}
struct Selection {
    at: POINT,
    identity: Identity,
    element: IUIAutomationElement,
}

fn protected(element: &IUIAutomationElement) -> Result<bool> {
    // SAFETY: no accessibility name, text or value is read before checking the password flag.
    unsafe { Ok(uia(element.CurrentIsPassword())?.as_bool()) }
}

fn permitted_role(action: &Operation, role: UIA_CONTROLTYPE_ID) -> bool {
    match action {
        Operation::Assist { .. } => false,
        Operation::Point => true,
        Operation::Click | Operation::Invoke => role == UIA_ButtonControlTypeId,
        Operation::Replace(_) => role == UIA_EditControlTypeId,
        Operation::Wheel(_) => [
            UIA_DocumentControlTypeId,
            UIA_ListControlTypeId,
            UIA_TextControlTypeId,
            UIA_GroupControlTypeId,
            UIA_PaneControlTypeId,
            UIA_ListItemControlTypeId,
            UIA_DataGridControlTypeId,
            UIA_TreeControlTypeId,
        ]
        .contains(&role),
    }
}

fn replace_pattern(el: &IUIAutomationElement) -> Result<IUIAutomationValuePattern> {
    // SAFETY: the requested COM pattern is queried by its declared interface.
    unsafe {
        let p: IUIAutomationValuePattern = uia(el.GetCurrentPatternAs(UIA_ValuePatternId))?;
        if uia(p.CurrentIsReadOnly())?.as_bool() {
            return Err("unsupported");
        }
        Ok(p)
    }
}

fn select(client: &IUIAutomation2, at: POINT, op: &Operation) -> Result<Selection> {
    let window = root(at)?;
    let pid = owner(window)?;
    // A test build can only inspect its own native fixture. Production excludes itself.
    if (pid == std::process::id()) != cfg!(test) {
        return Err("self");
    }
    let app = app_name(pid)?;
    // SAFETY: UIA references stay in the calling MTA. We never fetch the edit's value.
    unsafe {
        let element = uia(client.ElementFromPoint(UiaPoint { x: at.x, y: at.y }))?;
        if protected(&element)? {
            return Err("protected");
        }
        if !uia(element.CurrentIsEnabled())?.as_bool()
            || uia(element.CurrentIsOffscreen())?.as_bool()
        {
            return Err("unavailable");
        }
        if uia(element.CurrentProcessId())? as u32 != pid {
            return Err("changed");
        }
        let role = uia(element.CurrentControlType())?;
        if !permitted_role(op, role) {
            return Err("unsupported");
        }
        let bounds = uia(element.CurrentBoundingRectangle())?;
        if !(bounds.left..bounds.right).contains(&at.x)
            || !(bounds.top..bounds.bottom).contains(&at.y)
        {
            return Err("changed");
        }
        let automation = uia(element.CurrentAutomationId())?.to_string();
        let label = if role == UIA_ButtonControlTypeId {
            uia(element.CurrentName())?.to_string()
        } else {
            String::new()
        };
        if (role == UIA_ButtonControlTypeId && label.trim().is_empty())
            || label.chars().count() > 100
            || nosedive_core::command::validate(&label).is_err()
        {
            return Err("unsupported");
        }
        if matches!(op, Operation::Replace(_)) {
            if automation.is_empty() || nosedive_safety::sensitive(&automation) {
                return Err("protected");
            }
            replace_pattern(&element)?;
        }
        if matches!(op, Operation::Invoke) {
            uia(element.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId))?;
        }
        op.check(&label, false)?;
        Ok(Selection {
            at,
            identity: Identity {
                pid,
                window,
                app,
                role,
                bounds,
                label,
                automation,
            },
            element,
        })
    }
}

fn recheck(client: &IUIAutomation2, original: &Selection, op: &Operation) -> Result<Selection> {
    let fresh = select(client, original.at, op)?;
    // SAFETY: both references belong to the same apartment. Compare actual element identities.
    if fresh.identity != original.identity
        || !uia(unsafe { client.CompareElements(&original.element, &fresh.element) })?.as_bool()
    {
        return Err("changed");
    }
    Ok(fresh)
}

fn scaled(pos: i32, origin: i32, span: i32) -> Result<i32> {
    let distance = i64::from(pos) - i64::from(origin);
    if span <= 0 || span > 65536 || !(0..i64::from(span)).contains(&distance) {
        return Err("changed");
    }
    let point = (distance * 65536 + 32768) / i64::from(span);
    if point * i64::from(span) / 65536 != distance {
        return Err("changed");
    }
    Ok(point as i32)
}

fn mouse(flags: u32, dx: i32, dy: i32, data: i32) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx,
                dy,
                dwFlags: flags,
                mouseData: data as u32,
                ..Default::default()
            },
        },
    }
}
fn mouse_batch(p: POINT, op: &Operation) -> Result<Vec<INPUT>> {
    // SAFETY: these metrics describe the Windows virtual desktop in physical pixels.
    let (x, y) = unsafe {
        (
            scaled(
                p.x,
                GetSystemMetrics(SM_XVIRTUALSCREEN),
                GetSystemMetrics(SM_CXVIRTUALSCREEN),
            )?,
            scaled(
                p.y,
                GetSystemMetrics(SM_YVIRTUALSCREEN),
                GetSystemMetrics(SM_CYVIRTUALSCREEN),
            )?,
        )
    };
    let mut batch = vec![mouse(
        MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK,
        x,
        y,
        0,
    )];
    match op {
        Operation::Click => {
            batch.push(mouse(MOUSEEVENTF_LEFTDOWN, 0, 0, 0));
            batch.push(mouse(MOUSEEVENTF_LEFTUP, 0, 0, 0));
        }
        Operation::Wheel(amount) => {
            batch.push(mouse(MOUSEEVENTF_WHEEL, 0, 0, -120 * i32::from(*amount)))
        }
        _ => return Err("invalid"),
    }
    Ok(batch)
}

fn interaction_held() -> bool {
    [
        VK_ESCAPE, VK_LBUTTON, VK_RBUTTON, VK_MBUTTON, VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN,
        VK_RWIN,
    ]
    .into_iter()
    .any(held)
}

fn commit(request: &Request, at: POINT, identity: &Identity) -> Result<()> {
    if root(at)? != identity.window || owner(identity.window)? != identity.pid {
        return Err("changed");
    }
    if interaction_held() {
        request.cancel();
        #[cfg(test)]
        eprintln!("Input guard blocked a held modifier or mouse button");
        return Err("takeover");
    }
    request.check_input(Instant::now(), input_stamp()?, true)
}

fn apply(
    client: &IUIAutomation2,
    original: &Selection,
    op: &Operation,
    request: &Request,
) -> Result<()> {
    request.check_input(Instant::now(), input_stamp()?, false)?;
    let fresh = recheck(client, original, op)?;
    let id = &fresh.identity;
    // SAFETY: all handles are rechecked. Only one explicit, unexpired approval can reach a call.
    unsafe {
        if op.drive() {
            request.check_input(Instant::now(), input_stamp()?, false)?;
            if owner(GetForegroundWindow())? != std::process::id() {
                return Err("takeover");
            }
            if SetForegroundWindow(id.window) == 0 || GetForegroundWindow() != id.window {
                return Err("focus");
            }
            let final_target = recheck(client, &fresh, op)?;
            let focus = uia(client.GetFocusedElement())?;
            if protected(&focus)? || uia(focus.CurrentProcessId())? as u32 != id.pid {
                return Err("protected");
            }
            let batch = mouse_batch(fresh.at, op)?;
            if GetForegroundWindow() != id.window || protected(&final_target.element)? {
                return Err("changed");
            }
            commit(request, fresh.at, id)?;
            if SendInput(
                batch.len() as u32,
                batch.as_ptr(),
                size_of::<INPUT>() as i32,
            ) != batch.len() as u32
            {
                return Err("partial");
            }
            return Ok(());
        }
        match op {
            Operation::Invoke => {
                let button: IUIAutomationInvokePattern =
                    uia(fresh.element.GetCurrentPatternAs(UIA_InvokePatternId))?;
                if protected(&fresh.element)? {
                    return Err("protected");
                }
                commit(request, fresh.at, id)?;
                button.Invoke().map_err(|_| "partial")
            }
            Operation::Replace(value) => {
                let edit = replace_pattern(&fresh.element)?;
                let data = BSTR::from(value.as_str());
                if protected(&fresh.element)? {
                    return Err("protected");
                }
                commit(request, fresh.at, id)?;
                edit.SetValue(&data).map_err(|_| "partial")
            }
            _ => Err("invalid"),
        }
    }
}

fn wait_for(request: &Request, duration: Duration) -> Result<()> {
    let start = Instant::now();
    while start.elapsed() < duration {
        request.pending()?;
        thread::sleep(Duration::from_millis(10));
    }
    request.pending()
}

mod assist;
mod decision;
mod flow;
mod look;
mod research;
pub(super) use flow::{Place, Setup, Start, converse};
pub(super) use look::calm_in_front;
fn perform(
    op: Operation,
    brain: Option<&Brain>,
    request: &Request,
    progress: &Channel<Value>,
) -> Result<&'static str> {
    let begin = Instant::now();
    let apartment = Apartment::open()?;
    let client = apartment.client()?;
    wait_for(request, PICK.saturating_sub(begin.elapsed()))?;
    let at = cursor()?;
    if let Operation::Assist { model, goal } = op {
        return assist::run(
            &client,
            at,
            &goal,
            request,
            |msg| progress.send(msg).map_err(|_| "cancelled"),
            |scene| decision::next(&model, brain, &goal, scene),
        );
    }
    let target = select(&client, at, &op)?;
    request.pending()?;
    crate::indicator::mark(at);
    let id = &target.identity;
    let mut message = json!({"app":id.app,"label":id.label,"x":at.x,"y":at.y});
    if op == Operation::Point {
        message["state"] = json!("mark");
        progress.send(message).map_err(|_| "cancelled")?;
        wait_for(request, Duration::from_secs(4))?;
        return Ok("marked");
    }
    message["state"] = json!("review");
    message["token"] = json!(request.offer(Instant::now())?);
    progress.send(message).map_err(|_| "cancelled")?;
    while !request.approved(Instant::now())? {
        thread::sleep(Duration::from_millis(8))
    }
    apply(&client, &target, &op, request)?;
    Ok(if op.drive() { "input" } else { "submitted" })
}

pub(super) fn run(
    op: Operation,
    brain: Option<&Brain>,
    request: Arc<Request>,
    progress: &Channel<Value>,
) -> Result<&'static str> {
    let limit = if matches!(op, Operation::Assist { .. }) {
        180
    } else {
        24
    };
    let monitor = request.clone();
    let _guard = thread::Builder::new()
        .name("escape".into())
        .spawn(move || {
            let mut esc = Escape::default();
            let start = Instant::now();
            while monitor.pending().is_ok() {
                if esc.sample(held(VK_ESCAPE), Instant::now())
                    || start.elapsed() > Duration::from_secs(limit)
                {
                    monitor.cancel();
                    break;
                }
                thread::sleep(Duration::from_millis(8));
            }
        })
        .map_err(|_| "unavailable")?;
    let result = perform(op, brain, &request, progress);
    request.cancel();
    crate::indicator::set(false);
    result
}

#[cfg(test)]
mod native;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn virtual_display_roundtrips() {
        for width in [1280, 1920, 2560, 3840, 7680] {
            for x in -1920..width - 1920 {
                let dx = scaled(x, -1920, width).unwrap();
                assert_eq!(dx * width / 65536 - 1920, x);
            }
        }
        assert!(scaled(-1, 0, 100).is_err());
        assert!(scaled(100, 0, 100).is_err())
    }
    #[test]
    fn operations_are_role_specific() {
        assert!(!permitted_role(&Operation::Invoke, UIA_EditControlTypeId));
        assert!(!permitted_role(
            &Operation::Replace("text".into()),
            UIA_ButtonControlTypeId
        ));
        assert!(!permitted_role(&Operation::Wheel(3), UIA_EditControlTypeId));
        assert!(permitted_role(&Operation::Click, UIA_ButtonControlTypeId));
    }
}
