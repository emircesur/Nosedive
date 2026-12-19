//! A disposable non-activating Win32 window. Only test-owned controls may be touched.
//! The real mouse and keyboard are never moved or injected by this test.
use super::*;
use std::{
    ptr::{null, null_mut},
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
};
use windows_sys::{
    Win32::Foundation::{LPARAM, LRESULT, WPARAM},
    core::w,
};

static CLICKS: AtomicUsize = AtomicUsize::new(0);
unsafe extern "system" fn proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if msg == WM_COMMAND && w == 103 {
        CLICKS.fetch_add(1, Ordering::SeqCst);
        // SAFETY: WM_COMMAND from the test-owned button.
        unsafe {
            SetWindowTextW(l as HWND, w!("Continue"));
        }
    }
    // SAFETY: the default procedure receives the original Win32 event parameters.
    unsafe { DefWindowProcW(hwnd, msg, w, l) }
}

struct Fixture {
    owner: HWND,
    edit: HWND,
    button: HWND,
    password: HWND,
    exit: mpsc::Sender<()>,
    handle: Option<thread::JoinHandle<()>>,
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = self.exit.send(());
        if let Some(t) = self.handle.take() {
            let _ = t.join();
        }
    }
}
fn fixture() -> Fixture {
    fixture_at(48)
}
fn fixture_at(x: i32) -> Fixture {
    CLICKS.store(0, Ordering::SeqCst);
    let (tx, rx) = mpsc::channel();
    let (exit, done) = mpsc::channel();
    // SAFETY: the thread owns the window and controls. Handles are only shared until join.
    let handle = thread::spawn(move || unsafe {
        let name = w!("NosediveLocalVerification");
        let class = WNDCLASSW {
            lpfnWndProc: Some(proc),
            lpszClassName: name,
            ..Default::default()
        };
        assert_ne!(RegisterClassW(&class), 0);
        let root = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
            name,
            w!("Nosedive test"),
            WS_POPUP | WS_BORDER,
            x,
            48,
            278,
            131,
            null_mut(),
            null_mut(),
            null_mut(),
            null(),
        );
        assert!(!root.is_null());
        let make = |class, title, top, id: usize, style| {
            CreateWindowExW(
                0,
                class,
                title,
                WS_CHILD | WS_VISIBLE | WS_BORDER | style,
                8,
                top,
                254,
                30,
                root,
                id as _,
                null_mut(),
                null(),
            )
        };
        let edit = make(w!("EDIT"), w!("empty"), 8, 101, 0);
        let password = make(w!("EDIT"), w!(""), 48, 102, ES_PASSWORD as u32);
        let button = make(w!("BUTTON"), w!("Nosedive test button"), 88, 103, 0);
        assert!(!edit.is_null() && !password.is_null() && !button.is_null());
        ShowWindow(root, SW_SHOWNOACTIVATE);
        tx.send([root, edit, button, password].map(|h| h as usize))
            .unwrap();
        let mut msg = MSG::default();
        let start = Instant::now();
        while done.try_recv() == Err(mpsc::TryRecvError::Empty)
            && start.elapsed() < Duration::from_secs(20)
        {
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            thread::sleep(Duration::from_millis(2));
        }
        DestroyWindow(root);
        UnregisterClassW(name, null_mut());
    });
    let [owner, edit, button, password] = rx
        .recv_timeout(Duration::from_secs(4))
        .unwrap()
        .map(|h| h as HWND);
    Fixture {
        owner,
        edit,
        button,
        password,
        exit,
        handle: Some(handle),
    }
}
fn center(hwnd: HWND) -> POINT {
    let mut r = windows_sys::Win32::Foundation::RECT::default();
    // SAFETY: handle belongs to the test window, buffer is valid.
    assert_ne!(unsafe { GetWindowRect(hwnd, &mut r) }, 0);
    POINT {
        x: (r.left + r.right) / 2,
        y: (r.top + r.bottom) / 2,
    }
}

fn idle_input() {
    let start = Instant::now();
    loop {
        let last = input_stamp().unwrap();
        thread::sleep(Duration::from_millis(100));
        if !interaction_held() && input_stamp().unwrap() == last {
            break;
        }
        if start.elapsed() > Duration::from_secs(2) {
            panic!(
                "Native test needs an idle pointer. Button/modifier held = {}",
                interaction_held()
            )
        }
    }
}
fn allow() -> Request {
    idle_input();
    let request = Request::default();
    let now = Instant::now();
    let key = request.offer(now).unwrap();
    request.approve(&key, now, input_stamp().unwrap()).unwrap();
    request
}

