use eframe::egui::*;

pub const BASE: Color32 = Color32::from_gray(31);
pub const PANEL: Color32 = Color32::from_gray(35);
pub const SURFACE: Color32 = Color32::from_gray(40);
pub const LINE: Color32 = Color32::from_gray(63);
pub const MUTED: Color32 = Color32::from_gray(182);
pub const TEXT: Color32 = Color32::from_gray(242);
pub const ORANGE: Color32 = Color32::from_rgb(240, 158, 66);
pub const SHADES: [u8; 8] = [173, 239, 135, 205, 162, 218, 150, 195];

pub fn setup(ctx: &Context) {
    ctx.set_theme(Theme::Dark);
    let mut fonts = FontDefinitions::default();
    let dir = std::path::PathBuf::from(std::env::var_os("WINDIR").unwrap_or("C:\\Windows".into()))
        .join("Fonts");
    for (family, file) in [
        (FontFamily::Proportional, "segoeui.ttf"),
        (FontFamily::Name("heading".into()), "seguisb.ttf"),
        (FontFamily::Name("symbol".into()), "segmdl2.ttf"),
    ] {
        let mut fallback = fonts.families[&FontFamily::Proportional].clone();
        if let Ok(bytes) = std::fs::read(dir.join(file)) {
            fonts
                .font_data
                .insert(file.to_owned(), FontData::from_owned(bytes).into());
            fallback.insert(0, file.to_owned());
        }
        fonts.families.insert(family, fallback);
    }
    ctx.set_fonts(fonts);
    ctx.style_mut(|style| {
        style.animation_time = 0.06;
        style.spacing.interact_size.y = 31.0;
        style.spacing.button_padding = vec2(10.0, 5.0);
        style.spacing.item_spacing = vec2(8.0, 8.0);
        for id in [TextStyle::Button, TextStyle::Body] {
            style.text_styles.insert(id, reg(14.0));
        }
        let v = &mut style.visuals;
        v.panel_fill = BASE;
        v.window_fill = SURFACE;
        v.window_stroke = Stroke::new(1.0_f32, Color32::from_gray(77));
        v.window_corner_radius = 6.into();
        v.extreme_bg_color = Color32::from_gray(25);
        v.selection.bg_fill = Color32::from_gray(72);
        v.selection.stroke = Stroke::new(1.0_f32, ORANGE);
        v.widgets.noninteractive.fg_stroke.color = TEXT;
        for (state, gray) in [
            (&mut v.widgets.inactive, 40),
            (&mut v.widgets.hovered, 52),
            (&mut v.widgets.active, 62),
            (&mut v.widgets.open, 52),
        ] {
            state.fg_stroke.color = TEXT;
            state.bg_stroke = Stroke::new(1.0_f32, Color32::from_gray(gray + 38));
            state.weak_bg_fill = Color32::from_gray(gray);
            state.bg_fill = state.weak_bg_fill;
            state.corner_radius = 4.into();
            state.expansion = 0.0;
        }
    });
}

pub fn reg(size: f32) -> FontId {
    FontId::proportional(size)
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("heading".into()))
}

pub fn symbol(p: &Painter, at: Pos2, glyph: char, size: f32, color: Color32) {
    p.text(
        at,
        Align2::CENTER_CENTER,
        glyph,
        FontId::new(size, FontFamily::Name("symbol".into())),
        color,
    );
}

pub fn box_at(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}

pub fn line(p: &Painter, a: Pos2, b: Pos2) {
    p.line_segment([a, b], Stroke::new(1.0_f32, LINE));
}

pub fn number(n: u64) -> String {
    let mut s = n.to_string();
    for i in (1..s.len()).rev().skip(2).step_by(3) {
        s.insert(i, ',');
    }
    s
}

#[derive(Clone, Copy)]
pub enum Kind {
    Text,
    Default,
    Primary,
}

pub fn action(ui: &mut Ui, r: Rect, label: &str, icon: char, kind: Kind) -> Response {
    let response = ui
        .interact(r, ui.id().with(label), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, label));
    let hot = response.hovered() || response.has_focus();
    let (fg, bg, border) = match kind {
        Kind::Text => (
            if hot { Color32::WHITE } else { TEXT },
            if hot { 54 } else { 0 },
            false,
        ),
        Kind::Default => (TEXT, if hot { 52 } else { 39 }, true),
        Kind::Primary => (Color32::from_gray(24), if hot { 255 } else { 237 }, false),
    };
    let p = ui.painter();
    if bg != 0 {
        p.rect_filled(r, 4, Color32::from_gray(bg));
    }
    if border || response.has_focus() {
        p.rect_stroke(
            r,
            4,
            Stroke::new(
                1.0_f32,
                if response.has_focus() {
                    ORANGE
                } else {
                    Color32::from_gray(76)
                },
            ),
            StrokeKind::Inside,
        );
    }
    let font = if matches!(kind, Kind::Text) {
        reg(14.0)
    } else {
        bold(14.0)
    };
    let run = p.layout_no_wrap(label.to_string(), font, fg);
    let x = r.center().x - (run.size().x + 23.0) * 0.5;
    symbol(p, pos2(x + 7.0, r.center().y), icon, 14.0, fg);
    p.galley(pos2(x + 23.0, r.center().y - run.size().y * 0.5), run, fg);
    response
}

pub fn dropdown(ui: &mut Ui, r: Rect, key: &str, title: String, add: impl FnOnce(&mut Ui)) {
    let mut area = ui.new_child(
        UiBuilder::new()
            .id_salt(key)
            .max_rect(r)
            .layout(Layout::top_down(Align::Min)),
    );
    area.spacing_mut().interact_size.y = r.height();
    ComboBox::from_id_salt(key)
        .width(r.width())
        .truncate()
        .selected_text(title)
        .icon(|ui, r, _, _| {
            let c = r.center();
            ui.painter().add(Shape::line(
                vec![
                    c + vec2(-4.0, -2.0),
                    c + vec2(0.0, 2.0),
                    c + vec2(4.0, -2.0),
                ],
                Stroke::new(1.2_f32, MUTED),
            ));
        })
        .show_ui(&mut area, add);
}
