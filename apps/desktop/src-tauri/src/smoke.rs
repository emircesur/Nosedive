//! Native smoke test with an invisible, isolated WebView2 profile and no cloud handlers.
use super::*;
use tauri::{WebviewUrl, WebviewWindowBuilder};

struct TestHome(std::path::PathBuf);
#[tauri::command]
fn profile(
    home: tauri::State<'_, TestHome>,
    role: String,
    name: String,
    save: Option<String>,
) -> Result<String, &'static str> {
    nose::file(&home.0, &role, &name, save)
}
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
    await until(".room .mascot.nose");
    await click(".dock button:first-child");
    await click(".examples button");
    await until("main.result");
    const response=get("section.result p").innerText;
    if(!response.includes("scroll")||!response.includes("Önizlemede izin verildi")) throw Error("local preview");
    await click("header .icon");
    await click(".tabs button:nth-child(2)");
    const select=await until("select");
    if(select.options.length!==7) throw Error("API destinations");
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
    await until(".room .mascot.nose");
    if (document.querySelectorAll(".people .faces button").length !==1) throw Error("unexpected team");
    await click(".people .addBot");
    await click(".pickTeam button:nth-child(5)");
    await until(".room .mascot.echo");
    await click(".addBot");
    await click(".createTabs button:nth-child(2)");
    const bot=await until(".teamForm input");
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,"value").set.call(bot,"Mavi");
    bot.dispatchEvent(new Event("input",{bubbles:true}));
    if(get(".teamForm select"))throw Error("unexpected persona selector");
    const purpose=await until(".teamForm textarea");
    Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype,"value").set.call(purpose,"Toplantı notlarını özetle.");
    purpose.dispatchEvent(new Event("input",{bubbles:true}));
    await click(".teamForm .primary:enabled");
    await until(".room .mascot.custom");
    const file=name=>window.__TAURI_INTERNALS__.invoke("profile",{role:localStorage.role,name,save:null});
    if((await file("heart.md"))!=="Toplantı notlarını özetle."||(await file("memory.md"))!=="")throw Error("bot purpose not saved");
    await click(".scheduleLink");
    await click(".newJob");
    await until(".agenda input[type=datetime-local]");
    await click(".sheet .dismiss");
    await click(".people .faces button:nth-child(2)");
    await click(".toggleScene");
    if(get(".habitat"))throw Error("scenery still visible");
    await click(".toggleScene");
    await until(".habitat");
    await click(".details .decisionLink");
    await until("select[aria-label=Decision]");
    await click(".sheet .dismiss");
    await click(".dock button:nth-child(2)");
    await click(".dock button:nth-child(4)");
    await click(".tabs button:nth-child(4)");
    const options=await until(".soundSettings");
    if(options.querySelectorAll("select").length<3)throw Error("missing speech options");
    await window.__TAURI_INTERNALS__.invoke("note_show",{text:"Stokta yok:\n- Yedikuleli Mansur",tr:true});
    return;
  }catch(e){stage=String(e.message||e)}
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
        .manage(note::Note::default())
        .invoke_handler(tauri::generate_handler![
            preview,
            report,
            profile,
            pet::edge_pet,
            note::note_show,
            note::note_text,
            note::note_fit,
            note::note_close,
            control::supports_live
        ])
        .setup(|app| {
            let data =
                std::env::temp_dir().join(format!("nosedive-smoke-{}", uuid::Uuid::new_v4()));
            std::fs::create_dir_all(&data)?;
            use tauri::Manager;
            app.manage(TestHome(data.clone()));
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
