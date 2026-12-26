mod canvas;
mod dialogs;
mod host;
mod scene;
mod style;

use crate::layout::{Layout as Desk, PRESETS};
use anyhow::Result;
use dialogs::Dialog;
use eframe::egui::*;
pub use host::{attach_terminal, show_error};
use scene::{Scene, name, percent};
use std::time::{Duration, Instant};
use style::*;

pub fn open(layout: Desk, unplug: Option<&str>) -> Result<()> {
    let scene = Scene::new(layout, unplug)?;
    let icon = image::load_from_memory(include_bytes!("../../ui/displaylab.ico"))?.into_rgba8();
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size([1008.0, 650.0])
            .with_min_inner_size([780.0, 510.0])
            .with_icon(IconData {
                width: icon.width(),
                height: icon.height(),
                rgba: icon.into_raw(),
            }),
        centered: true,
        ..Default::default()
    };
    eframe::run_native(
        "DisplayLab",
        options,
        Box::new(move |cc| Ok(Box::new(App::new(&cc.egui_ctx, scene)?))),
    )
    .map_err(|e| anyhow::anyhow!("Could not open DisplayLab: {e}"))
}

struct App {
    scene: Scene,
    choices: Vec<Desk>,
    logo: TextureHandle,
    wallpaper: TextureHandle,
    drag: Option<canvas::Drag>,
    dialog: Option<Dialog>,
    status: Option<(String, Instant)>,
}

impl App {
    fn new(ctx: &Context, scene: Scene) -> Result<Self> {
        setup(ctx);
        let mut choices = PRESETS
            .iter()
            .map(|(key, _)| Desk::preset(key))
            .collect::<Result<Vec<_>>>()?;
        if !choices.contains(&scene.layout) {
            choices.push(scene.layout.clone());
        }
        let logo = image::load_from_memory(include_bytes!("../../ui/wordmark.png"))?.into_rgba8();
        let texture = |id, img: image::RgbaImage| {
            let pixels = ColorImage::from_rgba_unmultiplied(
                [img.width() as usize, img.height() as usize],
                &img,
            );
            ctx.load_texture(id, pixels, TextureOptions::LINEAR)
        };
        let mut wallpaper = image::load_from_memory(include_bytes!("../../ui/dusk.webp"))?
            .thumbnail(1280, 800)
            .into_rgba8();
        for px in wallpaper.pixels_mut() {
            let [r, g, b, _] = px.0.map(u32::from);
            let luma = (54 * r + 183 * g + 19 * b) / 256;
            for c in &mut px.0[..3] {
                *c = ((luma * 8 + u32::from(*c)) / 10) as u8;
            }
        }
        Ok(Self {
            scene,
            choices,
            logo: texture("DisplayLab", logo),
            wallpaper: texture("Mountains", wallpaper),
            drag: None,
            dialog: None,
            status: None,
        })
    }

    fn set_layout(&mut self, layout: Desk) -> Result<()> {
        self.scene = Scene::new(layout, None)?;
        if !self.choices.contains(&self.scene.layout) {
            self.choices.push(self.scene.layout.clone());
        }
        self.drag = None;
        self.status = None;
        Ok(())
    }

    fn notify(&mut self, text: impl Into<String>) {
        self.status = Some((text.into(), Instant::now() + Duration::from_secs(4)));
    }

