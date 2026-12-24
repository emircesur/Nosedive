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
static WHEELS: AtomicUsize = AtomicUsize::new(0);
unsafe extern "system" fn proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if msg == WM_MOUSEWHEEL {
        WHEELS.fetch_add(1, Ordering::SeqCst);
    }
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
            && start.elapsed() < Duration::from_secs(60)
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
            decision::next(
                "rules",
                None,
                "press Nosedive test button > type apple",
                scene,
            )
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

/// Live mode against the same disposable form. Consent, typing and pressing are real,
/// and the typed text goes through the real keyboard input of the test desktop.
fn live(ui: &Fixture, policy: &Value, sentences: &[&str]) -> Vec<Value> {
    let steps = vec![
        json!({"do":"press","id":99,"text":""}),
        json!({"do":"open","id":0,"text":""}),
        json!({"do":"type","id":0,"text":"Kendi metnim"}),
        json!({"do":"finish","id":0,"text":"Bitti"}),
    ];
    planned(ui, policy, sentences, steps, false)
}
/// `steps` stand in for the model's answers.
fn planned(
    ui: &Fixture,
    policy: &Value,
    sentences: &[&str],
    steps: Vec<Value>,
    eyes: bool,
) -> Vec<Value> {
    use crate::control::{session::Session, spoken::Policy};
    let apartment = Apartment::open().unwrap();
    let client = apartment.client().unwrap();
    let session = Session::default();
    let policy = Policy::read(policy).unwrap();
    let log = std::sync::Mutex::new(Vec::new());
    let progress = |event: Value| {
        eprintln!("{event}");
        // Only the fixture's harmless button may be approved here.
        if event["state"] == "pending" && event["risk"] == "high" {
            session.approve(event["token"].as_str().unwrap()).unwrap();
        }
        if event["state"] == "pending" && event["risk"] == "critical" {
            // Speech that starts now and names the action.
            session.hold(true).unwrap();
            assert_eq!(session.say("izin ver", true, true), Err("sayname"));
            session.hold(true).unwrap();
            let yes = format!("izin ver {}", event["label"].as_str().unwrap());
            session.say(&yes, true, true).unwrap();
        }
        log.lock().unwrap().push(event);
        Ok(())
    };
    let place = flow::Place::of(ui.owner).unwrap();
    let mut worker = flow::test_worker(client, &session, &policy, &progress);
    // Whole computer mode has to find the window by itself.
    if !policy.everywhere {
        worker.attach(place).unwrap();
    }
    flow::test_script(&mut worker, steps, eyes);
    for sentence in sentences {
        session.say(sentence, false, true).unwrap();
        flow::test_turn(&mut worker);
    }
    drop(worker);
    log.into_inner().unwrap()
}
fn rules(medium: &str) -> Value {
    json!({"low":"now","medium":medium,"high":"ask","research":"now","seconds":1,"engine":"duckduckgo","together":false,"everywhere":false,"voice":true,"notes":false,"look":true,"apps":[]})
}
fn last(log: &[Value]) -> (&str, &str) {
    let e = log.last().unwrap();
    (
        e["state"].as_str().unwrap(),
        e["reason"].as_str().unwrap_or(""),
    )
}

