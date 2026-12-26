use super::style::*;
use super::{App, Desk, Scene, name, percent};
use crate::layout::{Monitor, Window};
use eframe::egui::*;

pub(super) enum Dialog {
    Bounds { original: Window, origin: usize },
    Editor(Desk),
    Graph(Vec<i32>),
}

impl Dialog {
    pub fn bounds(s: &Scene) -> Self {
        Self::Bounds {
            original: s.window,
            origin: s
                .layout
                .monitors
                .iter()
                .position(Monitor::primary)
                .unwrap_or(0),
        }
    }
}

impl App {
    pub(super) fn show_dialog(&mut self, ctx: &Context) {
        let Some(mut dialog) = self.dialog.take() else {
            return;
        };
        let mut apply = false;
        let mut cancel = false;
        let response = Modal::new(Id::new(std::mem::discriminant(&dialog)))
            .frame(Frame::window(&ctx.style()).inner_margin(22))
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 12.0;
                match &mut dialog {
                    Dialog::Bounds { origin, .. } => bounds(ui, &mut self.scene, origin),
                    Dialog::Editor(layout) => editor(ui, layout),
                    Dialog::Graph(xs) => graph(ui, &mut self.scene, xs),
                }
                let valid = match &dialog {
                    Dialog::Editor(layout) => layout.validate(),
                    _ => Ok(()),
                };
                if let Err(e) = &valid {
                    ui.colored_label(ORANGE, e.to_string());
                }
                ui.separator();
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let close = matches!(dialog, Dialog::Graph(_));
                    apply = ui
                        .add_enabled(
                            valid.is_ok(),
                            Button::new(if close { "Done" } else { "Apply" }),
                        )
                        .clicked();
                    if !close {
                        cancel = ui.button("Cancel").clicked();
                    }
                });
            });
        if apply {
            if let Dialog::Editor(mut layout) = dialog {
                layout.name = layout.name.trim().to_owned();
                if let Err(e) = self.set_layout(layout) {
                    self.notify(e.to_string());
                }
            }
        } else if cancel || response.should_close() {
            if let Dialog::Bounds { original, .. } = dialog {
                self.scene.window = original;
            }
        } else {
            self.dialog = Some(dialog);
        }
    }
}

fn heading(ui: &mut Ui, title: &str) {
    ui.label(RichText::new(title).font(bold(19.0)));
}

fn bounds(ui: &mut Ui, s: &mut Scene, origin: &mut usize) {
    ui.set_width(466.0);
    heading(ui, "Position & size");
    ui.horizontal(|ui| {
        ui.label("Measure from");
        let choices = &s.layout.monitors;
        ComboBox::from_id_salt("origin")
            .width(260.0)
            .selected_text(name(&choices[*origin]))
            .show_ui(ui, |ui| {
                for (index, m) in choices.iter().enumerate() {
                    ui.selectable_value(origin, index, name(m));
                }
            });
    });
    let base = &s.layout.monitors[*origin];
    let w = &mut s.window;
    let (mut x, mut y) = (w.x - base.x, w.y - base.y);
    Grid::new("coords").spacing(vec2(10.0, 6.0)).show(ui, |ui| {
        for label in ["Left (X)", "Top (Y)", "Width", "Height"] {
            ui.label(label);
        }
        ui.end_row();
        let size = [108.0, 32.0];
        ui.add_sized(
            size,
            DragValue::new(&mut x).range(-65536 - base.x..=65536 - base.x),
        );
        ui.add_sized(
            size,
            DragValue::new(&mut y).range(-65536 - base.y..=65536 - base.y),
        );
        ui.add_sized(size, DragValue::new(&mut w.width).range(1..=8192));
        ui.add_sized(size, DragValue::new(&mut w.height).range(1..=8192));
    });
    w.x = base.x + x;
    w.y = base.y + y;
    let w = s.window;
    ui.colored_label(
        MUTED,
        format!(
            "Desktop position ({}, {}) px   ·   {} visible",
            w.x,
            w.y,
            percent(s.pixels(w.x, s.disconnected), w.area())
        ),
    );
}