    fn header(&mut self, ui: &mut Ui, width: f32) -> Result<()> {
        let p = ui.painter();
        p.rect_filled(box_at(0.0, 0.0, width, 64.0), 0, SURFACE);
        line(p, pos2(0.0, 64.0), pos2(width, 64.0));
        p.image(
            self.logo.id(),
            box_at(26.0, 20.0, 30.0, 25.0),
            Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
            TEXT,
        );
        p.text(
            pos2(66.0, 31.0),
            Align2::LEFT_CENTER,
            "DisplayLab",
            bold(21.0),
            TEXT,
        );
        line(p, pos2(187.0, 16.0), pos2(187.0, 48.0));
        let menu_width = (width - 636.0).clamp(128.0, 214.0);
        let mut picked = None;
        dropdown(
            ui,
            box_at(205.0, 15.0, menu_width, 34.0),
            "layout",
            self.scene.layout.name.clone(),
            |ui| {
                for layout in &self.choices {
                    if ui
                        .selectable_label(*layout == self.scene.layout, &layout.name)
                        .clicked()
                    {
                        picked = Some(layout.clone());
                    }
                }
            },
        );
        if let Some(layout) = picked {
            self.set_layout(layout)?;
        }
        let edit = box_at(211.0 + menu_width, 15.0, 34.0, 34.0);
        let pencil = ui
            .interact(edit, Id::new("edit"), Sense::click())
            .on_hover_text("Edit layout")
            .on_hover_cursor(CursorIcon::PointingHand);
        symbol(
            ui.painter(),
            edit.center(),
            '\u{e70f}',
            15.0,
            if pencil.hovered() || pencil.has_focus() {
                TEXT
            } else {
                MUTED
            },
        );
        if pencil.clicked() {
            self.dialog = Some(Dialog::Editor(self.scene.layout.clone()));
        }
        if action(
            ui,
            box_at(width - 368.0, 15.0, 130.0, 34.0),
            "My displays",
            '\u{e7f4}',
            Kind::Text,
        )
        .on_hover_text("Load a snapshot of your Windows displays")
        .clicked()
        {
            self.set_layout(crate::native::inspect()?)?;
            self.notify("Loaded your displays. Changes here only affect the simulation.");
        }
        if action(
            ui,
            box_at(width - 235.0, 15.0, 95.0, 34.0),
            "Import",
            '\u{e898}',
            Kind::Text,
        )
        .clicked()
            && let Some(path) = host::layout_path(false)?
        {
            self.set_layout(crate::load(&path.to_string_lossy())?)?;
        }
        if action(
            ui,
            box_at(width - 140.0, 15.0, 126.0, 34.0),
            "Export JSON",
            '\u{e896}',
            Kind::Text,
        )
        .clicked()
            && let Some(path) = host::layout_path(true)?
        {
            std::fs::write(
                path,
                format!("{}\n", serde_json::to_string_pretty(&self.scene.layout)?),
            )?;
            self.notify("Layout saved.");
        }
        Ok(())
    }

    fn footer(&mut self, ui: &mut Ui, width: f32, top: f32) {
        let cy = top + 34.0;
        let p = ui.painter();
        line(p, pos2(0.0, top), pos2(width, top));
        let hint = if let Some((msg, end)) = &self.status
            && *end > Instant::now()
        {
            ui.ctx()
                .request_repaint_after(end.saturating_duration_since(Instant::now()));
            msg.as_str()
        } else if width < 890.0 {
            "Drag the window or resize its corner."
        } else {
            "Drag the window or resize it from the corner."
        };
        symbol(p, pos2(34.0, cy), '\u{e7c2}', 15.0, MUTED);
        p.with_clip_rect(box_at(52.0, top, width - 398.0, 68.0))
            .text(pos2(54.0, cy), Align2::LEFT_CENTER, hint, reg(14.0), MUTED);
        let fit = box_at(width - 326.0, cy - 19.0, 136.0, 38.0);
        if self.scene.disconnected && self.scene.layout.monitors.len() == 1 {
            p.text(
                fit.center(),
                Align2::CENTER_CENTER,
                "No display",
                reg(14.0),
                MUTED,
            );
        } else if action(ui, fit, "Fit to screen", '\u{e9a6}', Kind::Default).clicked()
            && let Some(i) = self.scene.fit()
        {
            self.notify(format!(
                "Window fitted to {}.",
                name(&self.scene.layout.monitors[i])
            ));
        }
        if action(
            ui,
            box_at(width - 178.0, cy - 19.0, 154.0, 38.0),
            "Copy MCP call",
            '\u{e943}',
            Kind::Primary,
        )
        .clicked()
        {
            ui.ctx().copy_text(self.scene.call());
            self.notify("Copied the layout and test window for preview_layout.");
        }
    }

