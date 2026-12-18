//! Command parsing, instant shortcuts and local readiness checks.
pub mod command;
pub mod instant;
use serde::Serialize;
use std::{env, path::Path};

pub const NOTICE: &str = "Use at your own risk. By using Nosedive you accept responsibility for your actions and their consequences. Provided as is, without warranty. Authors and contributors accept no liability to the fullest extent permitted by law. See DISCLAIMER.md and LICENSE.";

#[derive(Serialize)]
pub struct Check {
    pub component: &'static str,
    pub available: bool,
    pub detail: &'static str,
}

#[derive(Serialize)]
pub struct Readiness {
    pub version: &'static str,
    pub system: &'static str,
    pub arch: &'static str,
    pub checks: Vec<Check>,
}

pub fn on_path(tool: &str) -> bool {
    env::var_os("PATH").is_some_and(|paths| {
        env::split_paths(&paths).any(|dir| {
            Path::new(&dir)
                .join(format!("{tool}{}", env::consts::EXE_SUFFIX))
                .is_file()
        })
    })
}

pub fn doctor() -> Readiness {
    let adb = on_path("adb");
    let session = !cfg!(target_os = "linux")
        || ["DISPLAY", "WAYLAND_DISPLAY"]
            .iter()
            .any(|v| env::var_os(v).is_some_and(|value| !value.is_empty()));
    Readiness {
        version: env!("CARGO_PKG_VERSION"),
        system: env::consts::OS,
        arch: env::consts::ARCH,
        checks: vec![
            Check {
                component: "Offline demo",
                available: true,
                detail: "Run nosedive run to preview synthetic actions.",
            },
            Check {
                component: "Desktop session",
                available: session,
                detail: if session {
                    "Screen permissions have not been tested."
                } else {
                    "Start a graphical session or use offline fixtures."
                },
            },
            Check {
                component: "Android platform tools",
                available: adb,
                detail: if adb {
                    "adb is on PATH. No device was queried."
                } else {
                    "Optional. Install Android SDK Platform Tools and add platform-tools to PATH."
                },
            },
            Check {
                component: "Device control",
                available: false,
                detail: "This build cannot send input. No permissions are needed for diagnostics.",
            },
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_tools_have_a_next_step() {
        assert!(!on_path("nosedive-nonexistent-tool-8583"));
        let status = doctor();
        assert!(!status.checks.is_empty());
        assert!(status.checks.iter().all(|c| !c.detail.is_empty()));
    }
}
