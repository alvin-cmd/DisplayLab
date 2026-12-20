use anyhow::{Context, Result, ensure};
use rmcp::schemars::{self, JsonSchema};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Monitor {
    pub id: String,
    /// Physical pixels relative to the primary display's top left.
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    /// Windows scale percentage, e.g. 125.
    pub scale: u32,
}

#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Layout {
    pub name: String,
    pub monitors: Vec<Monitor>,
}

pub const PRESETS: [(&str, &str); 3] = [
    ("studio", include_str!("../layouts/studio.json")),
    ("dock", include_str!("../layouts/dock.json")),
    ("stack", include_str!("../layouts/stack.json")),
];

impl Monitor {
    pub fn primary(&self) -> bool {
        (self.x, self.y) == (0, 0)
    }

    pub fn right(&self) -> i32 {
        self.x + self.width as i32
    }

    pub fn bottom(&self) -> i32 {
        self.y + self.height as i32
    }

    fn overlap(&self, other: &Self) -> (i32, i32) {
        (
            self.right().min(other.right()) - self.x.max(other.x),
            self.bottom().min(other.bottom()) - self.y.max(other.y),
        )
    }

    fn touches(&self, other: &Self) -> bool {
        let (w, h) = self.overlap(other);
        (w == 0 && h > 0) || (h == 0 && w > 0)
    }
}

impl Layout {
    pub fn preset(name: &str) -> Result<Self> {
        let (_, json) = PRESETS
            .iter()
            .find(|(id, _)| *id == name)
            .context("unknown layout, choose studio, dock or stack")?;
        Ok(serde_json::from_str(json)?)
    }

    pub fn monitor(&self, id: &str) -> Result<&Monitor> {
        self.monitors
            .iter()
            .find(|m| m.id == id)
            .with_context(|| format!("no monitor named '{id}'"))
    }

    pub fn validate(&self) -> Result<()> {
        ensure!(
            !self.name.trim().is_empty() && self.name.chars().count() <= 60,
            "name must be 1–60 characters"
        );
        ensure!(
            (1..=8).contains(&self.monitors.len()),
            "expected 1–8 monitors"
        );
        let mut ids = HashSet::new();
        for m in &self.monitors {
            ensure!(
                (1..=32).contains(&m.id.len())
                    && m.id
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_')),
                "use letters, digits, '-' and '_' in monitor IDs (1–32 bytes)"
            );
            ensure!(ids.insert(&m.id), "duplicate monitor ID '{}'", m.id);
            ensure!(
                (320..=8192).contains(&m.width) && (320..=8192).contains(&m.height),
                "{}: dimensions must be 320–8192 pixels",
                m.id
            );
            ensure!(
                (-32768..=32767).contains(&m.x) && (-32768..=32767).contains(&m.y),
                "{}: position is out of range",
                m.id
            );
            ensure!(
                (100..=500).contains(&m.scale),
                "{}: scale must be 100–500%",
                m.id
            );
        }
        ensure!(
            self.monitors.iter().filter(|m| m.primary()).count() == 1,
            "place exactly one primary monitor at (0, 0)"
        );
        for (i, a) in self.monitors.iter().enumerate() {
            for b in &self.monitors[..i] {
                let (w, h) = a.overlap(b);
                ensure!(
                    w <= 0 || h <= 0,
                    "{} overlaps {} by {w} × {h} pixels",
                    a.id,
                    b.id
                );
            }
        }

        // Two separate pairs can both have neighbours and still be unreachable.
        let mut reached = vec![&self.monitors[0]];
        while let Some(next) = self
            .monitors
            .iter()
            .find(|m| !reached.contains(m) && reached.iter().any(|other| other.touches(m)))
        {
            reached.push(next);
        }
        ensure!(
            reached.len() == self.monitors.len(),
            "monitors must form a single desktop with shared edges"
        );
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Window {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl Window {
    pub fn area(&self) -> u64 {
        u64::from(self.width) * u64::from(self.height)
    }

    // Measure against the union of display rectangles, not their bounding
    // box. A window in the gap above a shorter screen can be 100% invisible.
    pub fn visible_percent(&self, layout: &Layout, unplug: Option<&str>) -> Result<f64> {
        ensure!(self.area() > 0, "window has no area");
        let (x, y) = (i64::from(self.x), i64::from(self.y));
        let right = x + i64::from(self.width);
        let bottom = y + i64::from(self.height);
        let mut visible = 0;
        for m in &layout.monitors {
            if Some(m.id.as_str()) == unplug {
                continue;
            }
            let w = right.min(m.right() as i64) - x.max(i64::from(m.x));
            let h = bottom.min(m.bottom() as i64) - y.max(i64::from(m.y));
            visible += w.max(0) * h.max(0);
        }
        Ok((10000.0 * visible as f64 / self.area() as f64)
            .round()
            .min(10000.0)
            / 100.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unplug_loses_only_the_pixels_on_that_screen() {
        let desktop = Layout::preset("studio").unwrap();
        let w = Window {
            x: -200,
            y: 500,
            width: 800,
            height: 600,
        };
        assert_eq!(w.visible_percent(&desktop, None).unwrap(), 100.0);
        assert_eq!(w.visible_percent(&desktop, Some("left")).unwrap(), 75.0);
        let gap = Window {
            x: -900,
            y: -500,
            ..w
        };
        assert_eq!(gap.visible_percent(&desktop, None).unwrap(), 0.0);
    }

    #[test]
    fn all_examples_make_connected_desktops() {
        for (id, _) in PRESETS {
            Layout::preset(id).unwrap().validate().unwrap();
        }
    }

    #[test]
    fn catches_an_overlap_of_one_pixel() {
        let mut layout = Layout::preset("studio").unwrap();
        layout.monitors[0].x += 1;
        assert!(
            layout
                .validate()
                .unwrap_err()
                .to_string()
                .contains("overlaps")
        );
    }

    #[test]
    fn a_shared_corner_is_not_a_passage() {
        let mut layout = Layout::preset("dock").unwrap();
        layout.monitors[0].y = 2160;
        assert!(layout.validate().is_err());
    }

    #[test]
    fn rejects_bad_geometry_before_adding_extents() {
        let mut layout = Layout::preset("stack").unwrap();
        layout.monitors[1].x = i32::MAX;
        assert!(layout.validate().is_err());
    }
}
