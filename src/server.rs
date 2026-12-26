use crate::{
    layout::{Layout, PRESETS, Window},
    native::{self, Session, window::Target},
};
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use rmcp::{
    ServerHandler, ServiceExt,
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::{CallToolResult, ContentBlock, Implementation, ServerCapabilities, ServerConfig},
    schemars::{self, JsonSchema},
    tool, tool_handler, tool_router,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex, MutexGuard, mpsc};
use std::time::{Duration, Instant};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Plan {
    /// Built-in layout name (studio, dock or stack). Omit when providing a layout.
    preset: Option<String>,
    /// Inline monitor layout. Omit to use a preset.
    layout: Option<Layout>,
}

impl Plan {
    fn resolve(self) -> Result<Layout> {
        ensure!(
            self.preset.is_none() || self.layout.is_none(),
            "pass either preset or layout"
        );
        let layout = match self.layout {
            Some(layout) => layout,
            None => Layout::preset(self.preset.as_deref().unwrap_or("studio"))?,
        };
        layout.validate()?;
        Ok(layout)
    }
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Preview {
    #[serde(flatten)]
    plan: Plan,
    /// Optional monitor ID to remove from the visibility calculation.
    unplug: Option<String>,
    /// Window rectangle in physical pixels, in the layout's coordinate space.
    window: Option<Window>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Selection {
    id: String,
}

struct Active {
    session: Session,
    deadline: Instant,
}

#[derive(Clone)]
struct Server {
    tool_router: ToolRouter<Self>,
    active: Arc<Mutex<Option<Active>>>,
    target: Option<Arc<Target>>,
    expiry: Option<mpsc::Sender<Instant>>,
    primary: bool,
    ttl: Duration,
}

fn respond(result: Result<Value>) -> CallToolResult {
    match result {
        Ok(v) => CallToolResult::structured(v),
        Err(e) => CallToolResult::structured_error(json!({"error":format!("{e:#}")})),
    }
}

impl Server {
    fn lock(&self) -> Result<MutexGuard<'_, Option<Active>>> {
        self.active
            .lock()
            .map_err(|_| anyhow::anyhow!("session interrupted, restart DisplayLab"))
    }

    fn target(&self) -> Result<&Target> {
        self.target
            .as_deref()
            .context("start the server with --pid to select one application")
    }

    fn close(&self) -> Result<()> {
        let mut active = self.lock()?;
        if let Some(mut run) = active.take() {
            run.session.close()?;
        }
        Ok(())
    }

    fn start(&self, layout: Layout) -> Result<Value> {
        let expiry = self
            .expiry
            .as_ref()
            .context("start the server with --live to change the desktop")?;
        let mut active = self.lock()?;
        ensure!(active.is_none(), "end the current session first");
        let session = Session::start(&layout, self.primary)?;
        let desktop = session.desktop()?;
        let deadline = Instant::now() + self.ttl;
        expiry.send(deadline).context("session watchdog stopped")?;
        *active = Some(Active { session, deadline });
        Ok(json!({"desktop":desktop,"expires_in_seconds":self.ttl.as_secs()}))
    }

    fn with_active(&self, action: impl FnOnce(&mut Session) -> Result<Value>) -> Result<Value> {
        let mut active = self.lock()?;
        let run = active
            .as_mut()
            .context("no live session. Call start_session first")?;
        ensure!(Instant::now() < run.deadline, "session expired");
        action(&mut run.session)
    }
}

#[tool_router]
impl Server {
    /// Report real displays, driver availability, selected process bounds and remaining test time.
    #[tool]
    fn desktop_status(&self) -> CallToolResult {
        respond((|| {
            let active = self.lock()?;
            let layout = match &*active {
                Some(run) => run.session.desktop()?,
                None => native::inspect()?,
            };
            let window = self.target.as_ref().map(|t| {
                t.observe(&layout)
                    .map(|w| json!(w))
                    .unwrap_or_else(|e| json!({"error":e.to_string()}))
            });
            let remaining = active.as_ref().map(|a| {
                a.deadline
                    .saturating_duration_since(Instant::now())
                    .as_secs()
            });
            Ok(json!({
                "desktop": layout,
                "driver_detected": native::available()?,
                "live_enabled": self.expiry.is_some(),
                "virtual_primary": self.primary,
                "window": window,
                "expires_in_seconds": remaining
            }))
        })())
    }

    /// List built-in layouts with positions, sizes and scales. Does not change Windows settings.
    #[tool]
    fn list_layouts(&self) -> CallToolResult {
        let mut layouts = serde_json::Map::new();
        for (name, data) in PRESETS {
            layouts.insert(
                name.into(),
                serde_json::from_str(data).expect("tested layout"),
            );
        }
        CallToolResult::structured(Value::Object(layouts))
    }

