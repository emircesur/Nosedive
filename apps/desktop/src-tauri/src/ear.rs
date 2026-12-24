//! Speech to text inside this program. The person downloads a Whisper model once, after
//! that no audio leaves the computer and no other program has to run.
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tauri::{Manager, ipc::Channel};

type Result<T> = std::result::Result<T, &'static str>;

struct Model {
    id: &'static str,
    file: &'static str,
    megabytes: u64,
    sha256: &'static str,
}
const MODELS: [Model; 2] = [
    Model {
        id: "small",
        file: "ggml-small-q5_1.bin",
        megabytes: 190,
        sha256: "ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb",
    },
    Model {
        id: "turbo",
        file: "ggml-large-v3-turbo-q5_0.bin",
        megabytes: 574,
        sha256: "394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2",
    },
];
const SOURCE: &str = "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/";

static FOLDER: OnceLock<PathBuf> = OnceLock::new();
static LOADING: AtomicBool = AtomicBool::new(false);
static CANCEL: AtomicBool = AtomicBool::new(false);

pub fn open(app: &tauri::AppHandle) {
    if let Ok(folder) = app.path().app_local_data_dir() {
        let _ = FOLDER.set(folder.join("speech"));
    }
}
/// The best model that is here.
fn installed() -> Option<(&'static Model, PathBuf)> {
    let folder = FOLDER.get()?;
    MODELS.iter().rev().find_map(|m| {
        let path = folder.join(m.file);
        path.is_file().then_some((m, path))
    })
}
pub fn ready() -> bool {
    engine::able() && installed().is_some()
}

/// `able` is false on processors that are too old for it.
#[tauri::command]
pub fn ear_state() -> Value {
    json!({
        "able": engine::able(),
        "model": installed().map(|m| m.0.id),
        "loading": LOADING.load(Ordering::SeqCst),
    })
}
#[tauri::command]
pub fn ear_cancel() {
    CANCEL.store(true, Ordering::SeqCst);
}
#[tauri::command]
pub fn ear_remove() -> Result<()> {
    engine::unload();
    let folder = FOLDER.get().ok_or("settings")?;
    for m in &MODELS {
        match fs::remove_file(folder.join(m.file)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err("settings"),
            _ => {}
        }
    }
    Ok(())
}
/// Reads the model into memory, so the first sentence does not wait for it.
#[tauri::command]
pub async fn ear_warm() -> Result<()> {
    tauri::async_runtime::spawn_blocking(|| match installed() {
        Some((_, path)) => engine::load(&path),
        None => Ok(()),
    })
    .await
    .map_err(|_| "worker")?
}
/// Downloads one model. `progress` gets the finished share from 0 to 1.
#[tauri::command]
pub async fn ear_install(model: String, progress: Channel<f64>) -> Result<()> {
    if !engine::able() {
        return Err("unsupported");
    }
    let model = MODELS.iter().find(|m| m.id == model).ok_or("model")?;
    let folder = FOLDER.get().ok_or("settings")?;
    if LOADING.swap(true, Ordering::SeqCst) {
        return Err("busy");
    }
    CANCEL.store(false, Ordering::SeqCst);
    let result = tauri::async_runtime::spawn_blocking(move || {
        fetch(model, folder, &|share| {
            let _ = progress.send(share);
        })
    })
    .await
    .map_err(|_| "worker");
    LOADING.store(false, Ordering::SeqCst);
    result?
}
fn fetch(model: &Model, folder: &Path, tell: &dyn Fn(f64)) -> Result<()> {
    let http = ureq::Agent::config_builder()
        .https_only(true)
        .max_redirects(5)
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_global(Some(Duration::from_secs(3600)))
        .tls_config(crate::chat::tls())
        .build()
        .new_agent();
    let mut answer = http
        .get(format!("{SOURCE}{}", model.file))
        .header("User-Agent", "Nosedive")
        .call()
        .map_err(|_| "download")?;
    fs::create_dir_all(folder).map_err(|_| "settings")?;
    let part = folder.join(model.file).with_extension("part");
    let limit = model.megabytes * 1_100_000;
    let result = receive(
        answer.body_mut().as_reader().take(limit),
        &part,
        model,
        tell,
    )
    .and_then(|()| fs::rename(&part, folder.join(model.file)).map_err(|_| "settings"));
    if result.is_err() {
        let _ = fs::remove_file(&part);
    }
    result
}
/// Writes the file and refuses anything but the exact model this version knows.
fn receive(mut from: impl Read, to: &Path, model: &Model, tell: &dyn Fn(f64)) -> Result<()> {
    let mut out = fs::File::create(to).map_err(|_| "settings")?;
    let mut sum = Sha256::new();
    let mut block = vec![0; 1 << 18];
    let (mut size, mut told) = (0u64, 0u64);
    loop {
        if CANCEL.load(Ordering::SeqCst) {
            return Err("cancelled");
        }
        let n = from.read(&mut block).map_err(|_| "download")?;
        if n == 0 {
            break;
        }
        sum.update(&block[..n]);
        out.write_all(&block[..n]).map_err(|_| "disk")?;
        size += n as u64;
        if size - told > 1_000_000 {
            told = size;
            tell((size as f64 / (model.megabytes as f64 * 1e6)).min(0.99));
        }
    }
    out.sync_all().map_err(|_| "disk")?;
    let sum: String = sum.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if sum != model.sha256 {
        #[cfg(test)]
        eprintln!("{}: {size} bytes, sha256 {sum}", model.file);
        return Err("checksum");
    }
    tell(1.0);
    Ok(())
}
/// 16 kHz mono samples as text. An empty text means that nobody spoke.
pub fn hear(samples: &[i16], language: &str) -> Result<String> {
    if !(1600..=16_000 * 30).contains(&samples.len()) {
        return Err("duration");
    }
    let path = installed().ok_or("nomodel")?.1;
    if silent(samples) {
        return Ok(String::new());
    }
    engine::hear(&path, samples, language)
}
/// The model writes made-up sentences for silence, so nothing that quiet reaches it.
fn silent(samples: &[i16]) -> bool {
    let loudest = samples
        .chunks(1600)
        .map(|part| {
            let power: f64 = part.iter().map(|&s| f64::from(s) * f64::from(s)).sum();
            (power / part.len() as f64).sqrt()
        })
        .fold(0.0, f64::max);
    // About -54 dB. Even a whisper close to a quiet microphone is louder.
    loudest < 65.0
}