#[test]
#[ignore = "Types into a disposable Win32 form with real keyboard input. Needs an idle desktop."]
fn live_session() {
    let ui = fixture();
    let log = live(&ui, &rules("countdown"), &["Nosedive test button'a bas"]);
    assert_eq!(last(&log), ("done", ""), "{log:?}");
    let waiting = log.iter().find(|e| e["state"] == "pending").unwrap();
    assert_eq!(waiting["ms"], 1000);
    thread::sleep(Duration::from_millis(150));
    assert_eq!(CLICKS.load(Ordering::SeqCst), 1);

    // A sensitive name asks even when everything else runs at once.
    // SAFETY: changes only the fixture control.
    unsafe { SetWindowTextW(ui.button, w!("Gönder")) };
    let log = live(&ui, &rules("now"), &["gönder düğmesine bas"]);
    let asked = log.iter().find(|e| e["state"] == "pending").unwrap();
    assert_eq!(
        (asked["risk"].as_str(), asked["ms"].is_null()),
        (Some("high"), true)
    );
    assert_eq!(last(&log), ("done", ""));

    let log = live(&ui, &rules("now"), &["Yazdır'a bas"]);
    assert_eq!(last(&log), ("failed", "notfound"));

    // Deleting asks with the loosest settings, and "yes" is judged by its window.
    let mut loose = rules("now");
    loose["high"] = json!("now");
    for (button, window) in [
        (w!("Kaydı sil"), w!("Nosedive test")),
        (w!("Evet"), w!("Kaydı sil")),
    ] {
        // SAFETY: changes only fixture texts.
        unsafe {
            SetWindowTextW(ui.button, button);
            SetWindowTextW(ui.owner, window);
        }
        let name = if window == w!("Kaydı sil") {
            "Evet'e bas"
        } else {
            "Kaydı sil'e bas"
        };
        CLICKS.store(0, Ordering::SeqCst);
        let log = live(&ui, &loose, &[name]);
        let asked = log.iter().find(|e| e["state"] == "pending").unwrap();
        assert_eq!(asked["risk"], "critical", "{log:?}");
        assert_eq!(last(&log), ("done", ""), "{log:?}");
        thread::sleep(Duration::from_millis(150));
        assert_eq!(CLICKS.load(Ordering::SeqCst), 1);
    }
    // SAFETY: restores the fixture texts.
    unsafe {
        SetWindowTextW(ui.button, w!("Nosedive test button"));
        SetWindowTextW(ui.owner, w!("Nosedive test"));
    }
    CLICKS.store(0, Ordering::SeqCst);
    // A task plans several steps. Text the user did not say asks first.
    let log = live(&ui, &rules("now"), &["görev: düğmeye bas ve selam yaz"]);
    let count = |state: &str| log.iter().filter(|e| e["state"] == state).count();
    assert_eq!(last(&log), ("done", ""), "{log:?}");
    assert_eq!((count("task"), count("pending")), (4, 1), "{log:?}");
    assert!(
        log.iter()
            .any(|e| e["risk"] == "high" && e["action"] == "type")
    );
    assert!(
        log.iter()
            .any(|e| e["state"] == "reply" && e["text"] == "Bitti")
    );
    thread::sleep(Duration::from_millis(150));
    assert!(
        edit_value(&ui).contains("Kendi metnim"),
        "{}",
        edit_value(&ui)
    );
    // One answer can carry the next steps, so two controls need one look and two answers.
    CLICKS.store(0, Ordering::SeqCst);
    let steps = vec![
        json!({"do":"type","id":1,"text":"selam","then":[{"do":"press","id":2,"text":""}]}),
        json!({"do":"note","id":0,"text":"- selam"}),
        json!({"do":"finish","id":0,"text":"Bitti"}),
    ];
    let log = planned(
        &ui,
        &rules("now"),
        &["görev: selam yaz ve düğmeye bas"],
        steps,
        false,
    );
    let count = |state: &str| log.iter().filter(|e| e["state"] == state).count();
    assert_eq!(last(&log), ("done", ""), "{log:?}");
    assert_eq!((count("task"), count("note")), (3, 1), "{log:?}");
    assert!(
        log.iter()
            .all(|e| e["state"] != "done" || e["spent"].is_object())
    );
    thread::sleep(Duration::from_millis(150));
    assert_eq!(CLICKS.load(Ordering::SeqCst), 1);
    assert!(edit_value(&ui).contains("selam"), "{}", edit_value(&ui));
    CLICKS.store(0, Ordering::SeqCst);
    // SAFETY: a press renames the fixture's button. The field only takes what fits its width.
    unsafe {
        SetWindowTextW(ui.button, w!("Nosedive test button"));
        SetWindowTextW(ui.edit, w!("empty"));
    }
    let log = live(&ui, &rules("now"), &["Nosedive test button nerede"]);
    assert_eq!(last(&log), ("done", ""), "{log:?}");
    assert_eq!(CLICKS.load(Ordering::SeqCst), 0, "showing must not press");

    CLICKS.store(0, Ordering::SeqCst);
    let mut whole = rules("now");
    whole["everywhere"] = json!(true);
    // The form is a tool window, which whole computer mode rightly skips.
    // SAFETY: changes only the fixture's own style.
    unsafe { SetWindowLongPtrW(ui.owner, GWL_EXSTYLE, WS_EX_TOPMOST as isize) };
    let log = live(&ui, &whole, &["Nosedive test button'a bas"]);
    assert_eq!(
        (log[0]["state"].as_str(), last(&log)),
        (Some("window"), ("done", "")),
        "{log:?}"
    );
    thread::sleep(Duration::from_millis(150));
    assert_eq!(CLICKS.load(Ordering::SeqCst), 1);
    CLICKS.store(0, Ordering::SeqCst);
    // The button renames itself after a click.
    // SAFETY: restores the fixture text.
    unsafe { SetWindowTextW(ui.button, w!("Nosedive test button")) };
    let log = live(&ui, &rules("now"), &["deneme rutinini çalıştır"]);
    let steps = log.iter().filter(|e| e["state"] == "routine").count();
    assert_eq!((steps, last(&log)), (2, ("done", "")), "{log:?}");
    thread::sleep(Duration::from_millis(150));
    assert_eq!(CLICKS.load(Ordering::SeqCst), 1);
    assert!(edit_value(&ui).contains("Elif"), "{}", edit_value(&ui));

    let log = live(&ui, &rules("now"), &["Türkçe ığüşöç yaz"]);
    assert_eq!(last(&log), ("done", ""), "{log:?}");
    thread::sleep(Duration::from_millis(150));
    assert!(
        edit_value(&ui).contains("Türkçe ığüşöç"),
        "{}",
        edit_value(&ui)
    );
    // Words and Enter go into the only text field and replace what was there.
    let log = live(&ui, &rules("now"), &["burada sarı elma ara"]);
    assert_eq!(last(&log), ("done", ""), "{log:?}");
    assert_eq!(log.last().unwrap()["action"], "search");
    thread::sleep(Duration::from_millis(150));
    assert_eq!(edit_value(&ui), "sarı elma");
    let typed = edit_value(&ui);
    let log = live(&ui, &rules("now"), &["geri al"]);
    assert_eq!(last(&log), ("done", ""), "{log:?}");
    thread::sleep(Duration::from_millis(150));
    assert_ne!(edit_value(&ui), typed);
}

