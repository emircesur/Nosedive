use clap::{Parser, Subcommand};
mod mcp;
mod offline;
use nosedive_core::{NOTICE, doctor};
use std::{error::Error, fs::OpenOptions, io::Write, path::PathBuf};

#[derive(Parser)]
#[command(name="nosedive", version, about="Nosedive • Local desktop assistant",before_help=NOTICE)]
struct Cli {
    #[command(subcommand)]
    command: Action,
}

#[derive(Subcommand)]
enum Action {
    /// Serve local, preview-only MCP tools on stdin and stdout.
    Mcp {
        /// Expose discovery and bounded batch previews instead of individual tools.
        #[arg(long)]
        compact: bool,
    },
    /// Preview commands offline without sending input.
    Run(offline::Run),
    /// List zero-based displays and scaling, without capturing pixels.
    Displays,
    /// Review a redacted JSONL trace without executing anything.
    Replay { file: PathBuf },
    /// Measure the five local fixture scenarios.
    Bench(offline::Bench),
    /// Report local capabilities without capturing a frame or sending input.
    Doctor {
        /// Print machine-readable JSON.
        #[arg(long)]
        json: bool,
        /// Create a new report file. Existing files are never overwritten.
        #[arg(long)]
        output: Option<PathBuf>,
    },
}

fn main() -> Result<(), Box<dyn Error>> {
    let cli = Cli::parse();
    eprintln!("{NOTICE}\n");
    match cli.command {
        Action::Mcp { compact } => mcp::serve(compact)?,
        Action::Run(options) => offline::run(options)?,
        Action::Displays => {
            for (i, (w, h, scale)) in nosedive_capture::displays()?.into_iter().enumerate() {
                println!("[{i}] {w} × {h} · {scale}×");
            }
        }
        Action::Replay { file } => offline::replay(file)?,
        Action::Bench(options) => offline::bench(options)?,
        Action::Doctor { json, output } => {
            let status = doctor();
            let body = serde_json::to_string_pretty(&status)?;
            if let Some(path) = output {
                writeln!(
                    OpenOptions::new().write(true).create_new(true).open(path)?,
                    "{body}"
                )?;
            }
            if json {
                println!("{body}");
            } else {
                println!(
                    "Nosedive {} · {} / {}",
                    status.version, status.system, status.arch
                );
                for check in status.checks {
                    println!(
                        "{} {} — {}",
                        if check.available { "[found]" } else { "[off]" },
                        check.component,
                        check.detail
                    );
                }
            }
        }
    }
    Ok(())
}