#[cfg(feature = "whisper")]
mod engine {
    use super::*;
    use std::sync::{Mutex, Once};
    use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

    static LOADED: Mutex<Option<(PathBuf, WhisperContext)>> = Mutex::new(None);

    /// The library is built for processors with these instructions, from about 2013 on.
    pub fn able() -> bool {
        #[cfg(target_arch = "x86_64")]
        {
            is_x86_feature_detected!("avx2")
                && is_x86_feature_detected!("fma")
                && is_x86_feature_detected!("f16c")
                && is_x86_feature_detected!("bmi2")
        }
        #[cfg(not(target_arch = "x86_64"))]
        true
    }
    pub fn unload() {
        if let Ok(mut loaded) = LOADED.lock() {
            *loaded = None;
        }
    }
    fn with<T>(path: &Path, work: impl FnOnce(&WhisperContext) -> Result<T>) -> Result<T> {
        static QUIET: Once = Once::new();
        QUIET.call_once(whisper_rs::install_logging_hooks);
        if !able() {
            return Err("unsupported");
        }
        let mut loaded = LOADED.lock().map_err(|_| "busy")?;
        if loaded.as_ref().is_none_or(|(p, _)| p != path) {
            *loaded = None;
            let context =
                WhisperContext::new_with_params(path, WhisperContextParameters::default())
                    .map_err(|_| "nomodel")?;
            *loaded = Some((path.to_owned(), context));
        }
        work(&loaded.as_ref().ok_or("nomodel")?.1)
    }
    pub fn load(path: &Path) -> Result<()> {
        with(path, |_| Ok(()))
    }
    pub fn hear(path: &Path, samples: &[i16], language: &str) -> Result<String> {
        let mut audio: Vec<f32> = samples.iter().map(|&s| f32::from(s) / 32768.0).collect();
        // The library refuses less than one second.
        audio.resize(audio.len().max(17_600), 0.0);
        let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        let cores = std::thread::available_parallelism().map_or(4, usize::from);
        // Half of the logical processors are usually the real ones.
        params.set_n_threads(cores.div_ceil(2).clamp(cores.min(4), 8) as i32);
        params.set_language(Some(language));
        params.set_no_context(true);
        params.set_no_timestamps(true);
        params.set_single_segment(true);
        params.set_suppress_nst(true);
        params.set_temperature_inc(0.0);
        params.set_max_tokens(160);
        params.set_print_special(false);
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_timestamps(false);
        // It normally looks at 30 seconds, whatever the length. A command is much shorter.
        params.set_audio_ctx((audio.len() / 320 + 256).clamp(512, 1500) as i32);
        with(path, |context| {
            let mut state = context.create_state().map_err(|_| "memory")?;
            state.full(params, &audio).map_err(|_| "whisper")?;
            let mut text = String::new();
            for i in 0..state.full_n_segments() {
                let part = state.get_segment(i);
                // Fans and clicks also turn into words that nobody said.
                if let Some(part) = part.filter(|p| p.no_speech_probability() < 0.8)
                    && let Ok(part) = part.to_str_lossy()
                {
                    text.push_str(&part);
                }
            }
            // Noise often becomes "..." or a note sign.
            let words = text.chars().any(char::is_alphanumeric);
            Ok(if words {
                text.trim().to_owned()
            } else {
                String::new()
            })
        })
    }
}
#[cfg(not(feature = "whisper"))]
mod engine {
    use super::*;
    pub fn able() -> bool {
        false
    }
    pub fn unload() {}
    pub fn load(_: &Path) -> Result<()> {
        Ok(())
    }
    pub fn hear(_: &Path, _: &[i16], _: &str) -> Result<String> {
        Err("unsupported")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_known_model_is_kept() {
        let to = std::env::temp_dir().join(format!("nosedive-ear-{}", uuid::Uuid::new_v4()));
        let model = Model {
            id: "test",
            file: "test",
            megabytes: 1,
            sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        };
        assert_eq!(receive(&b"abc"[..], &to, &model, &|_| {}), Ok(()));
        assert_eq!(receive(&b"abd"[..], &to, &model, &|_| {}), Err("checksum"));
        fs::remove_file(to).unwrap();
        assert_eq!(hear(&[0; 10], "tr"), Err("duration"));
        assert!(silent(&[0; 16_000]) && silent(&[20; 16_000]));
        let mut word = vec![0; 16_000];
        word[8000..9600].fill(400);
        assert!(!silent(&word));
    }
    /// A Windows voice says a sentence and the downloaded model has to write it down.
    #[cfg(all(windows, feature = "whisper"))]
    #[test]
    #[ignore = "Downloads a speech model of 190 MB and needs an English Windows voice."]
    fn speaks_and_understands() {
        let folder = std::env::temp_dir().join("nosedive-speech-test");
        let model = &MODELS[0];
        let path = folder.join(model.file);
        if !path.is_file() {
            fetch(model, &folder, &|_| {}).unwrap();
        }
        for (said, expected) in [
            (
                "Scroll down and press the search button.",
                ["scroll", "search"],
            ),
            ("Open the calculator, please.", ["open", "calculator"]),
        ] {
            let samples = crate::audio::spoken_for_test(said);
            for round in 0..2 {
                let start = std::time::Instant::now();
                let text = engine::hear(&path, &samples, "en").unwrap();
                eprintln!(
                    "round {round}: {:.1} s of speech in {:?}: {text}",
                    samples.len() as f64 / 16000.0,
                    start.elapsed()
                );
                // The build runner has few and slow cores. Unoptimized code needs 20 seconds.
                assert!(start.elapsed().as_secs() < 8 || round == 0, "too slow");
                let text = text.to_lowercase();
                assert!(expected.iter().all(|w| text.contains(w)), "{text}");
            }
        }
        // Steady hiss, as from a fan, must not become a command.
        let mut seed = 7_u32;
        let hiss: Vec<i16> = (0..48_000)
            .map(|_| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                ((seed >> 16) as i32 % 600 - 300) as i16
            })
            .collect();
        assert!(!silent(&hiss));
        let text = engine::hear(&path, &hiss, "tr").unwrap();
        eprintln!("hiss: {text:?}");
        assert!(text.is_empty(), "{text}");
    }
}