/// The pointer is really on the screen, but neither the model's picture nor the comparison
/// before a click contains it, and the mouse passes through it.
#[test]
#[ignore = "Shows the green pointer over a disposable form for a second."]
fn green_pointer_stays_out_of_the_picture() {
    use crate::{dash::Mood, indicator};
    let ui = fixture();
    let apartment = Apartment::open().unwrap();
    let client = apartment.client().unwrap();
    let place = flow::Place::of(ui.owner).unwrap();
    let at = center(ui.button);
    let before = look::look(&client, &place).unwrap();
    indicator::mood(Some((Mood::Working, "Deneme: Kaydet".into())), false);
    indicator::mark(at);
    thread::sleep(Duration::from_millis(500));
    let shown = indicator::place().expect("the pointer is visible");
    assert_eq!((shown.0, shown.1), (at.x, at.y));
    let apart = |what: &str| {
        let during = look::look(&client, &place).unwrap();
        let seen = [(6, 6), (14, 14), (20, 12)]
            .iter()
            .any(|(x, y)| before.differs(&during, (at.x + x, at.y + y)));
        eprintln!("{what}: in the picture {seen}");
        !seen
    };
    let by_itself = indicator::hides_by_itself(None);
    let first = apart(&format!("left out by the system {by_itself}"));
    indicator::hides_by_itself(Some(false));
    let hidden = apart("hidden for the picture");
    thread::sleep(Duration::from_millis(200));
    assert!(indicator::place().is_some(), "it comes back");
    indicator::hides_by_itself(Some(by_itself));
    assert!(first && hidden);
    assert_eq!(root(at).unwrap(), ui.owner, "clicks reach the window below");
    indicator::click(at);
    thread::sleep(Duration::from_millis(1300));
    let next = indicator::place().expect("it returns to the mouse");
    assert_ne!((next.0, next.1), (at.x, at.y));
    indicator::mood(None, false);
    thread::sleep(Duration::from_millis(200));
    assert_eq!(indicator::place(), None);
}

