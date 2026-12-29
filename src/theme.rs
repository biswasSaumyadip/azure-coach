use std::sync::Arc;

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle,
    Visuals,
};

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color32,
    pub card: Color32,
    pub raised: Color32,
    pub hover: Color32,
    pub line: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub on_accent: Color32,
    pub danger: Color32,
    pub warn: Color32,
    pub ok: Color32,
    pub code_bg: Color32,
}

const DARK: Palette = Palette {
    bg: Color32::from_rgb(11, 16, 24),
    card: Color32::from_rgb(18, 26, 38),
    raised: Color32::from_rgb(24, 34, 48),
    hover: Color32::from_rgb(32, 46, 64),
    line: Color32::from_rgb(42, 58, 78),
    text: Color32::from_rgb(232, 238, 245),
    muted: Color32::from_rgb(148, 164, 184),
    accent: Color32::from_rgb(56, 152, 236),
    accent_soft: Color32::from_rgb(28, 58, 92),
    on_accent: Color32::from_rgb(8, 18, 30),
    danger: Color32::from_rgb(242, 132, 132),
    warn: Color32::from_rgb(232, 188, 92),
    ok: Color32::from_rgb(92, 196, 140),
    code_bg: Color32::from_rgb(8, 12, 18),
};

pub fn palette() -> Palette {
    DARK
}

pub fn icons() -> FontFamily {
    FontFamily::Name("icons".into())
}

fn load_font(fonts: &mut FontDefinitions, name: &str, file: &str) -> bool {
    let path = std::env::var_os("WINDIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from(r"C:\Windows"))
        .join("Fonts")
        .join(file);
    let Ok(bytes) = std::fs::read(path) else {
        return false;
    };
    fonts
        .font_data
        .insert(name.into(), Arc::new(FontData::from_owned(bytes)));
    true
}

pub fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    if load_font(&mut fonts, "segoe", "segoeui.ttf") {
        if let Some(list) = fonts.families.get_mut(&FontFamily::Proportional) {
            list.insert(0, "segoe".into());
        }
    }
    if load_font(&mut fonts, "cascadia", "CascadiaMono.ttf")
        || load_font(&mut fonts, "cascadia", "consola.ttf")
    {
        if let Some(list) = fonts.families.get_mut(&FontFamily::Monospace) {
            list.insert(0, "cascadia".into());
        }
    }
    let icon_loaded = load_font(&mut fonts, "segoe-icons", "SegoeIcons.ttf")
        || load_font(&mut fonts, "segoe-icons", "segmdl2.ttf");
    if icon_loaded {
        fonts
            .families
            .insert(icons(), vec!["segoe-icons".into()]);
        if let Some(list) = fonts.families.get_mut(&FontFamily::Proportional) {
            list.push("segoe-icons".into());
        }
    } else {
        let fallback = fonts
            .families
            .get(&FontFamily::Proportional)
            .cloned()
            .unwrap_or_default();
        fonts.families.insert(icons(), fallback);
    }
    ctx.set_fonts(fonts);

    let mut style = (*ctx.style()).clone();
    style.text_styles.insert(TextStyle::Heading, FontId::proportional(24.0));
    style.text_styles.insert(TextStyle::Body, FontId::proportional(15.5));
    style.text_styles.insert(TextStyle::Button, FontId::proportional(14.5));
    style.text_styles.insert(TextStyle::Small, FontId::proportional(12.5));
    style.text_styles.insert(TextStyle::Monospace, FontId::monospace(13.5));
    style.spacing.item_spacing = egui::vec2(10.0, 8.0);
    style.spacing.button_padding = egui::vec2(14.0, 7.0);
    ctx.set_style(style);

    let p = palette();
    let mut v = Visuals::dark();
    v.panel_fill = p.bg;
    v.window_fill = p.card;
    v.extreme_bg_color = p.code_bg;
    v.faint_bg_color = p.raised;
    v.override_text_color = Some(p.text);
    v.widgets.noninteractive.bg_fill = p.card;
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text);
    v.widgets.inactive.bg_fill = p.raised;
    v.widgets.hovered.bg_fill = p.hover;
    v.widgets.active.bg_fill = p.accent_soft;
    v.widgets.open.bg_fill = p.hover;
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text);
    v.widgets.active.fg_stroke = Stroke::new(1.0_f32, p.text);
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.line);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.accent.linear_multiply(0.55));
    v.selection.bg_fill = p.accent.linear_multiply(0.35);
    v.selection.stroke = Stroke::new(1.0_f32, p.accent);
    v.widgets.inactive.corner_radius = CornerRadius::same(8);
    v.widgets.hovered.corner_radius = CornerRadius::same(8);
    v.widgets.active.corner_radius = CornerRadius::same(8);
    v.window_corner_radius = CornerRadius::same(10);
    ctx.set_visuals(v);
}
