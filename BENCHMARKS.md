# Offline measurements · 2026-12-18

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

The OpenDive ten-task model comparison requires a common configured model and visual fixture client. It has not been measured. Startup to tray, idle memory, overlay latency, speech and GPU capture remain unmeasured.