/// The note card finds an empty place, stays out of pictures and lets clicks through while
/// something under it is used.
#[test]
#[ignore = "Shows a small window over a disposable form for a moment."]
fn note_card_hides_nothing() {
    let ui = fixture();
    let apartment = Apartment::open().unwrap();
    let client = apartment.client().unwrap();
    let place = flow::Place::of(ui.owner).unwrap();
    let start = Instant::now();
    let form = look::calm(&place, (120, 40), Vec::new());
    eprintln!("a place for the card in {:?}: {form:?}", start.elapsed());
    let at = center(ui.button);
    let before = look::look(&client, &place).unwrap();
    // SAFETY: a popup of a system class over the button, destroyed below.
    let card = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
            w!("STATIC"),
            w!("card"),
            // Without SS_NOTIFY a STATIC lets the mouse through.
            WS_POPUP | WS_VISIBLE | 0x100,
            at.x - 40,
            at.y - 12,
            80,
            24,
            null_mut(),
            null_mut(),
            null_mut(),
            null(),
        )
    };
    assert!(!card.is_null());
    crate::note::take(card);
    if !crate::note::is(card) {
        eprintln!("this Windows cannot leave windows out of pictures");
    } else {
        thread::sleep(Duration::from_millis(200));
        let during = look::look(&client, &place).unwrap();
        assert!(
            !before.differs(&during, (at.x, at.y)),
            "it is in the picture"
        );
        assert_eq!(root(at).unwrap(), card);
        {
            let _aside = crate::note::Aside::from(&[(at.x, at.y)]);
            assert_eq!(root(at).unwrap(), ui.owner);
        }
        assert_eq!(root(at).unwrap(), card, "it comes back");
        let _far = crate::note::Aside::from(&[(at.x + 400, at.y + 400)]);
        assert_eq!(
            root(at).unwrap(),
            card,
            "it only moves when it is in the way"
        );
    }
    // SAFETY: the window made above.
    unsafe { DestroyWindow(card) };
}

