# Nosedive

> [!WARNING]
> **Use at your own risk. By using Nosedive you accept the [risk and liability notice](DISCLAIMER.md).**
> You are responsible for the instructions you give, the permissions you grant and the consequences of running the software. Nosedive is provided **as is, without warranty**. To the fullest extent permitted by applicable law, the authors, contributors and copyright holders accept **no liability** for claims, losses or damages arising from its use. If you do not agree, do not use it.

**Talk, it clicks.** An open-source Rust desktop assistant in development.

## Try it locally

Install stable Rust with Cargo. Run these from the repository root.

```sh
cargo run --release -- doctor
cargo run --release -- doctor --json --output readiness.json
```

The doctor checks local capabilities. Its JSON report contains OS, CPU architecture and tool availability only. Use a fresh path for each report. It never requests a screenshot, sends input or connects to a service.

## Build and test

```sh
cargo build --locked --workspace --release
cargo test --locked --workspace
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo deny check
```

Install the last tool separately with `cargo install --locked cargo-deny`. Desktop CI targets Windows, macOS and Linux.

## Progress

M0 includes the workspace, diagnostics, desktop CI and [source review](docs/research.md). Next comes an offline command loop and measured fixture. Desktop control, speech, remote nodes and Android are planned. No speed or parity claim has been established.

See the [design decisions](docs/adr), [credits](THIRD_PARTY_NOTICES.md) and [MIT license](LICENSE).
