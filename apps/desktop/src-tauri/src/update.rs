//! Keeps the Windows package up to date from this project's GitHub releases. Looking asks
//! GitHub for the newest version. Installing needs a click, checks the download against the
//! SHA-256 that GitHub lists for it, swaps the files in the app's folder and starts again.
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::{Cursor, Read},
    path::{Path, PathBuf},
    time::Duration,
};
use tauri::Manager;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

const LATEST: &str = "https://api.github.com/repos/emircesur/Nosedive/releases/latest";
const DOWNLOADS: &str = "https://github.com/emircesur/Nosedive/releases/download";
const PACKAGE: &str = "Nosedive-Windows-x64";
const APP: &str = "nosedive-desktop.exe";
const CURRENT: &str = env!("CARGO_PKG_VERSION");
const LARGEST: u64 = 200 << 20;

type Result<T> = std::result::Result<T, &'static str>;
type Files = BTreeMap<String, Vec<u8>>;

#[derive(Debug, PartialEq)]
struct Release {
    version: String,
    notes: String,
    size: u64,
    sha256: String,
}

fn http(minutes: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .https_only(true)
        .max_redirects(4)
        .timeout_global(Some(Duration::from_secs(minutes * 60)))
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .new_agent()
}
fn number(version: &str) -> Option<[u32; 3]> {
    let mut parts = version.split('.').map(|p| {
        (!p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
            .then(|| p.parse().ok())
            .flatten()
    });
    let found = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(found)
}
/// The release when it is newer and its package is ready. A release without a package is
/// still being built.
fn newer(body: &Value, current: &str) -> Option<Release> {
    if body["draft"] == true || body["prerelease"] == true {
        return None;
    }
    let version = body["tag_name"].as_str()?.strip_prefix('v')?;
    if number(version)? <= number(current)? {
        return None;
    }
    let name = format!("{PACKAGE}.zip");
    let asset = body["assets"]
        .as_array()?
        .iter()
        .find(|a| a["name"] == name.as_str() && a["state"] == "uploaded")?;
    let sha256 = asset["digest"].as_str()?.strip_prefix("sha256:")?;
    let size = asset["size"].as_u64()?;
    (sha256.len() == 64 && (1..=LARGEST).contains(&size)).then(|| Release {
        version: version.into(),
        notes: body["body"]
            .as_str()
            .unwrap_or("")
            .chars()
            .take(6000)
            .collect(),
        size,
        sha256: sha256.to_ascii_lowercase(),
    })
}
fn latest(http: &ureq::Agent, address: &str) -> Result<Option<Release>> {
    let mut answer = match http
        .get(address)
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", "Nosedive")
        .call()
    {
        Ok(answer) => answer,
        // Nothing has been published yet.
        Err(ureq::Error::StatusCode(404)) => return Ok(None),
        Err(ureq::Error::StatusCode(403 | 429)) => return Err("busy"),
        Err(_) => return Err("offline"),
    };
    let body: Value = answer
        .body_mut()
        .with_config()
        .limit(1 << 20)
        .read_json()
        .map_err(|_| "offline")?;
    Ok(newer(&body, CURRENT))
}
fn download(
    http: &ureq::Agent,
    base: &str,
    release: &Release,
    progress: &dyn Fn(u64),
) -> Result<Vec<u8>> {
    let address = format!("{base}/v{}/{PACKAGE}.zip", release.version);
    let mut answer = http
        .get(address)
        .header("User-Agent", "Nosedive")
        .call()
        .map_err(|_| "offline")?;
    let mut body = answer.body_mut().as_reader().take(release.size + 1);
    let mut data = Vec::with_capacity(release.size as usize);
    let mut part = vec![0; 1 << 16];
    let mut shown = u64::MAX;
    loop {
        let n = body.read(&mut part).map_err(|_| "offline")?;
        if n == 0 {
            break;
        }
        data.extend_from_slice(&part[..n]);
        let percent = (data.len() as u64 * 100 / release.size).min(100);
        if percent != shown {
            shown = percent;
            progress(percent);
        }
    }
    let sum: String = Sha256::digest(&data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if data.len() as u64 != release.size || sum != release.sha256 {
        return Err("damaged");
    }
    Ok(data)
}
/// Only plain files directly in the package folder. Anything else refuses the whole package.
fn unpack(data: &[u8]) -> Result<Files> {
    let mut archive = zip::ZipArchive::new(Cursor::new(data)).map_err(|_| "damaged")?;
    let mut files = Files::new();
    let mut total = 0;
    for i in 0..archive.len() {
        let mut file = archive.by_index(i).map_err(|_| "damaged")?;
        let name = file
            .name()
            .map_err(|_| "damaged")?
            .strip_prefix(PACKAGE)
            .and_then(|n| n.strip_prefix('/'))
            .ok_or("damaged")?
            .to_owned();
        let plain = !name.is_empty()
            && !name.starts_with('.')
            && !name.ends_with('.')
            && name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b));
        if !plain || !file.is_file() {
            return Err("damaged");
        }
        let mut body = Vec::new();
        file.by_ref()
            .take(LARGEST * 2 + 1 - total)
            .read_to_end(&mut body)
            .map_err(|_| "damaged")?;
        total += body.len() as u64;
        if total > LARGEST * 2 || files.insert(name, body).is_some() {
            return Err("damaged");
        }
    }
    if files.contains_key(APP) {
        Ok(files)
    } else {
        Err("damaged")
    }
}
/// The unpacked package this program runs from. A build folder is left alone.
fn home(exe: &Path) -> Result<PathBuf> {
    let folder = exe.parent().ok_or("place")?;
    let ours = exe.file_name().is_some_and(|n| n.eq_ignore_ascii_case(APP))
        && ["START.txt", "Dependency-Licenses.txt"]
            .iter()
            .all(|n| folder.join(n).is_file());
    if ours {
        Ok(folder.into())
    } else {
        Err("place")
    }
}
fn beside(folder: &Path, name: &str, end: &str) -> PathBuf {
    folder.join(format!("{name}.{end}"))
}
/// Windows cannot overwrite a running program but can rename it. Everything is written next
/// to the old files first. If a step fails, the old files return to their names.
fn swap(folder: &Path, files: &Files, tag: &str) -> Result<()> {
    let old = format!("{tag}.old");
    let clean = || {
        for name in files.keys() {
            let _ = fs::remove_file(beside(folder, name, "new"));
        }
    };
    for (name, body) in files {
        if fs::write(beside(folder, name, "new"), body).is_err() {
            clean();
            return Err("write");
        }
    }
    // What to undo: the name and whether an older file waits under its other name.
    let mut moved: Vec<(&String, bool)> = Vec::new();
    let mut failed = false;
    for name in files.keys() {
        let place = folder.join(name);
        let had = place.exists();
        if had && fs::rename(&place, beside(folder, name, &old)).is_err() {
            failed = true;
            break;
        }
        moved.push((name, had));
        if fs::rename(beside(folder, name, "new"), &place).is_err() {
            failed = true;
            break;
        }
    }
    if failed {
        for (name, had) in moved.into_iter().rev() {
            let place = folder.join(name);
            let _ = fs::remove_file(&place);
            if had {
                let _ = fs::rename(beside(folder, name, &old), place);
            }
        }
        clean();
        return Err("write");
    }
    Ok(())
}
/// Removes what an earlier update left behind. A copy that still runs stays until next time.
fn tidy(folder: &Path) {
    let Ok(list) = fs::read_dir(folder) else {
        return;
    };
    for entry in list.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        let left = name
            .strip_suffix(".old")
            .and_then(|n| n.split_once(".from-"))
            .is_some_and(|(file, _)| folder.join(file).is_file());
        if left {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// Called before anything else. A restarted copy waits until the old one has ended, so both
/// never use the same settings.
pub fn begin() {
    #[cfg(windows)]
    {
        let mut args = std::env::args().skip(1);
        if args.next().as_deref() == Some("--after")
            && let Some(id) = args.next().and_then(|n| n.parse().ok())
        {
            use windows_sys::Win32::{
                Foundation::CloseHandle,
                System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject},
            };
            // SAFETY: the handle only allows waiting and is closed here.
            unsafe {
                let old = OpenProcess(PROCESS_SYNCHRONIZE, 0, id);
                if !old.is_null() {
                    WaitForSingleObject(old, 10_000);
                    CloseHandle(old);
                }
            }
        }
    }
    if let Ok(exe) = std::env::current_exe()
        && let Ok(folder) = home(&exe)
    {
        tidy(&folder);
    }
}

#[tauri::command]
pub fn version() -> Value {
    json!({"version":CURRENT,"updates":cfg!(windows)})
}
/// The newer version, or null.
#[tauri::command]
pub async fn update_check() -> Result<Value> {
    if !cfg!(windows) {
        return Ok(Value::Null);
    }
    tauri::async_runtime::spawn_blocking(|| {
        Ok(latest(&http(1), LATEST)?.map_or(
            Value::Null,
            |r| json!({"version":r.version,"notes":r.notes,"size":r.size}),
        ))
    })
    .await
    .map_err(|_| "offline")?
}
/// Installs the version the person saw. Returns only when something went wrong.
#[tauri::command]
pub async fn update_install(
    app: tauri::AppHandle,
    version: String,
    progress: tauri::ipc::Channel<u64>,
) -> Result<()> {
    if !cfg!(windows) {
        return Err("place");
    }
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let exe = std::env::current_exe().map_err(|_| "place")?;
    let folder = home(&exe)?;
    let program = exe.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _one = ONE.try_lock().map_err(|_| "running")?;
        let release = latest(&http(1), LATEST)?
            .filter(|r| r.version == version)
            .ok_or("gone")?;
        let data = download(&http(20), DOWNLOADS, &release, &|percent| {
            let _ = progress.send(percent);
        })?;
        swap(&folder, &unpack(&data)?, &format!("from-{CURRENT}"))
    })
    .await
    .map_err(|_| "write")??;
    // Nothing keeps acting or talking while the program changes.
    app.state::<crate::control::Controller>().stop();
    app.state::<crate::turn::Turns>().halt();
    std::process::Command::new(program)
        .args(["--after", &std::process::id().to_string()])
        .spawn()
        .map_err(|_| "restart")?;
    app.exit(0);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn folder() -> PathBuf {
        let path = std::env::temp_dir().join(format!("nosedive-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&path).unwrap();
        path
    }
    fn packed(names: &[(&str, &[u8])]) -> Vec<u8> {
        let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, body) in names {
            z.start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            z.write_all(body).unwrap();
        }
        z.finish().unwrap().into_inner()
    }
    fn sum(data: &[u8]) -> String {
        Sha256::digest(data)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }
    fn answer(tag: &str, data: &[u8]) -> Value {
        json!({"tag_name":tag,"draft":false,"prerelease":false,"body":"Notes","assets":[
            {"name":"Nosedive-Windows-x64.sha256","state":"uploaded","size":80,"digest":format!("sha256:{}", "0".repeat(64))},
            {"name":"Nosedive-Windows-x64.zip","state":"uploaded","size":data.len(),"digest":format!("sha256:{}", sum(data))}]})
    }

    #[test]
    fn only_a_newer_finished_release_counts() {
        let good = answer("v0.10.0", b"zip");
        assert_eq!(newer(&good, "0.9.9").unwrap().version, "0.10.0");
        for (tag, current) in [
            ("v0.3.0", "0.3.0"),
            ("v0.2.9", "0.3.0"),
            ("0.4.0", "0.3.0"),
            ("v0.4", "0.3.0"),
            ("v0.4.0.1", "0.3.0"),
            ("v0.4.0/../x", "0.3.0"),
            ("v+1.0.0", "0.3.0"),
        ] {
            assert_eq!(newer(&answer(tag, b"zip"), current), None, "{tag}");
        }
        for (key, value) in [
            ("draft", json!(true)),
            ("prerelease", json!(true)),
            ("assets", json!([])),
        ] {
            let mut bad = good.clone();
            bad[key] = value;
            assert_eq!(newer(&bad, "0.3.0"), None, "{key}");
        }
        // Without a checksum there is nothing to compare the download with.
        let mut bad = good.clone();
        bad["assets"][1]["digest"] = Value::Null;
        assert_eq!(newer(&bad, "0.3.0"), None);
    }
    #[test]
    fn packages_hold_plain_files_only() {
        let app: (&str, &[u8]) = ("Nosedive-Windows-x64/nosedive-desktop.exe", b"new");
        let files = unpack(&packed(&[app, ("Nosedive-Windows-x64/START.txt", b"hi")])).unwrap();
        assert_eq!(files.len(), 2);
        for bad in [
            "Nosedive-Windows-x64/../evil.exe",
            "Nosedive-Windows-x64/a/b.txt",
            "Nosedive-Windows-x64/a\\b.txt",
            "Nosedive-Windows-x64/c:evil",
            "Nosedive-Windows-x64/..",
            "evil.exe",
            "/evil.exe",
        ] {
            assert_eq!(
                unpack(&packed(&[app, (bad, b"x")])),
                Err("damaged"),
                "{bad}"
            );
        }
        let none = packed(&[("Nosedive-Windows-x64/START.txt", b"hi")]);
        assert_eq!(unpack(&none), Err("damaged"));
        assert_eq!(unpack(b"not a zip"), Err("damaged"));
    }
    #[test]
    fn a_download_must_match_its_checksum() {
        let data = b"package".repeat(30_000);
        let list = answer("v99.0.0", &data).to_string().into_bytes();
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", server.local_addr().unwrap());
        let mut wrong = data.clone();
        wrong[9] ^= 1;
        let short = data[..500].to_vec();
        let answers = [list, data.clone(), wrong, short];
        let thread = std::thread::spawn(move || {
            let mut asked = Vec::new();
            for body in answers {
                let (mut s, _) = server.accept().unwrap();
                let mut head = Vec::new();
                let mut byte = [0];
                while !head.ends_with(b"\r\n\r\n") {
                    s.read_exact(&mut byte).unwrap();
                    head.push(byte[0]);
                }
                asked.push(String::from_utf8(head).unwrap());
                write!(
                    s,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                )
                .unwrap();
                s.write_all(&body).unwrap();
            }
            asked
        });
        let plain = ureq::Agent::config_builder()
            .proxy(None)
            .build()
            .new_agent();
        let release = latest(&plain, &base).unwrap().unwrap();
        let seen = std::cell::Cell::new(0);
        let get = || download(&plain, &base, &release, &|p| seen.set(p));
        assert_eq!(get().unwrap(), data);
        assert_eq!(seen.get(), 100);
        assert_eq!(get(), Err("damaged"));
        assert_eq!(get(), Err("damaged"));
        let asked = thread.join().unwrap();
        assert!(asked[1].starts_with("GET /v99.0.0/Nosedive-Windows-x64.zip "));
        // The real one never leaves HTTPS.
        assert_eq!(latest(&http(1), &base), Err("offline"));
    }
    #[test]
    fn files_change_together_or_not_at_all() {
        let dir = folder();
        let exe = dir.join(APP);
        fs::write(&exe, "old").unwrap();
        assert_eq!(home(&exe), Err("place"));
        for name in ["START.txt", "Dependency-Licenses.txt", "mine.txt"] {
            fs::write(dir.join(name), "old").unwrap();
        }
        assert_eq!(home(&exe), Ok(dir.clone()));
        let read = |name: &str| fs::read_to_string(dir.join(name)).unwrap();
        let mut files = Files::from([
            (APP.to_owned(), b"new".to_vec()),
            ("START.txt".to_owned(), b"new".to_vec()),
            ("fresh.md".to_owned(), b"new".to_vec()),
        ]);
        swap(&dir, &files, "from-0.3.0").unwrap();
        assert_eq!(
            [read(APP), read("START.txt"), read("fresh.md")],
            ["new", "new", "new"]
        );
        assert_eq!(read("mine.txt"), "old");
        assert_eq!(read("nosedive-desktop.exe.from-0.3.0.old"), "old");
        fs::write(dir.join("photo.old"), "mine").unwrap();
        tidy(&dir);
        assert!(!dir.join("nosedive-desktop.exe.from-0.3.0.old").exists());
        assert_eq!(read("photo.old"), "mine");

        // The last file cannot be put aside, so the ones before it return.
        fs::create_dir(dir.join("z.txt")).unwrap();
        fs::create_dir(dir.join("z.txt.from-0.4.0.old")).unwrap();
        fs::write(dir.join("z.txt.from-0.4.0.old/x"), "x").unwrap();
        files.insert("z.txt".into(), b"newer".to_vec());
        files.insert(APP.into(), b"newer".to_vec());
        assert_eq!(swap(&dir, &files, "from-0.4.0"), Err("write"));
        assert_eq!([read(APP), read("START.txt")], ["new", "new"]);
        assert!(!dir.join("nosedive-desktop.exe.new").exists());
        assert!(!dir.join("nosedive-desktop.exe.from-0.4.0.old").exists());
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    #[ignore = "Needs the ZIP from scripts/package-windows.py."]
    fn the_built_package_can_be_installed() {
        let zip = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../target/packages/Nosedive-Windows-x64.zip");
        let files = unpack(&fs::read(zip).unwrap()).unwrap();
        let dir = folder();
        for (name, body) in &files {
            fs::write(dir.join(name), body).unwrap();
        }
        // The folder a person unpacks is recognized and can be replaced.
        assert_eq!(home(&dir.join(APP)), Ok(dir.clone()));
        swap(&dir, &files, "from-0.0.1").unwrap();
        tidy(&dir);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), files.len());
        fs::remove_dir_all(dir).unwrap();
    }
    /// Windows locks running programs, so this uses one.
    #[cfg(windows)]
    #[test]
    fn a_running_program_can_be_replaced() {
        let dir = folder();
        let exe = dir.join(APP);
        let ping = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32/ping.exe");
        fs::copy(&ping, &exe).unwrap();
        let mut old = std::process::Command::new(&exe)
            .args(["-n", "60", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        assert!(fs::write(&exe, "x").is_err());
        let files = Files::from([(APP.to_owned(), fs::read(&ping).unwrap())]);
        swap(&dir, &files, "from-0.3.0").unwrap();
        let left = dir.join("nosedive-desktop.exe.from-0.3.0.old");
        tidy(&dir);
        assert!(left.exists() && old.try_wait().unwrap().is_none());
        let new = std::process::Command::new(&exe)
            .args(["-n", "1", "127.0.0.1"])
            .output()
            .unwrap();
        assert!(new.status.success());
        old.kill().unwrap();
        old.wait().unwrap();
        std::thread::sleep(Duration::from_millis(300));
        tidy(&dir);
        assert!(!left.exists() && exe.exists());
        fs::remove_dir_all(dir).unwrap();
    }
}
