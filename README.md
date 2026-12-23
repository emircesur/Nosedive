<p align="center"><img src="docs/media/hero-en.png" alt="Nosedive. Say it. See it. Approve it." width="100%"></p>

<p align="center">
  <a href="https://github.com/emircesur/Nosedive/releases"><img src="https://img.shields.io/github/v/release/emircesur/Nosedive?style=flat-square&color=077652&label=release" alt="Latest release"></a>
  <a href="https://github.com/emircesur/Nosedive/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/emircesur/Nosedive/ci.yml?branch=main&style=flat-square&label=build" alt="Build status"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-077652?style=flat-square" alt="MIT license"></a>
  <img src="https://img.shields.io/badge/Rust-Tauri%202-073b2b?style=flat-square" alt="Rust and Tauri 2">
</p>

<p align="center"><b>English</b> · <a href="README.tr.md">Türkçe</a></p>

<p align="center">
  <a href="https://github.com/emircesur/Nosedive/releases"><b>Download for Windows</b></a> ·
  <a href="#quick-start">Quick start</a> ·
  <a href="docs/windows-control.md">Windows control</a> ·
  <a href="docs/safety.md">Safety</a>
</p>

Nosedive is an open-source desktop assistant built with Rust. Type or say a task in English or Turkish. It marks the button or field it wants to use, and acts only after you allow that one step.

> [!WARNING]
> **Nosedive can press real buttons and replace real text. Use it at your own risk.** It comes as is, without warranty, and you are responsible for what you approve. Using it means you accept the [risk and liability notice](DISCLAIMER.md).

## See a dive

<p align="center"><img src="docs/media/dive-windows.gif" alt="A task runs across two test windows, with a review before every action" width="820"></p>

One task, two windows, a review before every action. This is a slowed recording of a Windows test with disposable forms and the Turkish interface. Test code gave the approvals. [Watch the MP4](docs/media/dive-windows.mp4).

```text
press Start > check Continue | type Elif > press Save > check Continue
```

`>` separates steps, `|` moves to the next window and `check` looks for a visible button at the end.

## Talk to a window

<p align="center"><img src="docs/media/live-en.png" alt="Live mode counting down, asking for approval and answering a research question" width="820"></p>

Open **Live**, start it on the whole computer or in one window, and speak or type: "scroll down", "press Search", "type Elif", "search for desk lamps here", "research solar panels". Scrolling runs at once. Pressing and typing wait a second, or not at all if you choose **Fast**, so you can say "stop". Sending asks first. You can change this, also per app. **Deleting and paying always ask.**

The strip at the top stays small and you can type into it at any time. Answers appear on a card in an empty corner of the page.

<p align="center"><img src="docs/media/card-en.png" alt="The small strip with a typed question and the answer on a card beside the list" width="820"></p>

