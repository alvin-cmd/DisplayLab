mod layout;
#[cfg(windows)]
mod native;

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
    /// Check Windows display access and the optional virtual adapter.
    #[cfg(windows)]
    Doctor,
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
        /// Check a disconnect target by monitor ID.
        #[arg(long)]
        unplug: Option<String>,
    },
}

fn load(name: &str) -> Result<Layout> {
    let path = Path::new(name);
    let layout = if path.is_file() || name.ends_with(".json") {
        serde_json::from_slice(&std::fs::read(path).with_context(|| format!("reading {name}"))?)?
    } else {
        Layout::preset(name)?
    };
    layout.validate()?;
    Ok(layout)
}

fn main() -> Result<()> {
    #[cfg(windows)]
    native::init();
    match Cli::parse().command {
        #[cfg(windows)]
        Command::Doctor => {
            let desktop = native::inspect()?;
            println!(
                "Windows desktop: {} active display(s)",
                desktop.monitors.len()
            );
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
            seconds,
            live: _,
        } => {
            use std::{sync::mpsc, time::Duration};
            let layout = load(&layout)?;
            if let Some(id) = &unplug {
                layout.monitor(id)?;
            }
            let (stop, rx) = mpsc::channel();
            ctrlc::set_handler(move || {
                let _ = stop.send(());
            })?;
            let mut session = native::Session::start(&layout, primary)?;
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
                session.unplug(&id)?;
                println!("{}", serde_json::to_string(&session.desktop()?)?);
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
        Command::Preview { layout, unplug } => {
            let layout = load(&layout)?;
            if let Some(id) = &unplug {
                layout.monitor(id)?;
            }
            println!("{}", serde_json::to_string_pretty(&layout)?);
        }
    }
    Ok(())
}
