# Nose and connected devices

Read the [risk notice](../DISCLAIMER.md) before starting. Both applications open in preview. Allowing speech, pairing a phone or connecting a model grants no desktop input permission.

## Choose a companion

Nose greets you in a new installation. Press **+** to add a built-in companion or create one. Pick a shape and color, name the bot and describe what it should do. That description initializes its own `heart.md`. You can hide the animated scene. On Windows, an optional click-through companion can appear at the screen edge during a task.

Dash gives practical answers. Pip keeps them short. Sage teaches one step at a time. Poppy suggests ideas. Echo prioritizes tasks. Open **Nose → Profile & memory**. On smaller screens open the details panel in the chat header. Activity shows the most recent events for your current character in this session. Edit one file at a time, save, and keep secrets out of both files.

- `heart.md` describes the character's job and style. Editing this file never grants permission or schedules work.
- `memory.md` contains the notes you choose to keep. The bot does not write this file.
- Each file is plain UTF-8, up to 4096 bytes. On Windows look in `%LOCALAPPDATA%\dev.nosedive.desktop\nose\<profile>`. Android uses the app's private files directory. Devices have separate files.
- Local Ollama chat includes profile notes when they fit in the prompt budget. Android requires an additional toggle to include them with PC chat, which goes to the model selected on the PC, cloud models included. Cloud chat uses the built-in personality, recent conversation and the text you send. Cloud voice uses the built-in personality. Control, VPS and MCP never read these files.
- Closing the editor with unsaved text asks first. A double Escape still stops everything and discards the draft.
- Rename, restyle or delete a custom bot from **Name, look & delete**. Deleting removes its files, saved tasks and schedules on that device. Cancel any VPS schedule separately. Built-in companions can be hidden and keep their data. Nose always stays.
- In-session desktop chat threads are separated by character, route and model. Clear a thread to start over. Switching models keeps the previous thread in memory until the app exits.

## Speech

