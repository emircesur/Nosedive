#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod brain;
mod bridge;
mod chat;
mod control;
#[cfg(any(windows, test))]
#[cfg_attr(not(windows), allow(dead_code))]
mod dash;
mod ear;
#[cfg(windows)]
mod indicator;
mod keys;
mod nose;
mod notch;
mod note;
mod ollama;
mod pet;
mod providers;
mod shelf;
#[cfg(all(test, windows))]
mod smoke;
mod turn;
mod update;
mod vps;

#[tauri::command]
fn feedback(active: bool) {
    #[cfg(windows)]
    indicator::set(active);
    #[cfg(not(windows))]
    let _ = active;
}
/// Mood and text of the pointer on the screen. An empty mood hides it.
#[tauri::command]
fn dash(mood: String, text: String, calm: bool) -> Result<(), &'static str> {
    #[cfg(windows)]
    {
        indicator::show_mood(&mood, &text, calm)
    }
    #[cfg(not(windows))]
    {
        let _ = (mood, text, calm);
        Ok(())
    }
}
#[tauri::command]
fn dash_level(value: f32) {
    #[cfg(windows)]
    indicator::level(value);
    #[cfg(not(windows))]
    let _ = value;
}
use nosedive_brain::{FIXTURE, Session};
use nosedive_core::instant::InstantCommands;
use nosedive_safety::Mode;
use serde_json::{Value, json};
use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

#[tauri::command]
fn preview(
    text: String,
    guide: bool,
    context: tauri::State<'_, Mutex<InstantCommands>>,
) -> Result<Value, &'static str> {
    let mut session = Session::new(if guide { Mode::Guide } else { Mode::DryRun }, FIXTURE);
    let cmd = context
        .lock()
        .map_err(|_| "busy")?
        .interpret(&text, Instant::now())?;
    let event = session.preview(&cmd);
    let detail = match cmd {
        nosedive_core::command::Command::Scroll(x, y) => format!("Δ ({x}, {y})"),
        nosedive_core::command::Command::Key(_, key) => key,
        _ => cmd
            .targets()
            .into_iter()
            .flatten()
            .map(|t| match t {
                nosedive_core::command::Target::Pixel(x, y) => format!("({x}, {y})"),
                nosedive_core::command::Target::Element(n) => format!("#{n}"),
            })
            .collect::<Vec<_>>()
            .join(" → "),
    };
    Ok(
        json!({"verb":event.verb,"detail":detail,"decision":event.decision,"elapsed":event.clocks.done as f64/1e6}),
    )
}

#[tauri::command]
fn mcp_path() -> String {
    let name = format!("nosedive{}", std::env::consts::EXE_SUFFIX);
    std::env::current_exe()
        .ok()
        .map(|p| p.with_file_name(&name))
        .filter(|p| p.is_file())
        .and_then(|p| p.to_str().map(String::from))
        .unwrap_or(name)
}

fn wav(pcm: Vec<i16>) -> Result<Vec<u8>, &'static str> {
    if !(1600..=16_000 * 30).contains(&pcm.len()) {
        return Err("duration");
    }
    let samples = (pcm.len() * 2) as u32;
    let mut wave = Vec::with_capacity(samples as usize + 44);
    wave.extend(b"RIFF");
    wave.extend((samples + 36).to_le_bytes());
    wave.extend(b"WAVEfmt ");
    wave.extend(16u32.to_le_bytes());
    wave.extend(1u16.to_le_bytes());
    wave.extend(1u16.to_le_bytes());
    wave.extend(16000u32.to_le_bytes());
    wave.extend(32000u32.to_le_bytes());
    wave.extend(2u16.to_le_bytes());
    wave.extend(16u16.to_le_bytes());
    wave.extend(b"data");
    wave.extend(samples.to_le_bytes());
    wave.extend(pcm.into_iter().flat_map(i16::to_le_bytes));
    Ok(wave)
}

