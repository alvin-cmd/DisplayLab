use super::style::*;
use super::{App, name};
use crate::layout::Window;
use eframe::egui::*;

pub(super) struct Drag {
    start: Pos2,
    original: Window,
    resizing: bool,
}

impl App {
    pub(super) fn displays(&mut self, ui: &mut Ui, right: f32, bottom: f32) {
        let p = ui.painter().clone();
        let count = self.scene.layout.monitors.len();
        let online = count - usize::from(self.scene.disconnected);
        let y = 103.0;
        p.text(
            pos2(26.0, y),
            Align2::LEFT_CENTER,
            "Displays",
            bold(17.0),
            TEXT,
        );
        p.text(
            pos2(105.0, y),
            Align2::LEFT_CENTER,
            format!("{online} connected"),
            reg(13.0),
            MUTED,
        );
        let switch = box_at(right - 229.0, y - 19.0, 205.0, 38.0);
        p.rect_filled(switch, 5, Color32::from_gray(21));
        for (detached, label) in [(false, "Connected"), (true, "Unplugged")] {
            let r = box_at(
                switch.left() + 3.0 + if detached { 100.0 } else { 0.0 },
                y - 16.0,
                99.0,
                32.0,
            );
            let response = ui
                .interact(r, Id::new(label), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            if response.clicked() {
                self.scene.disconnected = detached;
            }
            let selected = detached == self.scene.disconnected;
            response.widget_info(|| {
                WidgetInfo::selected(WidgetType::SelectableLabel, true, selected, label)
            });
            if selected || response.hovered() || response.has_focus() {
                p.rect_filled(r, 3, Color32::from_gray(if selected { 63 } else { 42 }));
            }
            p.text(
                r.center(),
                Align2::CENTER_CENTER,
                label,
                reg(14.0),
                if selected { TEXT } else { MUTED },
            );
        }
        let row_height = if bottom < 506.0 { 34.0 } else { 42.0 };
        let table_height = (count as f32 * row_height + 55.0).min((bottom - 122.0) * 0.48);
        let top = bottom - table_height;
        let canvas = Rect::from_min_max(pos2(20.0, 135.0), pos2(right - 20.0, top - 12.0));
        self.canvas(ui, canvas);

        let x_res = right * 0.625;
        let x_scale = right * 0.79;
        let x_target = right - 64.0;
        for (label, x, anchor) in [
            ("Display", 32.0, Align2::LEFT_CENTER),
            ("Resolution", x_res, Align2::RIGHT_CENTER),
            ("Scale", x_scale, Align2::RIGHT_CENTER),
            ("Unplug", x_target, Align2::CENTER_CENTER),
        ] {
            p.text(pos2(x, top + 14.0), anchor, label, reg(13.0), MUTED);
        }
        line(&p, pos2(26.0, top + 30.0), pos2(right - 26.0, top + 30.0));
        let area = Rect::from_min_max(pos2(24.0, top + 36.0), pos2(right - 24.0, bottom - 12.0));
        let mut table = ui.new_child(UiBuilder::new().id_salt("monitors").max_rect(area));
        table.spacing_mut().item_spacing.y = 0.0;
        ScrollArea::vertical()
            .id_salt("displays-scroll")
            .show(&mut table, |ui| {
                for (i, m) in self.scene.layout.monitors.iter().enumerate() {
                    let (r, response) = ui.allocate_exact_size(
                        vec2(ui.available_width(), row_height),
                        Sense::click(),
                    );
                    let response = response.on_hover_cursor(CursorIcon::PointingHand);
                    if response.clicked() {
                        self.scene.target = i;
                    }
                    let selected = i == self.scene.target;
                    let p = ui.painter();
                    let y = r.center().y;
                    if selected || response.hovered() || response.has_focus() {
                        p.rect_filled(
                            r.shrink2(vec2(0.0, 1.0)),
                            3,
                            Color32::from_gray(if selected { 47 } else { 41 }),
                        );
                    }
                    let badge = box_at(32.0, y - 9.0, 23.0, 18.0);
                    p.rect_stroke(
                        badge,
                        2,
                        Stroke::new(1.0_f32, Color32::from_gray(97)),
                        StrokeKind::Inside,
                    );
                    p.text(
                        badge.center(),
                        Align2::CENTER_CENTER,
                        i + 1,
                        reg(12.0),
                        TEXT,
                    );
                    let dims = p.text(
                        pos2(x_res, y),
                        Align2::RIGHT_CENTER,
                        format!("{} × {}", m.width, m.height),
                        reg(14.0),
                        TEXT,
                    );
                    let label =
                        p.with_clip_rect(box_at(65.0, r.top(), dims.left() - 77.0, r.height()));
                    let title = label.text(
                        pos2(66.0, y),
                        Align2::LEFT_CENTER,
                        name(m),
                        bold(14.0),
                        TEXT,
                    );
                    if self.scene.offline(i) || m.primary() {
                        label.text(
                            pos2(title.right() + 10.0, y),
                            Align2::LEFT_CENTER,
                            if self.scene.offline(i) {
                                "Offline"
                            } else {
                                "Primary"
                            },
                            reg(12.0),
                            MUTED,
                        );
                    }
                    p.text(
                        pos2(x_scale, y),
                        Align2::RIGHT_CENTER,
                        format!("{}%", m.scale),
                        reg(14.0),
                        TEXT,
                    );
                    p.circle_stroke(
                        pos2(x_target, y),
                        if selected { 5.8 } else { 7.0 },
                        if selected {
                            Stroke::new(3.6_f32, ORANGE)
                        } else {
                            Stroke::new(1.0_f32, Color32::from_gray(142))
                        },
                    );
                    response.on_hover_text(format!("{} at ({}, {})", name(m), m.x, m.y));
                }
            });
    }

    fn canvas(&mut self, ui: &mut Ui, canvas: Rect) {
        let s = &mut self.scene;
        let p = ui.painter().with_clip_rect(canvas);
        let monitors = &s.layout.monitors;
        let mut bounds = Rect::NOTHING;
        for m in monitors {
            bounds = bounds.union(box_at(
                m.x as f32,
                m.y as f32,
                m.width as f32,
                m.height as f32,
            ));
        }
        let scale = ((canvas.width() - 6.0) / bounds.width())
            .min((canvas.height() - 22.0) / bounds.height());
        let project = |x: i32, y: i32, w: u32, h: u32| {
            let corner = canvas.center() + (pos2(x as f32, y as f32) - bounds.center()) * scale;
            Rect::from_min_size(corner, vec2(w as f32, h as f32) * scale)
        };
        for y in (canvas.top() as i32 + 3..canvas.bottom() as i32).step_by(16) {
            for x in (canvas.left() as i32 + 5..canvas.right() as i32).step_by(16) {
                p.rect_filled(
                    box_at(x as f32, y as f32, 1.5, 1.5),
                    0,
                    Color32::from_gray(52),
                );
            }
        }
        for (i, m) in monitors.iter().enumerate() {
            let full = project(m.x, m.y, m.width, m.height);
            let r = full.shrink(2.5_f32.min(full.width() * 0.1).min(full.height() * 0.1));
            let hit = ui
                .interact(r, Id::new(("screen", i)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            if hit.clicked() {
                s.target = i;
            }
            let tint = if s.offline(i) {
                Color32::from_gray(49)
            } else {
                Color32::WHITE
            };
            let size = self.wallpaper.size_vec2();
            let uv_scale = (size / r.size()).min_elem();
            let crop = r.size() * uv_scale / size;
            let u = i as f32 / monitors.len().saturating_sub(1).max(1) as f32;
            let uv = Rect::from_min_size(pos2((1.0 - crop.x) * u, (1.0 - crop.y) * 0.45), crop);
            p.image(self.wallpaper.id(), r, uv, tint);
            let border = if i == s.target {
                Stroke::new(1.7_f32, ORANGE)
            } else if hit.hovered() || hit.has_focus() {
                Stroke::new(1.4_f32, TEXT)
            } else {
                Stroke::new(1.0_f32, Color32::from_gray(117))
            };
            p.rect_stroke(r, 3, border, StrokeKind::Inside);
            if m.primary() && r.width() > 62.0 {
                p.rect_filled(box_at(r.center().x - 23.0, r.top(), 46.0, 2.4), 1, TEXT);
            }
            if r.width() > 36.0 && r.height() > 29.0 {
                let badge = box_at(r.left() + 8.0, r.top() + 7.0, 21.0, 22.0);
                p.rect_filled(badge, 3, Color32::from_black_alpha(202));
                p.text(
                    badge.center(),
                    Align2::CENTER_CENTER,
                    i + 1,
                    bold(13.0),
                    TEXT,
                );
            }
            if s.offline(i) && r.width() > 92.0 && r.height() > 57.0 {
                p.text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    "Offline",
                    bold(14.0),
                    MUTED,
                );
            }
        }
        let w = s.window;
        let r = project(w.x, w.y, w.width, w.height);
        let grip = Rect::from_min_max(r.max - vec2(15.0, 15.0).min(r.size() * 0.45), r.max);
        let hit = ui.interact(
            r.intersect(canvas),
            Id::new("probe"),
            Sense::click_and_drag(),
        );
        let resizing = ui.input(|i| i.pointer.hover_pos().is_some_and(|pos| grip.contains(pos)));
        if hit.drag_started()
            && let Some(start) = ui.input(|i| i.pointer.press_origin())
        {
            self.drag = Some(Drag {
                start,
                original: w,
                resizing: grip.contains(start),
            });
            hit.request_focus();
        }
        if hit.hovered() || hit.dragged() {
            ui.ctx()
                .set_cursor_icon(if self.drag.as_ref().map_or(resizing, |d| d.resizing) {
                    CursorIcon::ResizeNwSe
                } else {
                    CursorIcon::Move
                });
        }
        if let Some(drag) = &self.drag
            && let Some(pos) = hit.interact_pointer_pos()
        {
            let offset = (pos - drag.start) / scale;
            let start = drag.original;
            if drag.resizing {
                s.window.width = (start.width as f32 + offset.x).round().clamp(1.0, 8192.0) as u32;
                s.window.height =
                    (start.height as f32 + offset.y).round().clamp(1.0, 8192.0) as u32;
            } else {
                let min = bounds.center() + (canvas.min - canvas.center()) / scale;
                let max = bounds.center() + (canvas.max - canvas.center()) / scale;
                let delta = vec2(w.width as f32, w.height as f32);
                let next = (pos2(start.x as f32, start.y as f32) + offset)
                    .clamp(min - delta * 0.8, max - delta * 0.2);
                s.window.x = next.x.round() as i32;
                s.window.y = next.y.round() as i32;
            }
        }
        if hit.drag_stopped() || !ui.input(|i| i.pointer.primary_down()) {
            self.drag = None;
        }
        if hit.has_focus() && !hit.dragged() && !hit.drag_stopped() {
            ui.input(|input| {
                let step = if input.modifiers.shift { 100 } else { 1 };
                let key = |k| i32::from(input.key_pressed(k));
                s.window.x = (w.x + step * (key(Key::ArrowRight) - key(Key::ArrowLeft)))
                    .clamp(-65536, 65536);
                s.window.y =
                    (w.y + step * (key(Key::ArrowDown) - key(Key::ArrowUp))).clamp(-65536, 65536);
            });
        }
        let w = s.window;
        draw_window(&p, project(w.x, w.y, w.width, w.height));
    }
}

fn draw_window(p: &Painter, r: Rect) {
    if r.width() < 20.0 || r.height() < 16.0 {
        p.rect_filled(
            Rect::from_center_size(r.center(), r.size().max(vec2(2.0, 2.0))),
            0,
            Color32::WHITE,
        );
        return;
    }
    p.rect_filled(
        r.translate(vec2(1.0, 2.0)).expand(1.0),
        4,
        Color32::from_black_alpha(95),
    );
    p.rect_filled(r, 4, Color32::from_rgba_unmultiplied(25, 25, 25, 220));
    p.rect_stroke(r, 4, Stroke::new(1.0_f32, TEXT), StrokeKind::Inside);
    let height = (r.height() * 0.23).min(10.0);
    p.rect_filled(
        box_at(r.left(), r.top(), r.width(), height),
        CornerRadius {
            nw: 4,
            ne: 4,
            sw: 0,
            se: 0,
        },
        TEXT,
    );
    if height > 6.0 {
        for x in [6.0, 11.0, 16.0] {
            p.circle_filled(
                r.left_top() + vec2(x, height * 0.5),
                1.45,
                Color32::from_gray(90),
            );
        }
    }
    if r.width() > 36.0 && r.height() > 27.0 {
        for y in [-4.0, 0.0, 4.0] {
            for x in [-4.0, 0.0, 4.0] {
                p.circle_filled(r.center() + vec2(x, y + height / 2.0), 1.0, TEXT);
            }
        }
        for d in [6.0, 10.0] {
            p.line_segment(
                [r.max - vec2(d, 2.0), r.max - vec2(2.0, d)],
                Stroke::new(1.0_f32, TEXT),
            );
        }
    }
}