/// The model's positions refer to a picture of the form. Real pixels, real clicks.
#[test]
#[ignore = "Takes a picture of a disposable form and clicks it with the real mouse."]
fn working_from_a_picture() {
    let ui = fixture();
    let corner = {
        let mut r = windows_sys::Win32::Foundation::RECT::default();
        // SAFETY: reads the fixture's place.
        assert_ne!(unsafe { GetWindowRect(ui.owner, &mut r) }, 0);
        (r.left, r.top)
    };
    // The form is smaller than the largest picture, so one unit is one pixel.
    let at = |what: &str, hwnd: HWND, text: &str, harm: &str| {
        let p = center(hwnd);
        json!({"do":what,"id":0,"text":text,"x":p.x-corner.0,"y":p.y-corner.1,"to_x":0,"to_y":0,"harm":harm})
    };
    let key = |text: &str| json!({"do":"key","id":0,"text":text,"x":0,"y":0,"to_x":0,"to_y":0,"harm":"none"});
    let end = json!({"do":"finish","id":0,"text":"Bitti"});
    let log = planned(
        &ui,
        &rules("now"),
        &["görev: resme bakarak düğmeye bas"],
        vec![
            // The password field is blank in the picture and cannot be chosen.
            at("click", ui.password, "alan", "none"),
            at("click", ui.edit, "metin alanı", "none"),
            key("end"),
            key("q"),
            at("click", ui.button, "Test", "none"),
            end.clone(),
        ],
        true,
    );
    assert_eq!(last(&log), ("done", ""), "{log:?}");
    let clicks = log
        .iter()
        .filter(|e| e["action"] == "click" && e["state"] == "done")
        .collect::<Vec<_>>();
    assert_eq!(clicks.len(), 2, "{log:?}");
    // The announced name is the real one.
    assert_eq!(clicks[1]["label"], "Nosedive test button");
    thread::sleep(Duration::from_millis(150));
    assert_eq!(CLICKS.load(Ordering::SeqCst), 1);
    assert_eq!(edit_value(&ui), "emptyq");

    // The loosest rules still ask when the model or the real name says "delete".
    let mut loose = rules("now");
    loose["high"] = json!("now");
    for (name, harm) in [(w!("Nesne"), "delete_or_pay"), (w!("Kaydı sil"), "none")] {
        CLICKS.store(0, Ordering::SeqCst);
        // SAFETY: changes only the fixture control.
        unsafe { SetWindowTextW(ui.button, name) };
        let log = planned(
            &ui,
            &loose,
            &["görev: devam et"],
            vec![at("click", ui.button, "Nesne", harm), end.clone()],
            true,
        );
        let asked = log.iter().find(|e| e["state"] == "pending").unwrap();
        assert_eq!(asked["risk"], "critical", "{log:?}");
        thread::sleep(Duration::from_millis(150));
        assert_eq!(CLICKS.load(Ordering::SeqCst), 1);
    }
}

#[test]
#[ignore = "Turns the wheel over a disposable form and opens one Windows accessory."]
fn scrolling_and_opening() {
    let ui = fixture();
    WHEELS.store(0, Ordering::SeqCst);
    // SAFETY: parks the test desktop's pointer away from the form.
    unsafe { SetCursorPos(700, 600) };
    let log = live(&ui, &rules("now"), &["aşağı in"]);
    assert_eq!(last(&log), ("done", ""), "{log:?}");
    thread::sleep(Duration::from_millis(200));
    assert!(WHEELS.load(Ordering::SeqCst) > 0);
    let at = cursor().unwrap();
    assert_eq!((at.x, at.y), (700, 600), "the pointer goes back");
    let mut area = windows_sys::Win32::Foundation::RECT::default();
    // SAFETY: reads the fixture button's place and points at it.
    unsafe {
        GetWindowRect(ui.button, &mut area);
        SetCursorPos(area.left + 20, area.top + 10);
    }
    let apartment = Apartment::open().unwrap();
    let named = flow::test_pointed(apartment.client().unwrap());
    assert_eq!(named.as_deref(), Ok("Nosedive test button"));
    // SAFETY: parks the pointer away from the form again.
    unsafe { SetCursorPos(700, 600) };
    drop(ui);
    // A disposable folder on the test account's desktop.
    let icon = std::path::Path::new(&std::env::var("USERPROFILE").unwrap())
        .join("Desktop/Nosedive deneme klasörü");
    std::fs::create_dir_all(&icon).unwrap();
    let found = flow::test_icons();
    std::fs::remove_dir(&icon).unwrap();
    let found = found.unwrap();
    assert!(
        found
            .iter()
            .any(|(name, id)| name == "Nosedive deneme klasörü" && id.contains("Desktop")),
        "{found:?}"
    );
    flow::test_launch();
}