fn edit_value(ui: &Fixture) -> String {
    let mut text = [0u16; 64];
    // SAFETY: only read the known test field, never the password.
    let len = unsafe { GetWindowTextW(ui.edit, text.as_mut_ptr(), 64) };
    String::from_utf16_lossy(&text[..len as usize])
}

// On a shared desktop, unrelated input can interrupt a trial. Verify cancellation
// and an unchanged fixture before issuing a fresh test approval. Never retry
// anything that reached the provider. Production contains no retry path.
fn trial(
    ui: &Fixture,
    client: &IUIAutomation2,
    target: &Selection,
    op: &Operation,
) -> Result<Request> {
    assert_eq!(target.identity.window, ui.owner);
    assert!(!op.drive());
    let baseline = edit_value(ui);
    for _ in 0..4 {
        let ticket = allow();
        match apply(client, target, op, &ticket) {
            Ok(()) => return Ok(ticket),
            Err("takeover") => {
                eprintln!("Input interrupted the fixture. Checking that no operation ran.");
                assert!(ticket.pending().is_err());
                assert_eq!(edit_value(ui), baseline);
                assert_eq!(CLICKS.load(Ordering::SeqCst), 0);
            }
            Err(error) => return Err(error),
        }
    }
    Err("active desktop")
}

#[test]
#[ignore = "Opens a disposable Win32 test window. No global input."]
fn isolated_controls() {
    let apartment = Apartment::open().unwrap();
    let client = apartment.client().unwrap();
    let ui = fixture();
    let at = center(ui.edit);
    assert_eq!(root(at).unwrap(), ui.owner);
    let op = Operation::Replace("Türkçe alan".into());
    assert!(matches!(
        select(&client, center(ui.password), &op),
        Err("protected")
    ));
    let selected = select(&client, at, &op).unwrap();
    assert_eq!(selected.identity.window, ui.owner);
    let cancelled = allow();
    cancelled.cancel();
    assert_eq!(apply(&client, &selected, &op, &cancelled), Err("cancelled"));
    let confirm = trial(&ui, &client, &selected, &op).unwrap();
    assert!(apply(&client, &selected, &op, &confirm).is_err());
    assert_eq!(edit_value(&ui), "Türkçe alan");
    let btn = center(ui.button);
    let selected = select(&client, btn, &Operation::Invoke).unwrap();
    assert_eq!(selected.identity.window, ui.owner);
    crate::indicator::mark(btn);
    thread::sleep(Duration::from_millis(60));
    let outcome = trial(&ui, &client, &selected, &Operation::Invoke);
    crate::indicator::set(false);
    outcome.unwrap();
    for _ in 0..50 {
        if CLICKS.load(Ordering::SeqCst) == 1 {
            break;
        }
        thread::sleep(Duration::from_millis(10))
    }
    assert_eq!(CLICKS.load(Ordering::SeqCst), 1);
    // SAFETY: change only the fixture control, simulating a stale approval.
    assert_ne!(
        unsafe { SetWindowTextW(ui.button, w!("Changed target")) },
        0
    );
    assert_eq!(
        apply(&client, &selected, &Operation::Invoke, &allow()),
        Err("changed")
    );
    assert_eq!(CLICKS.load(Ordering::SeqCst), 1);
    assert_eq!(mouse_batch(btn, &Operation::Click).unwrap().len(), 3);
    assert_eq!(mouse_batch(btn, &Operation::Wheel(-3)).unwrap().len(), 2);
}
#[test]
#[ignore = "Disposable UIA task. Local rules only, no real input."]
fn changing_window() {
    let apartment = Apartment::open().unwrap();
    let client = apartment.client().unwrap();
    let ui = fixture();
    let request = Request::new(true);
    let mut reviewed = 0;
    let mut seen = 0;
    let result = assist::run(
        &client,
        center(ui.edit),
        "press Nosedive test button > type apple",
        &request,
        |event| {
            if event["state"] == "review" {
                idle_input();
                assert_eq!(
                    event["action"],
                    if reviewed == 0 { "invoke" } else { "replace" }
                );
                reviewed += 1;
                request.approve(
                    event["token"].as_str().unwrap(),
                    Instant::now(),
                    input_stamp()?,
                )?;
            }
            Ok(())
        },
        |scene| {
            let controls = scene["controls"].as_array().unwrap();
            assert_eq!(controls.len(), 2);
            let button = controls.iter().find(|v| v["kind"] == "button").unwrap();
            assert!(!scene["controls"].to_string().contains("empty"));
            seen += 1;
            assert_eq!(
                button["label"],
                if seen == 1 {
                    "Nosedive test button"
                } else {
                    "Continue"
                }
            );
            decision::next("rules", "press Nosedive test button > type apple", scene)
        },
    );
    crate::indicator::set(false);
    assert_eq!(result, Ok("ended"));
    assert_eq!((reviewed, seen), (2, 3));
    assert_eq!(edit_value(&ui), "apple");
    let check = assist::run(
        &client,
        center(ui.edit),
        "check Continue",
        &Request::new(true),
        |_| Ok(()),
        |_| panic!("read-only check cannot call a model"),
    );
    assert_eq!(check, Ok("verified"));
    assert_eq!(CLICKS.load(Ordering::SeqCst), 1);
}

