mod adapter;
mod display;
pub mod window;

use anyhow::{Context, Result, bail, ensure};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};

use crate::layout::Layout;
use adapter::Adapter;
use display::{Screens, Topology, virtual_target};

pub fn init() {
    // Must run before creating a window or querying virtualized coordinates.
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

pub fn inspect() -> Result<Layout> {
    Topology::read()?.layout()
}

pub fn available() -> Result<bool> {
    Ok(adapter::path()?.is_some())
}

pub fn preflight() -> Result<usize> {
    let current = Topology::read()?;
    let outputs = current.screens()?;
    current
        .validate()
        .context("Windows cannot validate the original configuration for restoration")?;
    Ok(outputs.len())
}

fn wait_for(condition: impl Fn(&Screens) -> bool) -> Result<Screens> {
    let deadline = Instant::now() + Duration::from_secs(6);
    loop {
        if let Ok(screens) = Topology::read().and_then(|t| t.screens())
            && condition(&screens)
        {
            return Ok(screens);
        }
        ensure!(
            Instant::now() < deadline,
            "Windows did not report the expected monitors within six seconds"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

struct Link {
    path: String,
    slot: u16,
    original_scale: u32,
}

type Links = BTreeMap<String, Link>;

// Join the two desktops along one shared edge. Existing monitors always
// retain their positions relative to each other, even in primary mode.
fn place(host: &Screens, layout: &Layout, links: &Links, primary: bool) -> Result<Screens> {
    let east = host
        .values()
        .max_by_key(|s| s.right())
        .context("no host display")?;
    let west = layout
        .monitors
        .iter()
        .min_by_key(|m| m.x)
        .context("empty layout")?;
    let (dx, dy) = (east.right() - west.x, east.y - west.y);
    let mut desired = host.clone();
    if primary {
        for m in desired.values_mut() {
            m.x -= dx;
            m.y -= dy;
        }
    }
    for mut m in layout.monitors.clone() {
        if !primary {
            m.x += dx;
            m.y += dy;
        }
        let path = links
            .get(&m.id)
            .context("missing virtual display")?
            .path
            .clone();
        desired.insert(path, m);
    }
    Ok(desired)
}

fn matches(current: &Screens, expected: &Screens, check_scale: bool) -> bool {
    current.len() == expected.len()
        && expected.iter().all(|(port, a)| {
            current.get(port).is_some_and(|b| {
                (a.x, a.y, a.width, a.height) == (b.x, b.y, b.width, b.height)
                    && (!check_scale || a.scale == b.scale)
            })
        })
}

pub struct Session {
    original: Topology,
    host: Screens,
    adapter: Option<Adapter>,
    links: Links,
}

impl Session {
    pub fn start(layout: &Layout, primary: bool) -> Result<Self> {
        layout.validate()?;
        ensure!(
            available()?,
            "Parsec VDD is missing. Use preview or install the adapter on a Windows test PC."
        );
        let original = Topology::read()?;
        original
            .validate()
            .context("cannot validate the original desktop")?;
        let host = original.screens()?;
        ensure!(
            !host.keys().any(|id| virtual_target(id)),
            "close other Parsec virtual displays before starting a session"
        );
        original
            .layout()?
            .validate()
            .context("use an extended desktop for live tests")?;
        let mut session = Self {
            original,
            host,
            links: Links::new(),
            adapter: Some(Adapter::open()?),
        };
        if let Err(e) = session.configure(layout, primary) {
            if let Err(cleanup) = session.close() {
                bail!("{e:#}. Cleanup also failed: {cleanup:#}")
            }
            return Err(e);
        }
        Ok(session)
    }

    fn configure(&mut self, layout: &Layout, primary: bool) -> Result<()> {
        for m in &layout.monitors {
            let slot = self.adapter.as_mut().context("adapter closed")?.plug()?;
            let new = |id: &str| virtual_target(id) && !self.links.values().any(|l| l.path == id);
            let attached = wait_for(|screens| {
                screens.len() == self.host.len() + self.links.len() + 1
                    && screens.keys().filter(|id| new(id)).count() == 1
            })
            .with_context(|| {
                format!(
                    "waiting for '{}'. Make sure Windows extends new displays",
                    m.id
                )
            })?;
            let (path, screen) = attached
                .into_iter()
                .find(|(id, _)| new(id))
                .context("missing virtual target")?;
            self.links.insert(
                m.id.clone(),
                Link {
                    path,
                    slot,
                    original_scale: screen.scale,
                },
            );
        }
        let desired = place(&self.host, layout, &self.links, primary)?;
        Topology::read()?.arrange(&desired)?;
        wait_for(|screens| matches(screens, &desired, false))
            .context("the driver could not reproduce those positions and resolutions")?;
        for m in &layout.monitors {
            Topology::read()?
                .set_scale(&self.links[&m.id].path, m.scale)
                .with_context(|| format!("scaling '{}'", m.id))?;
        }
        wait_for(|screens| matches(screens, &desired, true))
            .context("scale or layout changed during setup")?;
        Ok(())
    }

    pub fn desktop(&self) -> Result<Layout> {
        let screens = Topology::read()?.screens()?;
        let mut monitors = Vec::new();
        for (port, mut screen) in screens {
            if let Some((id, _)) = self.links.iter().find(|(_, l)| l.path == port) {
                screen.id = id.clone();
            } else {
                screen.id = format!("host:{}", screen.id);
            }
            monitors.push(screen);
        }
        Ok(Layout {
            name: "Live desktop".into(),
            monitors,
        })
    }

    pub fn unplug(&mut self, id: &str) -> Result<()> {
        let link = self
            .links
            .get(id)
            .context("that monitor is not attached by this session")?;
        let before = Topology::read()?.screens()?;
        ensure!(
            before.contains_key(&link.path),
            "display already disappeared"
        );
        self.adapter
            .as_mut()
            .context("adapter closed")?
            .unplug(link.slot)?;
        wait_for(|screens| !screens.contains_key(&link.path))?;
        self.links.remove(id);
        Ok(())
    }

    pub fn close(&mut self) -> Result<()> {
        let Some(mut adapter) = self.adapter.take() else {
            return Ok(());
        };
        // Some Windows builds remember scale per virtual connector.
        for link in self.links.values() {
            if let Ok(t) = Topology::read() {
                let _ = t.set_scale(&link.path, link.original_scale);
            }
        }
        let removed = adapter.clear();
        let remaining = wait_for(|screens| screens.keys().eq(self.host.keys()))
            .context("host displays changed, skipping restoration of a stale configuration")?;
        if !matches(&remaining, &self.host, true) {
            self.original.apply().context("restore original desktop")?;
            wait_for(|screens| matches(screens, &self.host, true))
                .context("verify restored desktop")?;
        }
        removed
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        if let Err(e) = self.close() {
            eprintln!("DisplayLab cleanup: {e:#}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn joining_keeps_host_screens_together() {
        let host = Layout::preset("stack")
            .unwrap()
            .monitors
            .into_iter()
            .map(|m| (m.id.clone(), m))
            .collect();
        let lab = Layout::preset("studio").unwrap();
        let links = lab
            .monitors
            .iter()
            .map(|m| {
                (
                    m.id.clone(),
                    Link {
                        path: m.id.clone(),
                        slot: 0,
                        original_scale: 100,
                    },
                )
            })
            .collect();
        for primary in [false, true] {
            let placed = place(&host, &lab, &links, primary).unwrap();
            assert_eq!(placed["lower"].right(), placed["left"].x);
            assert_eq!(placed["center"].primary(), primary);
            assert_eq!(placed["upper"].y - placed["lower"].y, -1080);
            Layout {
                name: "joined".into(),
                monitors: placed.into_values().collect(),
            }
            .validate()
            .unwrap();
        }
    }
}
