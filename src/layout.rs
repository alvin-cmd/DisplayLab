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

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Coverage {
    pub before: u64,
    pub after: u64,
    pub total: u64,
}

impl Coverage {
    pub fn percent(&self, pixels: u64) -> f64 {
        (10000.0 * pixels as f64 / self.total as f64).round() / 100.0
    }
}

impl Window {
    pub fn area(&self) -> u64 {
        u64::from(self.width) * u64::from(self.height)
    }

    pub fn intersection(&self, m: &Monitor) -> u64 {
        let (x, y) = (i64::from(self.x), i64::from(self.y));
        let width = (x + i64::from(self.width)).min(i64::from(m.x) + i64::from(m.width))
            - x.max(i64::from(m.x));
        let height = (y + i64::from(self.height)).min(i64::from(m.y) + i64::from(m.height))
            - y.max(i64::from(m.y));
        width.max(0) as u64 * height.max(0) as u64
    }

    // Extended layouts have disjoint rectangles. Windows may also report
    // mirrored targets with identical bounds, which count only once.
    pub fn coverage(&self, layout: &Layout, unplug: Option<&str>) -> Result<Coverage> {
        let total = self.area();
        ensure!(total > 0, "window has no area");
        let mut before = 0;
        let mut after = 0;
        for (i, m) in layout.monitors.iter().enumerate() {
            let pixels = self.intersection(m);
            if pixels == 0 {
                continue;
            }
            let same_bounds =
                |n: &Monitor| (m.x, m.y, m.width, m.height) == (n.x, n.y, n.width, n.height);
            if layout.monitors[..i].iter().any(same_bounds) {
                continue;
            }
            before += pixels;
            if unplug != Some(m.id.as_str()) || layout.monitors[i + 1..].iter().any(same_bounds) {
                after += pixels;
            }
        }
        Ok(Coverage {
            before,
            after,
            total,
        })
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
        let c = w.coverage(&desktop, Some("left")).unwrap();
        assert_eq!(c.percent(c.before), 100.0);
        assert_eq!(c.percent(c.after), 75.0);
        let gap = Window {
            x: -900,
            y: -500,
            ..w
        };
        assert_eq!(gap.coverage(&desktop, None).unwrap().before, 0);
    }

    #[test]
    fn mirrors_count_once_even_when_one_copy_disappears() {
        let mut layout = Layout::preset("dock").unwrap();
        let mut copy = layout.monitors[1].clone();
        copy.id = "clone".into();
        layout.monitors.push(copy);
        let window = Window {
            x: -50,
            y: 0,
            width: 100,
            height: 20,
        };
        assert_eq!(
            window.coverage(&layout, Some("dock")).unwrap(),
            Coverage {
                before: 1000,
                after: 1000,
                total: 2000
            }
        );
    }

    #[test]
    fn extreme_coordinates_do_not_wrap() {
        let layout = Layout::preset("studio").unwrap();
        let mut window = Window {
            x: i32::MAX,
            y: i32::MIN,
            width: u32::MAX,
            height: u32::MAX,
        };
        assert_eq!(window.coverage(&layout, None).unwrap().before, 0);
        window.x = i32::MIN;
        let c = window.coverage(&layout, Some("right")).unwrap();
        assert_eq!(c.total, u64::from(u32::MAX).pow(2));
        assert_eq!(c.before - c.after, 3840 * 2160);
        window.height = 0;
        assert!(window.coverage(&layout, None).is_err());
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