Choose Off, Answers or Answers & actions at first launch or in **Settings → Voice & motion**. These choices are saved per character. The mic stays off at startup unless you turned on [Hey Nose](windows-control.md#hey-nose). Actions use short status phrases. Speech cannot approve an action. An audio request can finish at the provider after local playback stops.

| Use | Local | Optional network |
| --- | --- | --- |
| Dictation | [Built-in Whisper](connections.md#voice), or your own server on port 8178 | OpenAI gpt-transcribe or Google Gemini |
| Read aloud | Windows installed voices or Kokoro-FastAPI, WAV at 127.0.0.1:8880 | OpenAI Realtime mini, receive-only audio |
| Live voice | The dictation choice above, the chat model you connected and Windows or Kokoro, alternating turns | OpenAI Live, Realtime or Gemini Live 1 |
| Android | On-device recognition on Android 12+ with a compatible engine, installed offline speech voices | Optional system provider, which may process voice or text remotely |

Connect a chat model, allow the microphone, and pick a local speech engine to use this voice chat. With a cloud model your words go to it as text. With Ollama the call stays on this computer. Start it in **Nose**. Local mode waits for about half a second of quiet, then transcribes and speaks a reply. Start talking to stop a reply, or turn that off before the call. Headphones help, since loud speakers can interrupt it too. Noise and missing language packs can affect detection. Kokoro presets here are English. Check the language of installed Windows voices before use.

For OpenAI audio enter an API project key separately. Eligible ChatGPT text access does not pay for these calls. [OpenAI Live](https://developers.openai.com/api/docs/guides/voice-webrtc) can incur charges during initialization. Enter a Google key on the Nose screen for [Gemini Live](https://ai.google.dev/gemini-api/docs/live). The WebSocket client uses the key in the connection URL. Keep diagnostics and traffic traces private. Use a restricted test key. No API keys ship with this project. Calls send microphone audio and use no camera, screen feed or automation tools. To act on a window by voice, use [live mode](windows-control.md#live-mode), which can also use [Gemini Live](windows-control.md#talk-through-gemini-live). Stop with the central button or leave the tab. Cloud calls end at the limit you choose, ten minutes by default. Local calls have no limit. The provider may end a call earlier.

## Local tasks on Windows

Select **Nose → Decision model**. This setting is independent of text chat. Local rules work without a model. The combined route tries an explicit local match first. A selected Ollama model, or your connected chat model, can propose one step from the current set of buttons and edits. This view uses no pictures. The model receives the goal, control geometry, button names and submitted steps. Never submit secrets.

1. Open **Nose → Task** with a disposable window in view. Try `type Elif > press Search` or `yaz Elif > bas Ara`. Rules need one editable field and a unique button name. Use the actual button label.
2. Save up to ten tasks per profile on this device if desired. Saved text is visible in local webview storage. Loading one only fills the form.
3. Start selection and move the pointer over the target window within three seconds. Review the highlighted control and any replacement, then decide whether to allow this one step.
4. Nosedive rechecks the target and reads the controls again after submission. It never reads an edit's value. A button that leaves the visible controls unchanged stops the run after about two seconds. Check the result yourself. No change in the accessibility tree can prove a business outcome.

Separate windows with `|` and finish a section with `check Label` or `doğrula Label` to look for one visible button. For example, `press Start > check Continue | type Elif > press Save > check Continue` requires two selections and three separate approvals. Use **Review next window** and choose the next target yourself. These structured commands use local rules. See [verification limits](windows-control.md#reviewed-tasks).

You can enter up to six sections. Each stays in one window and process, with at most six approved actions. Each observation visits up to 160 nodes and considers up to 24 controls. Password controls are excluded. Inaccessible trees, covered controls, popups and applications with separate renderer processes may stop the task. Double Escape cancels pending work. External services, phone chat and persona files cannot approve controls.

## Schedule on this device

Open **Schedule** for the selected bot. Give the task a title, details, an action and a local date and time. Choose once, daily or weekly. The app shows due items while open or when you return. Start a review to run the task. Mark an occurrence done or advance to the next one explicitly. Missed intervals are skipped when advancing. Closing the app stops local reminders. No local timer grants input permission.

The schedule stays in plain text on that device. On Windows the steps field supplies the command. Details are notes for you. On Android, details can supply a query, shared text or the title of a calendar draft.

## Android and USB

Build the frontend, set ANDROID_HOME and JAVA_HOME, then run `./scripts/build-android.ps1` from PowerShell with JDK 21, Android platform 35 and build tools 36.0.0. This creates a development APK and a local debug signing key under target/android. Do not distribute the key. The APK is a prototype, with no Play signing or updater.

1. On a trusted computer authorize USB debugging. Select **Devices → Android** on Windows and run `adb reverse tcp:17846 tcp:17846` for the intended device. With multiple devices use `adb -s SERIAL reverse tcp:17846 tcp:17846`. See [Android reverse forwarding](https://developer.android.com/develop/ui/views/layout/webapps/access-local-server).
2. If a model is connected, explicitly enable phone chat before creating the pairing code to share that model. Otherwise the bridge handles previews only.
3. Enter the eight digits on the phone within two minutes. Five incorrect guesses invalidate the code. One in-memory token lasts up to 20 minutes. The local socket listens on loopback only. Use trusted endpoints. Other local processes can access forwarded ports.
4. Submit a command for preview, or switch to Nose chat when permitted. Only submitted text, optional recent context and explicitly shared profile information cross the bridge. Raw voice stays out of the bridge. USB cannot drive Windows.
5. Disconnect, remove the mapping with `adb reverse --remove tcp:17846` and revoke debugging access when finished.

After native confirmation, Nose can open Wi-Fi or sound settings, today's calendar, a calendar draft, a map query, web search or the Android text sharing sheet. Support depends on installed apps. Review the receiving app before saving or sending anything. Nose has no Android accessibility permission to operate arbitrary interfaces.

## Limited VPS worker

A trusted operator can install `apps/vps/nosedive-worker` on a Linux host with Python 3 as an executable named `nosedive-worker` on the remote PATH. Use a dedicated unprivileged account, a restricted SSH key and a known host key verified independently. Configure a trusted Windows OpenSSH host alias. The client uses noninteractive authentication and strict host key checking.

Grant only required operations in `~/.nosedive/allow` on the server, one grant per line. For example, `dash.status` permits a disk space query and `sage.report` permits saving one disk usage report under `~/.nosedive/reports`. No file means no grants. Remove a grant to revoke it for future requests. Review the host, character and operation in **Devices → VPS**. Only an explicit one-time approval starts SSH. If the connection drops, check the server before retrying.

For a scheduled disk report, grant both `nose.schedule` and `nose.report` on separate lines, replacing `nose` with the exact bot ID shown in **Devices → VPS**. Use the same account to run the worker once a minute from cron. Substitute the actual executable path.

```cron
* * * * * /absolute/path/to/nosedive-worker --tick
```

Scheduling replaces that bot's previous entry in `~/.nosedive/tasks.sqlite3`. Inspect or cancel it from **Devices → VPS**. The worker checks both grants on every tick and writes at most one due report per bot. Revoking a grant pauses execution. Cancel the entry before restoring permissions if it should never run again. Daily and weekly intervals are fixed at 24 and 168 hours from the chosen start. Reports continue when the PC is off if the server timer is running. The worker has no browser, desktop or arbitrary command support. Run `python apps/vps/test_worker.py` to exercise reports and scheduling in a temporary directory.
