use crate::layout::{Layout, Monitor, Window};
use anyhow::Result;
use serde_json::json;

pub struct Scene {
    pub layout: Layout,
    pub target: usize,
    pub disconnected: bool,
    pub window: Window,
}

impl Scene {
    pub fn new(layout: Layout, unplug: Option<&str>) -> Result<Self> {
        layout.validate()?;
        if let Some(id) = unplug {
            layout.monitor(id)?;
        }
        let target = layout
            .monitors
            .iter()
            .position(|m| Some(m.id.as_str()) == unplug)
            .unwrap_or(layout.monitors.len() - 1);
        Ok(Self {
            window: initial_window(&layout, target),
            layout,
            target,
            disconnected: unplug.is_some(),
        })
    }

    pub fn reset(&mut self) {
        self.window = initial_window(&self.layout, self.target);
    }

    pub fn offline(&self, index: usize) -> bool {
        self.disconnected && index == self.target
    }

    pub fn pixels(&self, x: i32, disconnect: bool) -> u64 {
        let w = Window { x, ..self.window };
        self.layout
            .monitors
            .iter()
            .enumerate()
            .filter(|(i, _)| !disconnect || *i != self.target)
            .map(|(_, m)| w.intersection(m))
            .sum()
    }

    pub fn fit(&mut self) -> Option<usize> {
        let w = self.window;
        let (index, fitted) = self
            .layout
            .monitors
            .iter()
            .enumerate()
            .filter(|(i, _)| !self.offline(*i))
            .map(|(i, m)| {
                let width = w.width.min(m.width);
                let height = w.height.min(m.height);
                let x = w.x.clamp(m.x, m.right() - width as i32);
                let y = w.y.clamp(m.y, m.bottom() - height as i32);
                (
                    i,
                    Window {
                        x,
                        y,
                        width,
                        height,
                    },
                )
            })
            .max_by_key(|(i, candidate)| {
                let dx = i64::from(w.x) - i64::from(candidate.x);
                let dy = i64::from(w.y) - i64::from(candidate.y);
                // Preserve size first, then prefer the display already under the window.
                (
                    candidate.area(),
                    w.intersection(&self.layout.monitors[*i]),
                    -(dx * dx + dy * dy),
                    std::cmp::Reverse(*i),
                )
            })?;
        self.window = fitted;
        Some(index)
    }

    pub fn call(&self) -> String {
        json!({
            "name": "preview_layout",
            "arguments": {
                "layout": self.layout,
                "unplug": self.layout.monitors[self.target].id,
                "window": self.window
            }
        })
        .to_string()
    }

    // The overlap is piecewise linear in X. Only the four edge crossings of
    // each monitor and the starting point can affect the graph's shape.
    pub fn crossings(&self) -> Vec<i32> {
        let width = self.window.width as i32;
        let mut points = vec![self.window.x];
        for m in &self.layout.monitors {
            points.extend([m.x - width, m.x, m.right() - width, m.right()]);
        }
        points.sort_unstable();
        points.dedup();
        points
    }
}

// Split the window across a shared edge when both halves fit on screen.
fn initial_window(layout: &Layout, target: usize) -> Window {
    let m = &layout.monitors[target];
    let (width, height) = (1280.min(m.width), 720.min(m.height));
    let (w, h) = (width as i32, height as i32);
    let at = |x, y| Window {
        x,
        y,
        width,
        height,
    };
    for n in &layout.monitors {
        let (left, top) = (m.x.max(n.x), m.y.max(n.y));
        let (right, bottom) = (m.right().min(n.right()), m.bottom().min(n.bottom()));
        if left == right && bottom - top >= h && n.width * 2 >= width {
            return at(left - w / 2, (top + bottom - h).div_euclid(2));
        }
        if top == bottom && right - left >= w && n.height * 2 >= height {
            return at((left + right - w).div_euclid(2), top - h / 2);
        }
    }
    at(
        m.x + (m.width as i32 - w) / 2,
        m.y + (m.height as i32 - h) / 2,
    )
}

pub fn name(m: &Monitor) -> String {
    let mut name = m.id.replace('-', " ");
    name[..1].make_ascii_uppercase();
    name
}

pub fn percent(pixels: u64, total: u64) -> String {
    match (pixels * 10000 + total / 2) / total {
        0 if pixels != 0 => "<0.01%".into(),
        10000 if pixels != total => ">99.99%".into(),
        n if n % 100 == 0 => format!("{}%", n / 100),
        n if n % 10 == 0 => format!("{}.{:01}%", n / 100, n % 100 / 10),
        n => format!("{}.{:02}%", n / 100, n % 100),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::PRESETS;

    #[test]
    fn presets_match_the_mcp_request_and_recover() {
        for (id, _) in PRESETS {
            let layout = Layout::preset(id).unwrap();
            let mut s = Scene::new(layout.clone(), None).unwrap();
            assert_eq!(s.pixels(s.window.x, false), s.window.area());
            assert_eq!(s.pixels(s.window.x, true) * 2, s.window.area());
            for target in &layout.monitors {
                s = Scene::new(layout.clone(), Some(&target.id)).unwrap();
                for x in s.crossings() {
                    s.window.x = x;
                    let c = s.window.coverage(&layout, Some(&target.id)).unwrap();
                    assert_eq!((s.pixels(x, false), s.pixels(x, true)), (c.before, c.after));
                }
                s.fit().unwrap();
                assert_eq!(s.pixels(s.window.x, true), s.window.area());
            }
        }
    }

    #[test]
    fn fitting_keeps_the_larger_window_and_skips_disconnected_screens() {
        let mut s = Scene::new(Layout::preset("studio").unwrap(), Some("right")).unwrap();
        s.fit().unwrap();
        assert_eq!((s.window.x, s.window.y), (1280, 360));
        s.window = Window {
            x: -1920,
            y: 360,
            width: 2560,
            height: 1440,
        };
        assert_eq!(s.fit(), Some(1));
        assert_eq!((s.window.width, s.window.height), (2560, 1440));
        s.window.width = 8192;
        s.window.height = 8192;
        s.fit().unwrap();
        assert_eq!(s.window.area(), 2560 * 1440);
    }

    #[test]
    fn no_recovery_without_a_display() {
        let mut layout = Layout::preset("dock").unwrap();
        layout.monitors.remove(0);
        let mut s = Scene::new(layout, Some("dock")).unwrap();
        assert_eq!(s.fit(), None);
        assert_eq!(s.pixels(s.window.x, true), 0);
        assert_eq!(percent(1, 67108864), "<0.01%");
        assert_eq!(percent(67108863, 67108864), ">99.99%");
        assert_eq!(percent(1, 8), "12.5%");
    }
}
