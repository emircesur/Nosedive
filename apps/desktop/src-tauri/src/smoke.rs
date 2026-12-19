//! Native smoke test with an invisible, isolated WebView2 profile and no cloud handlers.
use super::*;
use tauri::{WebviewUrl, WebviewWindowBuilder};

#[tauri::command]
fn report(app: tauri::AppHandle, stage: String) {
    eprintln!("WebView2 check: {stage}");
    app.exit(if stage == "passed" { 0 } else { 2 });
}

const CHECK: &str = r#"
window.addEventListener("DOMContentLoaded", async ()=>{
  const wait=ms=>new Promise(resolve=>setTimeout(resolve,ms));
  const get=selector=>document.querySelector(selector);
  async function until(selector){
    for(let i=0;i<100;i++){
      if(get(selector))return get(selector);
      await wait(40);
    }
    throw Error(selector);
  }
  const click=async selector=>{(await until(selector)).click();await wait(80)};
  let stage="passed";
  try {
    await until(".notice .primary:disabled");
    if(document.documentElement.lang!=="tr")await click("header .lang");
    await click(".notice input");
    await click(".notice .primary:enabled");
    await click(".examples button");
    await until("main.result");
    const response=get("section.result p").innerText;
    if(!response.includes("scroll")||!response.includes("Önizlemede izin verildi")) throw Error("local preview");
    await click("header .icon");
    await click(".tabs button:nth-child(2)");
    const select=await until("select");
    if(select.options.length!==6) throw Error("API destinations");
    const secret=get("input[type=password]");
    secret.value="example";
    select.value="mimo-ams";
    select.dispatchEvent(new Event("change",{bubbles:true}));
    await wait(120);
    if(secret.value||!get(".keySettings p").innerText.includes("Avrupa")) throw Error("plan change");
    await click(".tabs button:nth-child(3)");
    if(!get(".prefs input:checked"))throw Error("compact MCP");
    await click(".tabs button:nth-child(5)");
    if(!get(".prefs").innerText.includes("127.0.0.1:11434"))throw Error("local route");
    if(get(".tabs").scrollWidth>get(".tabs").clientWidth+1) throw Error("settings overflow");
    await click("header .icon");
    await click(".liveButton");
    if(!get(".live nav button[aria-pressed=true]"))throw Error("control modes");
    await click(".live nav button:nth-child(3)");
    if(!get(".live .primary:disabled"))throw Error("Drive lacks opt-in");
    if(get(".live").scrollWidth>get(".live").clientWidth+1)throw Error("control overflow");
    await click(".live input[type=checkbox]");
    if(!get(".live .primary:enabled"))throw Error("Drive opt-in did not unlock selection");
    await click(".live nav button:nth-child(2)");
    await click(".live nav button:nth-child(3)");
    if(!get(".live .primary:disabled"))throw Error("Drive opt-in leaked between modes");
    await click("header .icon");
    await until(".composer");
    await click(".dock button:nth-child(2)");
    await until(".mascot.sage");
    await until(".mascot.echo");
    await click(".people .faces button:nth-child(4)");
    await until(".room .mascot.poppy");
    await click(".people .faces button:nth-child(5)");
    await until(".room .mascot.echo");
    await click(".details .decisionLink");
    await until("select[aria-label=Decision]");
    await click(".sheet .dismiss");
    await click(".dock button:nth-child(2)");
    await click(".dock button:nth-child(4)");
    await click(".tabs button:nth-child(4)");
    const options=await until(".soundSettings");
    if(options.querySelectorAll("select").length<3)throw Error("missing speech options");
  }catch(e){stage=e.message}
  await window.__TAURI_INTERNALS__.invoke("report",{stage});
});
"#;

#[test]
#[ignore = "Requires WebView2 on a Windows desktop and a built frontend"]
fn hidden_webview() {
    let mut context = tauri::generate_context!();
    context.config_mut().app.windows.clear();
    let app = tauri::Builder::default()
        .any_thread()
        .manage(Mutex::new(InstantCommands::default()))
        .invoke_handler(tauri::generate_handler![
            preview,
            report,
            control::supports_live
        ])
        .setup(|app| {
            let data =
                std::env::temp_dir().join(format!("nosedive-smoke-{}", uuid::Uuid::new_v4()));
            std::fs::create_dir_all(&data)?;
            WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
                .inner_size(544., 558.)
                .visible(false)
                .data_directory(data)
                .incognito(true)
                .initialization_script(CHECK)
                .build()?;
            let quit = app.handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(30));
                quit.exit(3);
            });
            Ok(())
        })
        .build(context)
        .unwrap();
    assert_eq!(app.run_return(|_, _| {}), 0);
}
