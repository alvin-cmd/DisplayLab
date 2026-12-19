mod layout;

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
    match Cli::parse().command {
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