#[tauri::command]
async fn transcribe(samples: Vec<i16>, language: String) -> Result<String, &'static str> {
    if !matches!(language.as_str(), "en" | "tr") {
        return Err("language");
    }
    tauri::async_runtime::spawn_blocking(move||{
        // Without a downloaded model, a Whisper server the person runs still works.
        if ear::ready() {
            let text = ear::hear(&samples, &language)?;
            return if text.is_empty() { Err("empty") } else { Ok(text) };
        }
        let boundary="nosediveLocalAudioBoundary";
        let mut data=format!("--{boundary}\r\nContent-Disposition: form-data; name=\"language\"\r\n\r\n{language}\r\n--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"audio.wav\"\r\nContent-Type: audio/wav\r\n\r\n").into_bytes();
        data.extend(wav(samples)?);
        data.extend(format!("\r\n--{boundary}--\r\n").as_bytes());
        let http=ureq::Agent::new_with_config(ureq::Agent::config_builder().proxy(None).max_redirects(0).timeout_global(Some(Duration::from_secs(30))).build());
        let mut response=http.post("http://127.0.0.1:8178/inference").header("Content-Type",format!("multipart/form-data; boundary={boundary}")).send(&data).map_err(|_|"nowhisper")?;
        if !response.status().is_success(){return Err("whisper")}
        let result:Value=response.body_mut().with_config().limit(16384).read_json().map_err(|_|"whisper")?;
        result["text"].as_str().map(str::trim).filter(|s|!s.is_empty()).map(str::to_owned).ok_or("empty")
    }).await.map_err(|_|"worker")?
}

fn main() {
    update::begin();
    tauri::Builder::default()
        .manage(control::Controller::default())
        .on_window_event(|window, event| {
            if window.label() != "main" {
                return;
            }
            if matches!(
                event,
                tauri::WindowEvent::CloseRequested { .. } | tauri::WindowEvent::Destroyed
            ) {
                use tauri::Manager;
                window.state::<control::Controller>().stop();
                window.state::<turn::Turns>().halt();
                for name in ["companion", "note"] {
                    if let Some(p) = window.get_webview_window(name) {
                        let _ = p.destroy();
                    }
                }
            }
        })
        .manage(Mutex::new(InstantCommands::default()))
        .manage(chat::Account::default())
        .manage(bridge::Bridge::default())
        .manage(note::Note::default())
        .manage(audio::Key::default())
        .setup(|app| {
            use tauri::Manager;
            shelf::open(app.handle());
            ear::open(app.handle());
            app.state::<audio::Key>().open();
            Ok(())
        })
        .manage(providers::Keys::default())
        .manage(turn::Turns::default())
        .manage(keys::Keys::default())
        .invoke_handler(tauri::generate_handler![
            preview,
            nose::profile,
            nose::profile_remove,
            turn::stop_replies,
            pet::edge_pet,
            notch::notch,
            vps::vps_once,
            bridge::bridge_open,
            bridge::bridge_code,
            bridge::bridge_close,
            bridge::bridge_status,
            audio::voice_key,
            audio::voice_ready,
            audio::voice_settings,
            audio::google_key,
            audio::google_saved,
            audio::cloud_warm,
            ear::ear_state,
            ear::ear_install,
            ear::ear_cancel,
            ear::ear_remove,
            ear::ear_warm,
            shelf::keys_saved,
            shelf::key_drop,
            shelf::keys_edit,
            note::note_show,
            note::note_text,
            note::note_fit,
            note::note_close,
            audio::list_voices,
            audio::speech,
            audio::cloud_transcribe,
            audio::voice_offer,
            transcribe,
            mcp_path,
            control::supports_live,
            control::live_start,
            control::live_cancel,
            control::live_approve,
            control::session_start,
            control::session_say,
            control::session_answer,
            control::routine_check,
            control::session_hold,
            control::session_warm,
            control::session_cancel,
            control::session_approve,
            control::session_stop,
            keys::keys_listen,
            keys::keys_arm,
            keys::talk_key,
            keys::stop_everything,
            feedback,
            dash,
            dash_level,
            update::version,
            update::update_check,
            update::update_install,
            providers::use_key,
            providers::use_model,
            providers::models_see,
            providers::key_models,
            providers::forget_key,
            providers::api_ask,
            ollama::ollama_list,
            ollama::ollama_prepare,
            ollama::ollama_ask,
            chat::sign_in,
            chat::sign_out,
            chat::ask
        ])
        .run(tauri::generate_context!())
        .expect("Could not start the local command bar");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wave_is_mono_16khz_and_duration_is_bounded() {
        assert!(wav(vec![1; 100]).is_err());
        assert!(wav(vec![0; 480001]).is_err());
        let body = wav(vec![-2; 16000]).unwrap();
        assert_eq!(body.len(), 32044);
        assert_eq!(&body[24..28], &16000u32.to_le_bytes());
        assert_eq!(&body[44..46], &(-2i16).to_le_bytes());
    }
}