Give it a whole task such as "make the title bold and save" and keep talking to correct it while it works. Tasks use the model you connect: ChatGPT, Claude, Gemini, DeepSeek, MiMo or a local one through Ollama. A model that takes pictures also sees the window, so it can click and drag where buttons have no readable names, as in many editors. [What it sees](docs/windows-control.md#looking-at-the-screen).

<p align="center"><img src="docs/media/pointer-en.png" alt="The green pointer in each of its states" width="820"></p>

A green pointer flies to each target and shows every click, so you always see what happens. It never gets in the way of your own mouse.

Approve with a click or by voice. Talk through the built-in Whisper, which needs one download and no server, or let [Gemini Live](docs/windows-control.md#talk-through-gemini-live) listen and answer with your own key. Say "Hey Nose" to start without touching anything, run saved steps with one sentence, say "undo" to take the last one back, and keep research answers as notes.

Move the mouse and Nosedive lets go. Prefer to keep working next to it? Turn on **Work together**. [All commands and settings](docs/windows-control.md#live-mode).

## Dock it to the top

<p align="center"><img src="docs/media/dock-en.png" alt="The top dock during a review and during a chat" width="820"></p>

Dock Nosedive to the top of the screen while a task runs. Type there, or hold the microphone and talk. Your words, the reply, the current step and its approval all appear in the strip. Dictation only fills in the steps. Starting and approving stay with you. Collapse the strip when it covers something you need.

## What it does

| | |
|---|---|
| **Acts while you talk** | Live mode presses, types, scrolls, opens apps and researches the web, on the whole computer or in one window. |
| **Runs reviewed tasks** | Up to six windows with six actions each. Every action in a task needs its own approval. |
| **Understands Turkish and English** | Local rules handle everyday commands without a model or an account. |
| **Chats on your terms** | Local models through Ollama, or ChatGPT, Claude, Gemini, DeepSeek and MiMo when you choose them. Keys can come from [a `.env` file](docs/connections.md#saved-keys). |
| **Listens and speaks** | Hold a key in any window to talk, and interrupt replies by speaking. Built-in Whisper that works offline, or an optional cloud voice. |
| **Has a team** | Nose, Dash, Pip, Sage, Poppy, Echo and the bots you design, each with its own notes and schedule. |
| **Connects to other tools** | MCP server with synthetic previews, an Android companion over USB and a small VPS worker. |

<p align="center"><img src="docs/media/chat-en.png" alt="Chat with Echo, the planner" width="820"></p>

<p align="center"><sub>App screenshots use sample data.</sub></p>

## Quick start

1. Download `Nosedive-Windows-x64.zip` from [Releases](https://github.com/emircesur/Nosedive/releases) and extract the whole folder.
2. Run `nosedive-desktop.exe`. It needs Windows x64 with WebView2.
3. In **Assistant**, open **Control** and try **Guide** on an empty document. It only marks the target.

The build is unsigned, so Windows SmartScreen may warn. Compare the ZIP with its `.sha256` file first:

```powershell
Get-FileHash .\Nosedive-Windows-x64.zip -Algorithm SHA256
```

New versions show up as **Update** in the title bar. One click installs them and opens the app again. Turn the check off in **Settings → Version**.

For chat and live mode without the cloud, start [Ollama](https://ollama.com) and pick a model in **Settings → Ollama**. See [connections](docs/connections.md) for the other options and what they cost.

## You stay in control

A task asks before each step:

```mermaid
flowchart LR
  A[Type or say it] --> B[Pick the window]
  B --> C[See the target]
  C --> D{Allow once?}
  D -- Yes --> E[Check again, then act]
  E --> F[Read the window again]
  F --> C
  D -- "No, or 15 s" --> G[Stop]
```

- **One approval, one action.** Outside live mode every action asks. An approval is never reused.
- **Escape twice stops everything**, from any window. A finished click cannot be undone.
- **Password fields are refused.** Multi-step tasks also skip buttons labeled delete, pay or send, in both languages.
- **Local by default.** Text goes to a cloud service only after you select that route.

Read the [safety rules](docs/safety.md) and [data flow](docs/privacy.md).

## Build it with Cargo

You need stable Rust. The command line runs an offline preview and sends no input.

```sh
cargo run --release -- run "scroll down"
```

The desktop app also needs Node 24, the MSVC build tools and WebView2. Run these on Windows:

```sh
npm ci --prefix apps/desktop
npm --prefix apps/desktop run build
cargo build --release --locked --workspace
cargo build --release --locked --manifest-path apps/desktop/src-tauri/Cargo.toml
python scripts/package-windows.py
```

The package lands in `target/packages`. See [development](docs/development.md) for tests, Linux packages and releases.

## Where it stands

| Platform | Status |
|---|---|
| Windows x64 | Preview, with reviewed control |
| Android | Development companion, built from source |
| macOS and Linux | Command-line preview, no desktop control yet |

## Learn more

[Nose and devices](docs/nose.md) · [Windows control](docs/windows-control.md) · [Connections](docs/connections.md) · [Commands](docs/commands.md) · [Measurements](BENCHMARKS.md) · [Research](docs/research.md) · [Design decisions](docs/adr) · [Changelog](CHANGELOG.md)

[MIT license](LICENSE) · [Third-party credits](THIRD_PARTY_NOTICES.md)