fn editor(ui: &mut Ui, layout: &mut Desk) {
    ui.set_width(658.0);
    heading(ui, "Edit layout");
    ui.horizontal(|ui| {
        ui.label("Name");
        ui.add(
            TextEdit::singleline(&mut layout.name)
                .char_limit(60)
                .desired_width(390.0),
        );
    });
    let mut remove = None;
    ScrollArea::vertical()
        .max_height((ui.ctx().screen_rect().height() - 306.0).max(130.0))
        .show(ui, |ui| {
            Grid::new("layout-editor")
                .spacing(vec2(8.0, 6.0))
                .show(ui, |ui| {
                    for field in ["Display ID", "X", "Y", "Width", "Height", "Scale (%)", ""] {
                        ui.label(field);
                    }
                    ui.end_row();
                    for (i, m) in layout.monitors.iter_mut().enumerate() {
                        ui.add(
                            TextEdit::singleline(&mut m.id)
                                .char_limit(32)
                                .desired_width(138.0),
                        );
                        for v in [&mut m.x, &mut m.y] {
                            ui.add_sized([78.0, 30.0], DragValue::new(v).range(-32768..=32767));
                        }
                        for v in [&mut m.width, &mut m.height] {
                            ui.add_sized([78.0, 30.0], DragValue::new(v).range(320..=8192));
                        }
                        ui.add_sized([78.0, 30.0], DragValue::new(&mut m.scale).range(100..=500));
                        if ui.button("×").on_hover_text("Remove display").clicked() {
                            remove = Some(i);
                        }
                        ui.end_row();
                    }
                });
        });
    if let Some(i) = remove {
        layout.monitors.remove(i);
    }
    if ui
        .add_enabled(layout.monitors.len() < 8, Button::new("+ Add display"))
        .clicked()
    {
        let east = layout.monitors.iter().max_by_key(|m| m.right());
        let mut n = 1;
        while layout
            .monitors
            .iter()
            .any(|m| m.id == format!("display-{n}"))
        {
            n += 1;
        }
        layout.monitors.push(Monitor {
            id: format!("display-{n}"),
            x: east.map_or(0, Monitor::right),
            y: east.map_or(0, |m| m.y),
            width: 1920,
            height: 1080,
            scale: 100,
        });
    }
    ui.colored_label(
        MUTED,
        "Place the primary display at (0, 0). Adjacent displays must share an edge.",
    );
}

fn graph(ui: &mut Ui, s: &mut Scene, xs: &[i32]) {
    ui.set_width(540.0);
    heading(ui, "Visibility by horizontal position");
    let (start, end) = (xs[0], xs[xs.len() - 1]);
    let (r, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), 158.0), Sense::click_and_drag());
    let r = r.shrink(5.0);
    if let Some(mouse) = response.interact_pointer_pos() {
        s.window.x = remap_clamp(mouse.x, r.x_range(), start as f32..=end as f32).round() as i32;
    }
    let p = ui.painter();
    for ratio in [0.0, 0.5, 1.0] {
        let y = r.top() + ratio * r.height();
        line(p, pos2(r.left(), y), pos2(r.right(), y));
    }
    let point = |x, unplug| {
        let visible = s.pixels(x, unplug) as f32 / s.window.area() as f32;
        pos2(
            remap(x as f32, start as f32..=end as f32, r.x_range()),
            r.bottom() - r.height() * visible,
        )
    };
    for (unplug, color) in [(false, MUTED), (true, ORANGE)] {
        let path = xs.iter().map(|&x| point(x, unplug)).collect();
        p.add(Shape::line(path, Stroke::new(1.7_f32, color)));
    }
    let marker = point(s.window.x, s.disconnected);
    p.vline(marker.x, r.y_range(), Stroke::new(1.0_f32, TEXT));
    p.circle_filled(marker, 4.0, TEXT);
    ui.spacing_mut().slider_width = ui.available_width();
    ui.add(
        Slider::new(&mut s.window.x, start..=end)
            .show_value(false)
            .step_by(1.0),
    );
    ui.horizontal(|ui| {
        ui.colored_label(MUTED, "—  Connected");
        ui.colored_label(
            ORANGE,
            format!("—  Without {}", name(&s.layout.monitors[s.target])),
        );
    });
    ui.horizontal(|ui| {
        ui.label("Left edge");
        ui.add(
            DragValue::new(&mut s.window.x)
                .range(start..=end)
                .suffix(" px"),
        );
        ui.label(format!(
            "{} visible",
            percent(s.pixels(s.window.x, s.disconnected), s.window.area())
        ));
    });
}
