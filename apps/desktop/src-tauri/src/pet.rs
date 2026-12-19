//! Optional display-only companion. Created from local assets with no window permissions.
use tauri::{Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

#[tauri::command]
pub async fn edge_pet(window: WebviewWindow, visible: bool) -> Result<(), &'static str> {
    if window.label() != "main" {
        return Err("denied");
    }
    let app = window.app_handle();
    if !visible {
        if let Some(pet) = app.get_webview_window("companion") {
            pet.destroy().map_err(|_| "close")?;
        }
        return Ok(());
    }
    let screen = window
        .current_monitor()
        .map_err(|_| "screen")?
        .ok_or("screen")?;
    let area = screen.work_area();
    let pos = PhysicalPosition::new(
        area.position.x + area.size.width as i32 - (144. * screen.scale_factor()) as i32,
        area.position.y + area.size.height as i32 - (159. * screen.scale_factor()) as i32,
    );
    let pet = match app.get_webview_window("companion") {
        Some(w) => w,
        None => {
            let builder =
                WebviewWindowBuilder::new(app, "companion", WebviewUrl::App("index.html".into()))
                    .initialization_script("window.__NOSE_PET__ = true;")
                    .title("Nose")
                    .inner_size(132., 144.)
                    .visible(false)
                    .focused(false)
                    .focusable(false)
                    .resizable(false)
                    .decorations(false)
                    .shadow(false)
                    .transparent(true)
                    .skip_taskbar(true)
                    .always_on_top(true);
            #[cfg(test)]
            let builder = builder
                .incognito(true)
                .data_directory(
                    std::env::temp_dir().join(format!("nose-pet-{}", uuid::Uuid::new_v4())),
                )
                .initialization_script(
                    r#"window.addEventListener('DOMContentLoaded',()=>setTimeout(()=>{
                const stage=document.querySelector('.edgePet .mascot.nose')?'passed':'pet missing';
                window.__TAURI_INTERNALS__.invoke('report',{stage});
              },600));"#,
                );
            builder.build().map_err(|_| "build")?
        }
    };
    if pet.set_ignore_cursor_events(true).is_err()
        || pet.set_position(pos).is_err()
        || (!cfg!(test) && pet.show().is_err())
    {
        let _ = pet.destroy();
        return Err("display");
    }
    Ok(())
}