    fn sidebar(&mut self, ui: &mut Ui, left: f32, right: f32, bottom: f32) {
        let p = ui.painter().clone();
        let s = &mut self.scene;
        let monitors = &s.layout.monitors;
        let w = s.window;
        let active = s.pixels(w.x, s.disconnected);
        let total = w.area();
        let lost = w.intersection(&monitors[s.target]);
        let comparison = if s.disconnected {
            format!("{} when connected", percent(active + lost, total))
        } else {
            format!(
                "{} without {}",
                percent(active - lost, total),
                name(&monitors[s.target])
            )
        };
        let compact = bottom < 515.0;
        let summary = if compact { 145.0 } else { 162.0 };
        let divider = bottom - if compact { 181.0 } else { 204.0 };
        p.text(
            pos2(left, 103.0),
            Align2::LEFT_CENTER,
            "Window visibility",
            bold(17.0),
            TEXT,
        );
        if action(
            ui,
            box_at(right - 73.0, 87.0, 82.0, 32.0),
            "Graph",
            '\u{e9d2}',
            Kind::Text,
        )
        .clicked()
        {
            self.dialog = Some(Dialog::Graph(s.crossings()));
        }
        let value = percent(active, total);
        let size = if compact || value.len() > 5 || right - left < 280.0 {
            36.0
        } else {
            46.0
        };
        let extent = p.text(
            pos2(left, summary),
            Align2::LEFT_CENTER,
            value,
            bold(size),
            TEXT,
        );
        let compare = box_at(
            extent.right() + 12.0,
            summary - 6.0,
            (right - extent.right() - 12.0).max(0.0),
            26.0,
        );
        let status = p.layout_no_wrap(comparison.clone(), reg(13.0), MUTED);
        if status.size().x <= compare.width() {
            p.galley(
                compare.left_center() - vec2(0.0, status.size().y / 2.0),
                status,
                MUTED,
            );
        } else {
            let start = extent.right() + 10.0;
            let info = box_at(start, summary - 21.0, (right - start).max(0.0), 43.0);
            let wrap = p.layout(comparison.clone(), reg(12.0), MUTED, info.width());
            p.with_clip_rect(info).galley(
                info.left_center() - vec2(0.0, wrap.size().y / 2.0),
                wrap,
                MUTED,
            );
        }
        if ui
            .interact(
                box_at(left, summary - 23.0, right - left, 46.0),
                Id::new("compare"),
                Sense::click(),
            )
            .on_hover_text(comparison)
            .on_hover_cursor(CursorIcon::PointingHand)
            .clicked()
        {
            s.disconnected = !s.disconnected;
        }
        let area_y = summary + if compact { 28.0 } else { 38.0 };
        p.text(
            pos2(left, area_y),
            Align2::LEFT_CENTER,
            format!("{} of {} px", number(active), number(total)),
            reg(14.0),
            MUTED,
        );
        let bar_y = area_y + if compact { 21.0 } else { 31.0 };
        let mut pieces = Vec::with_capacity(monitors.len() + 1);
        for (i, m) in monitors.iter().enumerate() {
            let pixels = w.intersection(m);
            if !s.offline(i) && pixels > 0 {
                pieces.push((name(m), pixels, Color32::from_gray(SHADES[i])));
            }
        }
        if active < total {
            pieces.push(("Off screen".into(), total - active, ORANGE));
        }
        let mut x = left;
        let rows = Rect::from_min_max(pos2(left, bar_y + 14.0), pos2(right, divider - 6.0));
        let mut list = ui.new_child(UiBuilder::new().id_salt("shares").max_rect(rows));
        ScrollArea::vertical()
            .id_salt("shares-scroll")
            .show(&mut list, |ui| {
                for (name, pixels, color) in pieces {
                    let next = x + (right - left) * pixels as f32 / total as f32;
                    p.rect_filled(box_at(x, bar_y, (next - x - 2.0).max(1.0), 6.0), 1, color);
                    x = next;
                    let (r, response) = ui.allocate_exact_size(
                        vec2(ui.available_width(), if compact { 20.0 } else { 25.0 }),
                        Sense::hover(),
                    );
                    let y = r.center().y;
                    let p = ui.painter();
                    p.rect_filled(box_at(left, y - 4.0, 8.0, 8.0), 1, color);
                    let end = r.right() - 81.0;
                    let text = format!("{} px", number(pixels));
                    let span = p.text(pos2(end, y), Align2::RIGHT_CENTER, text, reg(13.0), MUTED);
                    p.with_clip_rect(box_at(
                        left + 12.0,
                        r.top(),
                        (span.left() - left - 20.0).max(0.0),
                        r.height(),
                    ))
                    .text(
                        pos2(left + 18.0, y),
                        Align2::LEFT_CENTER,
                        &name,
                        bold(14.0),
                        TEXT,
                    );
                    p.text(
                        pos2(r.right(), y),
                        Align2::RIGHT_CENTER,
                        percent(pixels, total),
                        bold(14.0),
                        TEXT,
                    );
                    response.on_hover_text(name);
                }
            });

        line(&p, pos2(left, divider), pos2(right, divider));
        let row = divider + if compact { 24.0 } else { 30.0 };
        p.text(
            pos2(left, row),
            Align2::LEFT_CENTER,
            "Test window",
            bold(17.0),
            TEXT,
        );
        if action(
            ui,
            box_at(right - 72.0, row - 16.0, 80.0, 32.0),
            "Reset",
            '\u{e777}',
            Kind::Text,
        )
        .clicked()
        {
            s.reset();
        }
        let monitors = &s.layout.monitors;
        let x = left + ((right - left) * 0.34).min(118.0);
        let y = row + if compact { 21.0 } else { 26.0 };
        let size = |w, h| format!("{w} × {h} px");
        p.text(
            pos2(left, y + 17.0),
            Align2::LEFT_CENTER,
            "Size",
            reg(14.0),
            MUTED,
        );
        let mut position = false;
        dropdown(
            ui,
            box_at(x, y, right - x, 34.0),
            "size",
            size(w.width, w.height),
            |ui| {
                for (width, height) in [
                    (800, 600),
                    (1024, 768),
                    (1280, 720),
                    (1440, 900),
                    (1920, 1080),
                    (2560, 1440),
                ] {
                    if ui
                        .selectable_label(
                            (width, height) == (w.width, w.height),
                            size(width, height),
                        )
                        .clicked()
                    {
                        s.window.width = width;
                        s.window.height = height;
                    }
                }
                if ui.button("Custom size…").clicked() {
                    position = true;
                    ui.close();
                }
            },
        );
        p.text(
            pos2(left, y + 60.0),
            Align2::LEFT_CENTER,
            "Unplug",
            reg(14.0),
            MUTED,
        );
        dropdown(
            ui,
            box_at(x, y + 43.0, right - x, 34.0),
            "target",
            name(&monitors[s.target]),
            |ui| {
                for (i, m) in monitors.iter().enumerate() {
                    ui.selectable_value(&mut s.target, i, name(m));
                }
            },
        );
        if action(
            ui,
            box_at(left - 8.0, bottom - 45.0, 142.0, 32.0),
            "Position & size",
            '\u{e9e9}',
            Kind::Text,
        )
        .clicked()
            || position
        {
            self.dialog = Some(Dialog::bounds(s));
        }
    }

    fn show(&mut self, ctx: &Context) {
        CentralPanel::default()
            .frame(Frame::NONE.fill(BASE))
            .show(ctx, |ui| {
                let (w, h) = (ui.max_rect().width(), ui.max_rect().height());
                let bottom = h - 68.0;
                let split = (w * 0.61).min(w - 306.0).max(w - 480.0).round();
                if let Err(e) = self.header(ui, w) {
                    self.notify(format!("{e:#}"));
                }
                ui.painter()
                    .rect_filled(box_at(0.0, 65.0, split, bottom - 65.0), 0, PANEL);
                line(ui.painter(), pos2(split, 65.0), pos2(split, bottom));
                self.displays(ui, split, bottom);
                self.sidebar(ui, split + 24.0, w - 24.0, bottom);
                self.footer(ui, w, bottom);
            });
        self.show_dialog(ctx);
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.show(ctx);
    }
}
