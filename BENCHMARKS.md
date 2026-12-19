# Shared workload measurements · 2026-12-18

Windows 11 build 26320 on an Intel Core i7-12700H with an RTX 4070 Laptop GPU (8 GB). Run `python benchmarks/report.py` to recompute nearest-rank p50 / p95 in milliseconds. Times refer to successful trials. Separate batches shared a development machine with other processes. These results cover synthetic tasks and cannot establish general desktop or speech latency.

## Freefall client, same audio and fixture

Both first passes succeeded on 100/100 runs. Nosedive had lower first-action or answer medians in all five scenarios. It finished three tasks sooner. It initially took longer to finish the click and search tasks. We added exact role and label resolution, then repeated just those two scenarios (40/40). The table keeps both rounds visible.

| Task | Freefall first | Nosedive first | Freefall done | Nosedive done | Nosedive retest first | Nosedive retest done |
|---|---:|---:|---:|---:|---:|---:|
| Answer | 82 / 97 | 70 / 81 | 140 / 164 | 100 / 111 | — | — |
| Click | 60 / 80 | 57 / 71 | 223 / 244 | 272 / 295 | 31 / 32 | 192 / 203 |
| Find | 64 / 81 | 27 / 29 | 1572 / 1593 | 184 / 193 | — | — |
| Scroll | 70 / 83 | 28 / 30 | 234 / 249 | 185 / 191 | — | — |
| Search | 71 / 98 | 55 / 62 | 235 / 272 | 328 / 348 | 32 / 33 | 227 / 236 |

Each cell covers 20 runs. The 8 ms search median difference in the retest needs independent replication. The timed first feedback event is the receipt of a status label or similar signal. Nosedive's median was 1 ms in the initial pass and 1–2 ms in the retest. Freefall's range across scenarios was 5–45 ms. Neither measures a rendered pixel. Times are differences from the endpoint in each row, using the client's rounded millisecond clocks. The 20 ms serial acknowledgement alone exceeds the 6 ms scroll target.

