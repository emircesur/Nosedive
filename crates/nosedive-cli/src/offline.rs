use clap::Args;
use nosedive_bench::{SCENARIOS, Sample, measure, percentiles};
use nosedive_brain::{Event, FIXTURE, Session, demo};
use nosedive_capture::{Capture, Ring, Source};
use nosedive_core::command::{Command, Lines};
use nosedive_safety::{Decision, Mode, Scene};
use std::{
    error::Error,
    fs::File,
    io::{self, BufRead, BufReader, Read, Write},
    path::PathBuf,
    time::{Duration, Instant},
};
type Result<T> = std::result::Result<T, Box<dyn Error>>;

#[derive(Args)]
pub struct Run {
    /// An English or Turkish shortcut, or an explicit command. Defaults to the demo.
    #[arg(conflicts_with = "stdin")]
    request: Option<String>,
    /// Read newline-delimited planner commands from stdin.
    #[arg(long)]
    stdin: bool,
    /// Preview just explanations and annotations. All control operations are denied.
    #[arg(long)]
    guide: bool,
    /// Explicitly capture a local display by index. Close sensitive content first.
    #[arg(long, conflicts_with = "window")]
    display: Option<usize>,
    /// Explicitly capture a window by numeric OS ID. No display fallback.
    #[arg(long)]
    window: Option<u32>,
    /// Number of local screen samples, 100 ms apart.
    #[arg(long,default_value_t=1,value_parser=clap::value_parser!(u32).range(1..=120))]
    frames: u32,
    /// Write only timing, action category and decision to a new JSONL file.
    #[arg(long)]
    log: Option<PathBuf>,
}

fn show(event: &Event) {
    println!(
        "{:02}  {:<12} {:<19} {:>9.3} ms",
        event.step,
        event.verb,
        match event.decision {
            Decision::Allow => "Preview",
            Decision::Confirm => "Approval required",
            Decision::Deny => "Blocked",
        },
        event.clocks.done as f64 / 1e6
    );
}
pub fn run(options: Run) -> Result<()> {
    let source = options
        .display
        .map(Source::Display)
        .or(options.window.map(Source::Window));
    if options.frames > 1 && source.is_none() {
        return Err("choose --display or --window for multiple frames".into());
    }
    let mut log = options.log.map(File::create_new).transpose()?;
    let mut scene = FIXTURE;
    println!(
        "{} · Offline · No input will be sent",
        if options.guide { "Guide" } else { "Dry-run" }
    );
    if let Some(source) = source {
        eprintln!("Screen → local memory only");
        let capture = Capture::open(source)?;
        let mut ring = Ring::default();
        for i in 0..options.frames {
            if i > 0 {
                std::thread::sleep(Duration::from_millis(100))
            }
            let now = Instant::now();
            if capture.next(&mut ring)? {
                let frame = ring.latest().ok_or("no frame")?;
                scene = Scene::empty(frame.size.0, frame.size.1);
                println!(
                    "Frame {} · {}×{} → {}×{} · {} bytes · {:.3} ms",
                    frame.timestamp_ms,
                    frame.original.0,
                    frame.original.1,
                    frame.size.0,
                    frame.size.1,
                    frame.encoded_size(),
                    now.elapsed().as_secs_f64() * 1000.0
                );
            }
        }
    } else {
        println!("Using synthetic search window")
    }
    let mut session = Session::new(
        if options.guide {
            Mode::Guide
        } else {
            Mode::DryRun
        },
        scene,
    );
    let cmd = options
        .request
        .as_deref()
        .map(|s| session.parse(s))
        .transpose()?;
    let mut emit = |cmd: Command| {
        let event = session.preview(&cmd);
        show(&event);
        if event.decision != Decision::Deny {
            for target in cmd.targets().into_iter().flatten() {
                println!("    → {target:?}")
            }
            if let Command::Scroll(x, y) = cmd {
                println!("    Δ ({x}, {y})")
            }
        }
        if let Some(out) = &mut log {
            serde_json::to_writer(&mut *out, &event).map_err(|_| "cannot write event")?;
            writeln!(out).map_err(|_| "cannot write event")?;
        }
        Ok(())
    };
    if options.stdin {
        let mut input = io::stdin().lock();
        let mut parser = Lines::default();
        let mut buf = [0; 1024];
        loop {
            let n = input.read(&mut buf)?;
            if n == 0 {
                break;
            }
            parser.feed(&buf[..n], &mut emit)?;
        }
        parser.finish(emit)?;
    } else if let Some(cmd) = cmd {
        emit(cmd)?
    } else if source.is_some() {
        emit(Command::Inspect(None))?;
        let (x, y) = ((scene.width / 2) as u16, (scene.height / 2) as u16);
        emit(Command::Aim(
            nosedive_core::command::Gesture::Point,
            nosedive_core::command::Target::Pixel(x, y),
        ))?;
    } else {
        demo(emit)?
    }
    println!("Preview complete · Nothing executed");
    Ok(())
}

