# Nosedive

> [!WARNING]
> **Use at your own risk. By using Nosedive you accept the [risk and liability notice](DISCLAIMER.md).**
> You are responsible for the instructions you give, the permissions you grant and the consequences of running the software. Nosedive is provided **as is, without warranty**. To the fullest extent permitted by applicable law, the authors, contributors and copyright holders accept **no liability** for claims, losses or damages arising from its use. If you do not agree, do not use it.

An open-source desktop assistant built with Rust. English and Turkish commands open in preview. **The separate Windows Control panel can press real buttons, replace text and send mouse input after one-time approval.**

## Nose

Start with Nose. Use **+** to add Dash, Pip, Sage, Poppy or Echo, or [design your own bot](docs/media/create-bot.png). Describe its job in your own words. Each bot has its own editable `heart.md` and `memory.md`, voice preferences, decision route and tasks. [Set up schedules, Android, USB and the VPS worker](docs/nose.md).

## Watch a Windows Dive

[Watch the two-window test in MP4](docs/media/dive-windows.mp4). The left side shows disposable Win32 forms. The right side replays the recorded events in the application UI. The test supplied the approvals. Playback is slowed for readability and the marker illustrates the target. This example uses Windows UI Automation with no global mouse input.

```text
bas Başlat > doğrula Continue | yaz Elif > bas Kaydet > doğrula Continue
```

In the app you select each window and approve each action. The last step in each section checks for a visible button by name. See [Windows control](docs/windows-control.md) for limits and test instructions.

## Desktop preview

On Windows, open `nosedive-desktop.exe` with `nosedive.exe` beside it. Review the notice and try **Scroll down** or **Guide**. The companion moves beside the pointer during pending requests. **Connections → Voice & motion** lets you reduce motion or opt in to a locally installed Whisper server. Hold Ctrl+Space while focused for voice input. Press Escape twice to discard pending results.

**Connections** provides browser sign-in for eligible ChatGPT plans, separate API key access for Claude, DeepSeek and Xiaomi MiMo, and region-specific MiMo Token Plan access. Use the official Claude Code client for subscription login and attach Nosedive via MCP. In **Model**, enable **Preview plan** to check proposed commands against a synthetic form. Only the explicitly selected cloud route sends a prompt. See [setup, billing and privacy](docs/connections.md).

For local model access, start Ollama, open **Connections → Ollama** and select an installed model. No subscription is required.

Try [Windows Control](docs/windows-control.md) first in Guide, which marks the selected target. Background uses Windows accessibility for suitable buttons and fields. Drive can move the mouse, click a button or scroll. Keep the target visible. Review each selection, then allow it once or cancel. Double Escape stops pending selections. The window can [dock at the top of the screen](docs/windows-control.md#dock-at-the-top-of-the-screen) while a task runs, with typing and hold-to-talk. The CLI and ordinary plans stay in preview. Nose tasks can propose up to six actions per selected window. Every real operation needs separate approval.

Two stdio MCP profiles are available. Run `nosedive mcp` for five individual tools or `nosedive mcp --compact` for search and batch preview. Both use synthetic data only.

## Try it locally

Install stable Rust with Cargo. Run these from the repository root.

```sh
cargo run --release -- doctor
cargo run --release -- doctor --json --output readiness.json
cargo run --release -- run
cargo run --release -- run "aşağı kaydır"
cargo run --release -- run "click #3" --log preview.jsonl
cargo run --release -- replay preview.jsonl
cargo run --release -- bench
```

The doctor checks local capabilities. Its JSON report contains OS, CPU architecture and tool availability only. Use a fresh path for each report. It never requests a screenshot, sends input or connects to a service.

## Preview on screen

The default run plays an offline search demo. To try a local screen preview, first close sensitive content. List displays with `cargo run --release -- displays`, then run `cargo run --release -- run --guide --display 0`. The program uses the captured dimensions to point at the center in its text preview. It sends no mouse or keyboard input.

Read the [command reference](docs/commands.md), [safety rules](docs/safety.md), [data flow](docs/privacy.md) and [measurements with raw samples](BENCHMARKS.md).

## Build and test

On Ubuntu install `libpipewire-0.3-dev libxcb1-dev libxcb-randr0-dev libxcb-shm0-dev libxcb-xfixes0-dev libclang-dev libgbm-dev libwayland-dev libegl-dev`. Windows requires the MSVC build tools. macOS requires Xcode command line tools.

```sh
cargo build --locked --workspace --release
cargo test --locked --workspace
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo deny check
```

Install the last tool separately with `cargo install --locked cargo-deny`. Desktop CI targets Windows, macOS and Linux.

The Tauri app has its own lockfiles. A separate Windows CI job tests the VPS worker, builds the frontend and checks the desktop app. On Windows use Node 24, Rust with MSVC and WebView2. Build the frontend before the Rust executable.

```sh
npm ci --prefix apps/desktop
npm --prefix apps/desktop test
npm --prefix apps/desktop run build
cargo test --release --locked --manifest-path apps/desktop/src-tauri/Cargo.toml
cargo build --release --locked --manifest-path apps/desktop/src-tauri/Cargo.toml
```

The resulting GUI lives under `apps/desktop/src-tauri/target/release`. Build the workspace above and copy the CLI alongside the GUI before configuring MCP.

On Windows x64, run `python scripts/package-windows.py` after both release builds. It collects the binaries and notices, verifies the ZIP against the packaged files and writes a SHA-256 checksum in `target/packages`.

To run the Windows WebView2 integration test after building the frontend, use `cargo test --release --locked --manifest-path apps/desktop/src-tauri/Cargo.toml smoke::hidden_webview -- --ignored`. This test runs in an isolated profile with cloud handlers omitted. It checks the initial opt-in, a Turkish command through Rust, API selection and the default compact MCP checkbox.

## Progress

M1 includes desktop diagnostics, the [source review](docs/research.md), streaming parser, shortcuts, safety review, local capture, offline demo, timing records and replay. Windows includes a limited M2 backend and selected features from M3–M5. Android is available as a development companion. macOS and Linux desktop control and fully masked capture remain under development. This build has no installer or code signature.

See [shared workload measurements](BENCHMARKS.md) for Freefall and OpenDive results, failed trials and reproduction commands. The two updated tasks were retested separately. These results cover fixtures only.

See the [design decisions](docs/adr), [credits](THIRD_PARTY_NOTICES.md) and [MIT license](LICENSE).