#[test]
#[ignore = "Moves the real pointer of the test desktop."]
fn moving_the_mouse_takes_over() {
    let ui = fixture();
    let nudge = thread::spawn(|| {
        thread::sleep(Duration::from_millis(500));
        // SAFETY: relative movement of the test desktop's pointer.
        unsafe {
            let step = [mouse(MOUSEEVENTF_MOVE, 90, 60, 0)];
            SendInput(1, step.as_ptr(), size_of::<INPUT>() as i32);
        }
    });
    let log = live(&ui, &rules("countdown"), &["Nosedive test button'a bas"]);
    nudge.join().unwrap();
    assert_eq!(last(&log), ("failed", "takeover"), "{log:?}");
    assert_eq!(CLICKS.load(Ordering::SeqCst), 0);
    let mut shared = rules("countdown");
    shared["together"] = json!(true);
    let nudge = thread::spawn(|| {
        thread::sleep(Duration::from_millis(500));
        // SAFETY: as above.
        unsafe {
            let step = [mouse(MOUSEEVENTF_MOVE, -90, -60, 0)];
            SendInput(1, step.as_ptr(), size_of::<INPUT>() as i32);
        }
    });
    let log = live(&ui, &shared, &["Nosedive test button'a bas"]);
    nudge.join().unwrap();
    assert_eq!(last(&log), ("done", ""), "{log:?}");
    thread::sleep(Duration::from_millis(150));
    assert_eq!(CLICKS.load(Ordering::SeqCst), 1);
}

#[test]
#[ignore = "Lists Start menu entries and reads a local page in Microsoft Edge."]
fn installed_programs_and_a_browser_page() {
    let names = flow::test_programs().unwrap();
    assert!(names.len() > 5, "{names:?}");
    eprintln!("{} programs", names.len());
    let folder = std::env::temp_dir().join(format!("nosedive-page-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&folder).unwrap();
    // Two small pages on the loopback address. No request leaves the machine.
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/", server.local_addr().unwrap());
    thread::spawn(move || {
        use std::io::{Read, Write};
        for stream in server.incoming() {
            let Ok(mut stream) = stream else { return };
            let mut request = [0; 2048];
            let size = stream.read(&mut request).unwrap_or(0);
            let body = if request[..size].starts_with(b"GET /next") {
                "<title>Nosedive next</title><p>İkinci sayfa açıldı.</p>"
            } else {
                "<title>Nosedive page</title><p>Paneller 22 derece eğim ister.</p><input placeholder=E-posta><form action=/next><input name=q role=combobox value=eski placeholder=\"Ürün, kategori veya marka ara\"></form><a href=/next>Kurulum rehberi</a> <a href=/x>Sign in</a><div role=dialog aria-label=Onay><p>Bu kaydı silmek istiyor musun?</p><button>Evet</button></div>"
            };
            let page = format!("<!doctype html><meta charset=utf-8>{body}");
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}",
                page.len()
            );
        }
    });
    let edge = ["ProgramFiles(x86)", "ProgramFiles"]
        .iter()
        .filter_map(|v| std::env::var(v).ok())
        .map(|d| std::path::Path::new(&d).join("Microsoft/Edge/Application/msedge.exe"))
        .find(|p| p.is_file())
        .expect("Edge");
    let mut child = std::process::Command::new(edge)
        .arg(format!(
            "--user-data-dir={}",
            folder.join("profile").display()
        ))
        .args(["--no-first-run", "--new-window"])
        .arg(&address)
        .spawn()
        .unwrap();
    let outcome = std::panic::catch_unwind(|| {
        let apartment = Apartment::open().unwrap();
        let client = apartment.client().unwrap();
        // SAFETY: a page needs longer than a single control.
        unsafe { client.SetTransactionTimeout(4000) }.unwrap();
        flow::test_reading(client);
    });
    let _ = child.kill();
    let _ = child.wait();
    outcome.unwrap();
}
