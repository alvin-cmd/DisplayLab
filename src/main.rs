#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod desktop;
mod layout;
#[cfg(windows)]
mod native;
mod preview;
#[cfg(windows)]
mod server;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use layout::Layout;
use std::path::Path;

#[derive(Parser)]
#[command(version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Open the native layout editor without changing your displays.
    #[cfg(windows)]
    Desktop {
        #[arg(default_value = "studio")]
        layout: String,
        /// Start with a display disconnected in the simulation.
        #[arg(long)]
        unplug: Option<String>,
    },
    /// Serve MCP over stdio. Read-only unless --live is set.
    #[cfg(windows)]
    Mcp {
        /// Allow bounded virtual display sessions.
        #[arg(long)]
        live: bool,
        /// Let the virtual desktop take primary during each session.
        #[arg(long, requires = "live")]
        primary: bool,
        /// Allow window measurement and capture for just this PID.
        #[arg(long)]
        pid: Option<u32>,
        /// Hard limit for each live session.
        #[arg(long,default_value_t=90,value_parser=clap::value_parser!(u64).range(2..=300))]
        seconds: u64,
    },
    /// Check Windows display access and the optional virtual adapter.
    #[cfg(windows)]
    Doctor,
    /// Measure the largest visible window for one process.
    #[cfg(windows)]
    Probe {
        pid: u32,
        /// Save only that window as a PNG.
        #[arg(long)]
        png: Option<std::path::PathBuf>,
    },
    /// Create a temporary group of virtual displays. Requires Parsec VDD.
    #[cfg(windows)]
    Run {
        #[arg(default_value = "studio")]
        layout: String,
        /// Acknowledge that this will change the desktop.
        #[arg(long, required = true)]
        live: bool,
        /// Temporarily make the virtual monitor at (0, 0) primary.
        #[arg(long)]
        primary: bool,
        /// Disconnect this virtual monitor halfway through.
        #[arg(long)]
        unplug: Option<String>,
        /// Move this process's largest window to the disconnect target.
        #[arg(long, requires = "unplug")]
        pid: Option<u32>,
        /// Session length after the monitors have appeared.
        #[arg(long,default_value_t = 30, value_parser = clap::value_parser!(u64).range(2..=300))]
        seconds: u64,
    },
    /// Print the current Windows desktop or save it for replay.
    #[cfg(windows)]
    Inspect {
        #[arg(long)]
        save: Option<std::path::PathBuf>,
    },
    /// Validate a layout without touching the desktop.
    Preview {
        /// Built-in studio, dock or stack, or a JSON file.
        #[arg(default_value = "studio")]
        layout: String,
        /// Select a display to disconnect in the preview.
        #[arg(long)]
        unplug: Option<String>,
        /// Write a self-contained, interactive HTML preview.
        #[arg(long)]
        html: Option<std::path::PathBuf>,
    },
}

fn load(name: &str) -> Result<Layout> {
    let path = Path::new(name);
    let layout = if path.is_file() || name.ends_with(".json") {
        use std::io::Read;
        // Match the browser's import limit, even if a file grows as we read it.
        const LIMIT: usize = 64 * 1024;
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .with_context(|| format!("opening {name}"))?
            .take(LIMIT as u64 + 1)
            .read_to_end(&mut bytes)
            .with_context(|| format!("reading {name}"))?;
        anyhow::ensure!(bytes.len() <= LIMIT, "layout exceeds 64 KiB");
        serde_json::from_slice(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes))?
    } else {
        Layout::preset(name)?
    };
    layout.validate()?;
    Ok(layout)
}

fn main() -> Result<()> {
    #[cfg(windows)]
    native::init();
    #[cfg(windows)]
    if std::env::args_os().len() == 1 {
        return desktop::open(Layout::preset("studio")?, None).inspect_err(desktop::show_error);
    }
    #[cfg(windows)]
    desktop::attach_terminal();
    match Cli::parse().command {
        #[cfg(windows)]
        Command::Desktop { layout, unplug } => desktop::open(load(&layout)?, unplug.as_deref())?,
        #[cfg(windows)]
        Command::Mcp {
            live,
            primary,
            seconds,
            pid,
        } => server::serve(live, primary, seconds, pid)?,
        #[cfg(windows)]
        Command::Probe { pid, png } => {
            let target = native::window::Target::open(pid)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&target.observe(&native::inspect()?)?)?
            );
            if let Some(path) = png {
                std::fs::write(path, target.capture()?)?;
            }
        }
        #[cfg(windows)]
        Command::Doctor => {
            let count = native::preflight()?;
            println!("Windows desktop: {count} active display(s), configuration validated");
            println!(
                "Parsec VDD: {}",
                if native::available()? {
                    "detected"
                } else {
                    "missing (live sessions unavailable)"
                }
            );
        }
        #[cfg(windows)]
        Command::Run {
            layout,
            primary,
            unplug,
            pid,
            seconds,
            live: _,
        } => {
            use std::{sync::mpsc, time::Duration};
            let layout = load(&layout)?;
            if let Some(id) = &unplug {
                layout.monitor(id)?;
            }
            let (stop, rx) = mpsc::channel();
            let target = pid.map(native::window::Target::open).transpose()?;
            ctrlc::set_handler(move || {
                let _ = stop.send(());
            })?;
            let mut session = native::Session::start(&layout, primary)?;
            if let (Some(target), Some(id)) = (&target, &unplug) {
                target.center_on(session.desktop()?.monitor(id)?)?;
            }
            eprintln!("Live session. Press Ctrl+C to restore the desktop early.");
            println!("{}", serde_json::to_string(&session.desktop()?)?);
            let first = if unplug.is_some() {
                seconds / 2
            } else {
                seconds
            };
            if rx.recv_timeout(Duration::from_secs(first)).is_err()
                && let Some(id) = unplug
            {
                if let Some(target) = &target {
                    println!(
                        "{}",
                        serde_json::to_string(&target.observe(&session.desktop()?)?)?
                    );
                }
                session.unplug(&id)?;
                println!("{}", serde_json::to_string(&session.desktop()?)?);
                if let Some(target) = &target {
                    std::thread::sleep(Duration::from_millis(400));
                    println!(
                        "{}",
                        serde_json::to_string(&target.observe(&session.desktop()?)?)?
                    );
                }
                let _ = rx.recv_timeout(Duration::from_secs(seconds - first));
            }
            session.close()?;
            eprintln!("Host layout restored.");
        }
        #[cfg(windows)]
        Command::Inspect { save } => {
            let layout = native::inspect()?;
            let json = serde_json::to_string_pretty(&layout)?;
            if let Some(path) = save {
                layout
                    .validate()
                    .context("this desktop cannot be replayed as an extended layout")?;
                std::fs::write(path, format!("{json}\n"))?;
            } else {
                println!("{json}");
            }
        }
        Command::Preview {
            layout,
            unplug,
            html,
        } => {
            let layout = load(&layout)?;
            if let Some(id) = &unplug {
                layout.monitor(id)?;
            }
            if let Some(path) = html {
                std::fs::write(&path, preview::page(&layout, unplug.as_deref())?)?;
                eprintln!("Wrote {}", path.display());
            } else if let Some(id) = unplug {
                println!(
                    "{}",
                    serde_json::to_string_pretty(
                        &serde_json::json!({"layout":layout,"unplug":id})
                    )?
                );
            } else {
                println!("{}", serde_json::to_string_pretty(&layout)?);
            }
        }
    }
    Ok(())
}