    /// Check geometry offline. Return exact pixel counts and rounded percentages before and after unplugging one screen, assuming the window stays in place.
    #[tool]
    fn preview_layout(&self, Parameters(input): Parameters<Preview>) -> CallToolResult {
        respond((|| {
            let layout = input.plan.resolve()?;
            if let Some(id) = &input.unplug {
                layout.monitor(id)?;
            }
            let mut out = json!({"layout": layout, "unplug": input.unplug, "mode": "preview"});
            if let Some(w) = input.window {
                let coverage = w.coverage(&layout, input.unplug.as_deref())?;
                out["visible_percent"] = json!({
                    "before": coverage.percent(coverage.before),
                    "after": coverage.percent(coverage.after)
                });
                out["visible_pixels"] = json!(coverage);
            }
            Ok(out)
        })())
    }

    /// Attach virtual monitors to the real Windows desktop for a bounded test. May move windows. Always call end_session afterwards.
    #[tool]
    fn start_session(&self, Parameters(input): Parameters<Plan>) -> CallToolResult {
        respond(input.resolve().and_then(|l| self.start(l)))
    }

    /// Unplug one virtual monitor by its layout ID. Returns the resulting Windows geometry.
    #[tool]
    fn unplug_monitor(&self, Parameters(input): Parameters<Selection>) -> CallToolResult {
        respond(self.with_active(|s| {
            s.unplug(&input.id)?;
            Ok(json!({"desktop":s.desktop()?}))
        }))
    }

    /// Center the selected application's largest window on a virtual display from this session.
    #[tool]
    fn move_window(&self, Parameters(input): Parameters<Selection>) -> CallToolResult {
        respond(self.with_active(|s| {
            let desktop = s.desktop()?;
            let monitor = desktop.monitor(&input.id)?;
            ensure!(!monitor.id.contains(':'), "choose a virtual monitor");
            let target = self.target()?;
            target.center_on(monitor)?;
            std::thread::sleep(Duration::from_millis(300));
            Ok(json!(target.observe(&desktop)?))
        }))
    }

    /// Capture just the selected application's largest visible window as a PNG.
    #[tool]
    fn capture_window(&self) -> CallToolResult {
        match self.target().and_then(Target::capture) {
            Ok(png) => CallToolResult::success(vec![ContentBlock::image(
                STANDARD.encode(png),
                "image/png",
            )]),
            Err(e) => respond(Err(e)),
        }
    }

    /// Remove remaining test displays and check restoration of the host layout.
    #[tool]
    fn end_session(&self) -> CallToolResult {
        respond(self.close().map(|_| json!({"active":false})))
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for Server {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("displaylab",env!("CARGO_PKG_VERSION")))
            .with_instructions("Inspect desktop_status first. Preview before running live. Only session-owned monitors can be unplugged. End the session after collecting observations.")
    }
}

// Keep cleanup independent of potentially blocked Win32 calls on the async
// workers. Deadlines increase because every session uses the same timeout.
fn watchdog(active: &Arc<Mutex<Option<Active>>>) -> Result<mpsc::Sender<Instant>> {
    let weak = Arc::downgrade(active);
    let (tx, deadlines) = mpsc::channel::<Instant>();
    std::thread::Builder::new()
        .name("session-expiry".into())
        .spawn(move || {
            for deadline in deadlines {
                std::thread::sleep(deadline.saturating_duration_since(Instant::now()));
                let Some(active) = weak.upgrade() else { break };
                let Ok(mut guard) = active.lock() else { break };
                // A manual close may already have replaced this session.
                if guard.as_ref().is_some_and(|s| s.deadline == deadline)
                    && let Some(mut run) = guard.take()
                    && let Err(e) = run.session.close()
                {
                    eprintln!("Restoring desktop after timeout: {e:#}");
                }
            }
        })?;
    Ok(tx)
}

#[tokio::main(worker_threads = 2)]
pub async fn serve(live: bool, primary: bool, seconds: u64, pid: Option<u32>) -> Result<()> {
    let mut router = Server::tool_router();
    if !live {
        for tool in ["start_session", "unplug_monitor", "end_session"] {
            router.remove_route(tool);
        }
    }
    if pid.is_none() {
        router.remove_route("capture_window");
    }
    if pid.is_none() || !live {
        router.remove_route("move_window");
    }
    let active = Arc::default();
    let expiry = live.then(|| watchdog(&active)).transpose()?;
    let server = Server {
        tool_router: router,
        active,
        expiry,
        primary,
        ttl: Duration::from_secs(seconds),
        target: pid.map(Target::open).transpose()?.map(Arc::new),
    };
    let interrupt = Arc::new(tokio::sync::Notify::new());
    let signal = interrupt.clone();
    ctrlc::set_handler(move || signal.notify_one())?;
    let service = server.clone().serve(rmcp::transport::stdio()).await?;
    tokio::select! {
        result=service.waiting()=>{result?;},
        _=interrupt.notified()=>{},
    }
    server.close()
}
