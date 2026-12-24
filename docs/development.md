# Development

## Command line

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

Read the [command reference](commands.md), [safety rules](safety.md), [data flow](privacy.md) and [measurements with raw samples](../BENCHMARKS.md).

## Build and test

On Ubuntu install `libpipewire-0.3-dev libxcb1-dev libxcb-randr0-dev libxcb-shm0-dev libxcb-xfixes0-dev libclang-dev libgbm-dev libwayland-dev libegl-dev`. Windows requires the MSVC build tools. The desktop app also compiles whisper.cpp, which needs CMake. Visual Studio brings one along. To leave it out, build the app with `--no-default-features --features custom-protocol`. macOS requires Xcode command line tools.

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

## Release a version

`python scripts/version.py` checks that all five manifests and `CHANGELOG.md` name the same version.

1. Raise the version in `Cargo.toml`, `apps/desktop/src-tauri/Cargo.toml`, `tauri.conf.json`, `package.json` and `AndroidManifest.xml`. Raise `versionCode` too. Refresh the lockfiles with `cargo update --workspace` in both Rust projects and `npm install --package-lock-only` in `apps/desktop`.
2. Describe the changes under a new heading in `CHANGELOG.md`. That section becomes the release notes.
3. Merge to `main`.
4. Create the tag `v` plus the version, for example `v0.3.0`, on `main`. Either push it with `git tag v0.3.0 && git push origin v0.3.0`, or open **Releases → Draft a new release**, type the tag and press **Publish release**.

The [Release workflow](../.github/workflows/release.yml) then tests, builds with Cargo, packages Windows x64 and publishes the release with the ZIP and its checksum. A tag that does not match the manifests stops it. Installed Windows copies offer the release as soon as its ZIP is attached, so keep the file names in `scripts/package-windows.py` and `src-tauri/src/update.rs` the same. Files must sit directly in the package folder. To build a package without a release, run the workflow by hand from the **Actions** tab.
