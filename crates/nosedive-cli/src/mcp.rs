//! Local stdio. No network listener, screenshot tool or live executor.
use nosedive_brain::{FIXTURE, Session};
use nosedive_safety::Mode;
use rmcp::{
    ServerHandler, ServiceExt,
    handler::server::wrapper::Parameters,
    model::{ServerCapabilities, ServerConfig},
    schemars, tool, tool_router,
};
use serde_json::json;
use std::sync::{Arc, Mutex};

#[derive(serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct Request {
    /// An English or Turkish shortcut, or a single Nosedive command.
    command: String,
}

#[derive(serde::Deserialize, schemars::JsonSchema)]
struct Select {
    /// Only dry-run and guide are allowed.
    mode: String,
}

#[derive(Clone)]
struct Preview {
    state: Arc<Mutex<Session<'static>>>,
}

impl Preview {
    fn check(&self, text: &str) -> String {
        let Ok(mut session) = self.state.lock() else {
            return "Session unavailable".into();
        };
        match session.parse(text) {
            Ok(cmd) => {
                let event = session.preview(&cmd);
                json!({"executed":false,"step":event.step,"verb":event.verb,"decision":event.decision}).to_string()
            }
            Err(_) => {
                json!({"executed":false,"decision":"deny","error":"Invalid command"}).to_string()
            }
        }
    }
}

#[tool_router]
impl Preview {
    #[tool(
        description = "List the synthetic elements used in the offline exercise. Never captures a real screen."
    )]
    fn observe(&self) -> String {
        json!({"source":"fixture","width":FIXTURE.width,"height":FIXTURE.height,
        "elements":FIXTURE.elements.iter().filter(|el|!el.secure).map(|el|json!({"id":el.id,"name":el.label})).collect::<Vec<_>>()}).to_string()
    }
    #[tool(
        description = "Check a proposed command with the local policy. No side effects outside this preview."
    )]
    fn decide(&self, Parameters(req): Parameters<Request>) -> String {
        self.check(&req.command)
    }

    #[tool(
        description = "Preview a single command. Cannot perform real actions, approve steps or send input."
    )]
    fn act(&self, Parameters(req): Parameters<Request>) -> String {
        self.check(&req.command)
    }

    #[tool(description = "Switch the preview to guide or dry-run. Drive mode is unavailable.")]
    fn set_mode(&self, Parameters(req): Parameters<Select>) -> String {
        let mode = match req.mode.as_str() {
            "guide" => Mode::Guide,
            "dry-run" => Mode::DryRun,
            _ => return "Rejected. Use guide or dry-run.".into(),
        };
        if let Ok(mut s) = self.state.lock() {
            *s = Session::new(mode, FIXTURE);
            req.mode
        } else {
            "Session unavailable".into()
        }
    }

    #[tool(description = "Reset local preview history and discard recent shortcuts.")]
    fn stop(&self) -> String {
        if let Ok(mut s) = self.state.lock() {
            *s = Session::new(s.mode, FIXTURE);
            "Stopped".into()
        } else {
            "Session unavailable".into()
        }
    }
}
#[rmcp::tool_handler]
impl ServerHandler for Preview {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_instructions("Nosedive simulation only. No operation changes a real device.")
    }
}

#[derive(serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct Query {
    q: String,
}

#[derive(serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct Plan {
    plan: String,
}

#[derive(Clone)]
struct Compact;

#[tool_router]
impl Compact {
    #[tool(description = "Find fixture or command examples by keyword. * lists all.")]
    fn search(&self, Parameters(query): Parameters<Query>) -> String {
        nosedive_brain::plans::search(&query.q)
    }
    #[tool(
        description = "Preview 1-8 commands, one per line. Stops on review. No code or OS access."
    )]
    fn execute(&self, Parameters(request): Parameters<Plan>) -> String {
        match nosedive_brain::plans::preview(&request.plan) {
            Ok(steps) => json!({"executed":false,"steps":steps}).to_string(),
            Err(_) => {
                json!({"executed":false,"decision":"deny","error":"Invalid plan"}).to_string()
            }
        }
    }
}
#[rmcp::tool_handler]
impl ServerHandler for Compact {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_instructions("Offline preview only. Search for examples. No JavaScript.")
    }
}

pub fn serve(compact: bool) -> Result<(), Box<dyn std::error::Error>> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(async {
            if compact {
                let server = Compact.serve(rmcp::transport::stdio_pipes()).await?;
                server.waiting().await?;
                return Ok(());
            }
            let preview = Preview {
                state: Arc::new(Mutex::new(Session::new(Mode::DryRun, FIXTURE))),
            };
            let server = preview.serve(rmcp::transport::stdio_pipes()).await?;
            server.waiting().await?;
            Ok(())
        })
}