// A recording can contain only these in-process test controls. Never capture a desktop DC.
fn frame(ui: &Fixture, index: usize) {
    use windows_sys::Win32::Graphics::Gdi::*;
    let mut info = BITMAPINFO::default();
    info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = 278;
    info.bmiHeader.biHeight = -131;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    let mut ptr = null_mut();
    // SAFETY: The fixture thread is alive. Paint just our own form into a private
    // 32-bit DIB. The 278-pixel wide rows need no further padding.
    let bytes = unsafe {
        assert_eq!(owner(ui.owner).unwrap(), std::process::id());
        let dc = CreateCompatibleDC(null_mut());
        assert!(!dc.is_null());
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut ptr, null_mut(), 0);
        assert!(!bitmap.is_null() && !ptr.is_null());
        let previous = SelectObject(dc, bitmap);
        PatBlt(dc, 0, 0, 278, 131, WHITENESS);
        SendMessageW(
            ui.owner,
            WM_PRINT,
            dc as usize,
            (PRF_CLIENT | PRF_CHILDREN | PRF_NONCLIENT | PRF_ERASEBKGND) as isize,
        );
        GdiFlush();
        let image = std::slice::from_raw_parts(ptr.cast::<u8>(), 278 * 131 * 4).to_vec();
        SelectObject(dc, previous);
        DeleteObject(bitmap);
        DeleteDC(dc);
        image
    };
    std::fs::write(format!("target/dive-fixture/{index}.bgra"), bytes).unwrap();
}

#[test]
#[ignore = "Records two disposable test forms only. Run alone on an idle Windows desktop."]
fn record_dive() {
    let apartment = Apartment::open().unwrap();
    let client = apartment.client().unwrap();
    std::fs::create_dir_all("target/dive-fixture").unwrap();
    let mut log = Vec::new();
    for (x, title, goal) in [
        (48, w!("Başlat"), "bas Başlat > doğrula Continue"),
        (
            366,
            w!("Kaydet"),
            "yaz Elif > bas Kaydet > doğrula Continue",
        ),
    ] {
        let ui = fixture_at(x);
        // SAFETY: only the disposable form owned by this test.
        unsafe {
            SetWindowTextW(ui.button, title);
        }
        let request = Request::new(true);
        let mut record = |mut event: Value| {
            event.as_object_mut().unwrap().remove("token");
            frame(&ui, log.len());
            log.push(json!({"left":x,"top":48,"goal":goal,"event":event}));
        };
        record(json!({"state":"picking"}));
        let outcome = assist::run(
            &client,
            center(ui.edit),
            goal,
            &request,
            |event| {
                record(event.clone());
                if event["state"] == "review" {
                    idle_input();
                    request.approve(
                        event["token"].as_str().unwrap(),
                        Instant::now(),
                        input_stamp()?,
                    )?;
                }
                Ok(())
            },
            |_| panic!("Use only local checkpoint rules"),
        );
        crate::indicator::set(false);
        assert_eq!(outcome, Ok("verified"));
        assert_eq!(CLICKS.load(Ordering::SeqCst), 1);
        assert_eq!(edit_value(&ui), if x == 48 { "empty" } else { "Elif" });
        record(json!({"state":"verified"}));
    }
    std::fs::write(
        "target/dive-fixture/steps.json",
        serde_json::to_vec_pretty(&log).unwrap(),
    )
    .unwrap();
}
