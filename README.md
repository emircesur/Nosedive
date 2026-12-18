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

## Progress

M1 includes desktop diagnostics, the [source review](docs/research.md), streaming parser, English and Turkish shortcuts, safety review, local capture, offline demo, timing records, replay and a measured fixture. Desktop control, speech, remote nodes and Android are planned. No speed or parity claim has been established.

See the [design decisions](docs/adr), [credits](THIRD_PARTY_NOTICES.md) and [MIT license](LICENSE).