pub fn replay(path: PathBuf) -> Result<()> {
    let mut file = BufReader::new(File::open(path)?);
    let mut line = String::new();
    let mut step = 1;
    while (&mut file).take(1026).read_line(&mut line)? > 0 {
        let event = Event::decode(line.trim_end_matches(['\r', '\n']))?;
        if event.step != step {
            return Err("out-of-order trace".into());
        }
        show(&event);
        line.clear();
        step += 1;
    }
    if step == 1 {
        return Err("empty trace".into());
    }
    Ok(())
}

#[derive(Args)]
pub struct Bench {
    /// Runs per scenario.
    #[arg(long,default_value_t=20,value_parser=clap::value_parser!(u32).range(1..=500))]
    runs: u32,
    /// Save raw samples to a new JSONL file.
    #[arg(long)]
    output: Option<PathBuf>,
    /// Fail if any action acknowledgement p50 is over 110% of this JSONL baseline.
    #[arg(long)]
    baseline: Option<PathBuf>,
}

pub fn bench(opts: Bench) -> Result<()> {
    let mut out = opts.output.map(File::create_new).transpose()?;
    let baseline = if let Some(path) = opts.baseline {
        let mut rows = Vec::new();
        for line in BufReader::new(File::open(path)?).lines() {
            let row: Sample = serde_json::from_str(&line?)?;
            if !row.ok || row.fixture_ms != 20 {
                return Err("incompatible benchmark".into());
            }
            rows.push(row)
        }
        Some(rows)
    } else {
        None
    };
    println!(
        "20 ms fixture · p50 / p95 · milliseconds\nScenario   First response       Dispatch        Passed"
    );
    let mut failed = false;
    for name in SCENARIOS {
        let mut data = Vec::new();
        for run in 1..=opts.runs {
            let sample = measure(name, run, Duration::from_millis(20))?;
            if let Some(file) = &mut out {
                serde_json::to_writer(&mut *file, &sample)?;
                writeln!(file)?
            }
            data.push(sample);
        }
        let ok = data.iter().filter(|r| r.ok).count();
        let [a, b] = percentiles(data.iter().map(|s| s.first_ns)).ok_or("no runs")?;
        let [c, d] = percentiles(data.iter().map(|s| s.dispatch_ns)).ok_or("no runs")?;
        let ms = |v: u64| v as f64 / 1e6;
        println!(
            "{name:<9} {:>7.3} / {:>7.3}   {:>7.4} / {:>7.4}    {ok}/{}",
            ms(a),
            ms(b),
            ms(c),
            ms(d),
            opts.runs
        );
        failed |= ok != data.len();
        if let Some(rows) = &baseline {
            let [base, _] = percentiles(
                rows.iter()
                    .filter(|s| s.scenario == name)
                    .map(|s| s.first_ns),
            )
            .ok_or("missing baseline")?;
            if name != "answer" && a as f64 > base as f64 * 1.10 {
                eprintln!("{name} exceeds the p50 budget");
                failed = true;
            }
        }
    }
    if failed {
        Err("benchmark check failed".into())
    } else {
        Ok(())
    }
}