The [same upstream client](https://github.com/walidboulanouar/freefall/blob/67d375713405aab12cea4bc5eadab121d822af71/scripts/bench_speed.py) ran both implementations with original PCM clips, 40 ms packets, local WebSockets, 872×576 fixture frames, simulated accessibility data, 20 ms execution, 150 ms rendering and automatic approval. Speech recognition and initial model delay were scripted at zero. Nosedive's [Python adapter](benchmarks/freefall.py) acknowledges receipt of the audio endpoint, feeds the transcript and scripted model stream (7 characters, 10 ms cadence) into Rust, waits for command acknowledgements and changed frames, then lets the client check the resulting state. The instant path skips the scripted model for recognized requests. Matching a unique button or field by its accessibility label now avoids a second planning turn. This optimization covers a limited English grammar and still uses the review gate. The adapter runs only in the benchmark. No real voice service, desktop input or human review was timed.

[Freefall raw](benchmarks/freefall-windows.jsonl) · [Nosedive first pass](benchmarks/nosedive-wire.jsonl) · [Nosedive role resolution](benchmarks/nosedive-resolved.jsonl)

Build the example and run with the upstream checkout's Python environment, including its Windows brain lockfile. Use fresh output paths. The reference invocation appears below.

```sh
cargo build --release --locked -p nosedive-bench --example fixture_bridge
python benchmarks/freefall.py /path/to/freefall target/release/examples/fixture_bridge initial.jsonl --no-resolution
python benchmarks/freefall.py /path/to/freefall target/release/examples/fixture_bridge retest.jsonl --scenario search --scenario click
```

## OpenDive visual fixture with a real local model

We ran [OpenDive at da283ed](https://github.com/elreco/opendive/tree/da283edac7f40ef04fe565f467a8d102e8bb4a37) and Nosedive in the upstream Electron renderer with the same local Ollama model and labels disabled. Ten tasks per batch required two correct clicks and a newly generated code from the resulting image. Both agents saw synthetic 900×600 images. Nosedive splits this workload's explicit English sequence into individual selections and a read, constraining model output at each stage. This is a workload-tuned test. The model has to locate targets and read the code. The harness supplies no answer key to the planner.

| Model and planner | Verified tasks | First click | Completion | Failure reasons |
|---|---:|---:|---:|---|
| qwen3-vl:2b-instruct · Nosedive | 20/20 | 761 / 1068 | 2605 / 3060 | — |
| qwen3-vl:2b-instruct · OpenDive | 0/20 | — | — | 12 provider errors, 8 unsupported actions |
| qwen3-vl:4b · Nosedive, pilot | 0/10 | — | — | 10 provider errors |
| qwen3-vl:4b · OpenDive, pilot | 0/10 | — | — | 10 provider errors |

There is no successful OpenDive completion time to compare. The 4B pilot preceded the revised planner. A separate interrupted development run and warmup were excluded. We saw repeated clicks during development, added sequence decomposition, then recorded the complete 2B run in OpenDive, Nosedive, Nosedive, OpenDive order. [All 60 scored attempts](benchmarks/vision-windows.jsonl) include failures.

Use Electron 45.7.0 from `npm ci` in the pinned checkout, Node 24.23 and Ollama 0.40.21. Start a local-only Ollama server at 127.0.0.1:17853 with cloud disabled. Pull `qwen3-vl:2b-instruct` (tested digest `afc393e3572c07db0bc84aa460d928a16c75f3fbb9ca9e0dccc4fbd2dafb573e`) and set `NOSEDIVE_BENCH_MODEL=qwen3-vl:2b-instruct`. Run each batch from this repository, replacing the last agent name as appropriate.

```sh
node /path/to/opendive/node_modules/electron/cli.js benchmarks/open.cjs /path/to/opendive target/release/examples/fixture_bridge 17853 nosedive 10
```

## Local model startup · single Windows samples

The [desktop Ollama test](apps/desktop/src-tauri/src/ollama.rs) uses an isolated server on port 17856, cloud disabled and the same local 2B Instruct model. Each timed run checks a streamed response to an arithmetic prompt and then previews a single point command. The first development probe answered 16 + 26 with 32. A revised general instruction to check arithmetic returned 42 on the same prompt. The initial failed correctness check is excluded from the timings below. Small models can still make mistakes.

| Run | Explicit preload | Completed streamed answer | Subsequent plan |
|---|---:|---:|---:|
| Load on first request | — | 9166.1973 ms | 91.1053 ms |
| Preload on model selection | 3005.2541 ms | 280.2892 ms | 88.2218 ms |

These are individual test observations on a shared machine, including other build activity. They are neither percentiles nor a controlled speedup estimate. The preload is an empty model request. Its cost can overlap typing time, and sending immediately can still wait for loading. The answer clock runs through receipt of the final message. No live microphone, subscription or real pointer input was used. [Reproduction steps](docs/connections.md#local-ollama).

## MCP catalog size

Using the independent Python MCP SDK 1.30.0, `python benchmarks/mcp_profiles.py target/release/nosedive.exe` checks both profiles and serializes the tools array with nulls removed, no whitespace and UTF-8 encoding. The standard five-tool catalog was 1373 bytes and the compact two-tool catalog was 553 bytes, a 59.7% reduction. This excludes discovery calls, responses, system instructions and model-specific tokenization. A smaller catalog may require another round trip.

## Initial in-process microbenchmark

Windows 11 build 26320, x86-64, Intel Core i7-12700H, 20 logical processors. Nosedive release build with Rust 1.99.0. Freefall 67d3757 on Python 3.14.11. Each row has 20 successful samples per implementation, in milliseconds, nearest-rank p50 / p95. No model or real device input.

| Scenario | Nosedive dispatch | Nosedive first response | Freefall endpoint to response |
|---|---:|---:|---:|
| Scroll down | 0.0025 / 0.0039 | 20.399 / 20.669 | 70 / 83 |
| Type in search field | 0.0050 / 0.0075 | 20.266 / 20.534 | 71 / 98 |
| Pixel click | 0.0028 / 0.0038 | 20.259 / 20.538 | 60 / 80 |
| Find shortcut | 0.0028 / 0.0045 | 20.407 / 20.669 | 64 / 81 |
| Scripted written answer | 0.0008 / 0.0029 | 0.001 / 0.003 | 82 / 97 |

**These pipelines have different workloads.** Nosedive starts at the in-process request boundary with a text shortcut or a scripted stream. It runs the parser, policy check, fixture-only positive review when needed, and a stateful search fixture. Each action waits 20 ms for its simulated acknowledgement. Search also clicks the button and verifies the result. The first response measures the first acknowledgement, or the written answer on the answer path. Dispatch stops just before the fixture accepts the first command. Timings exclude process startup, voice, transport, rendering, real application latency and human review. No production speed advantage has been established.

Freefall drives a simulated audio client over loopback, renders fixture frames and exercises its own planner and decision machinery with zero configured model delay. We subtract endpoint from action (or answer) **per sample** to remove the voiced-audio offset. The original published report uses a different time origin. The separate scroll objective of 6 / 10 ms release-to-ack cannot be reached with a serial 20 ms delay. We did not remove that delay from the response column.

## Reproduce

```sh
cargo run --release --locked -- bench --runs 20 --output local.jsonl
cargo run --release --locked -- bench --baseline benchmarks/windows.jsonl
```

[Raw event clocks in ns](benchmarks/windows.jsonl) · [Freefall clocks in ms](benchmarks/freefall-windows.jsonl). The latter projects the upstream result into one record per run with the six unmodified clocks, success and scenario identifiers. Sort each scenario by the desired duration and take the 10th and 19th values. Windows CI checks each action p50 against 110% of the committed Windows reference. This gate measures acknowledged latency. Written answers are sub-microsecond to microsecond scale and excluded from that gate.

In a separate checkout of [Freefall](https://github.com/walidboulanouar/freefall/tree/67d375713405aab12cea4bc5eadab121d822af71), with its hash-locked Windows environment and PYTHONPATH set to src, run the underlying bench-speed script.

```sh
python scripts/bench_speed.py --runs 20 --stt-ms 0 --ttft-ms 0 --decide-ms 0 --jitter 0 --endpoint release:0 --port 18973 --label windows
```

## Capture and outstanding measurements

Two opt-in screen samples on the same Windows system took 98.941 and 93.577 ms for capture, change detection, downscale from 1920×1080 to 1280×720 and JPEG (219614 and 218360 bytes). Run `nosedive run --guide --display 0 --frames 2` with non-sensitive content visible. Unchanged samples are suppressed. These are individual observations, far above the 8 ms goal. No screenshots were retained.

Startup to tray, idle memory, end-to-end overlay latency, real speech and GPU capture remain unmeasured.
