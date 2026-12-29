use std::sync::Arc;

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle,
    Visuals,
};

#[derive(Clone, Copy)]
pub struct Palette {
    /// Reading area.
    pub page: Color32,
    /// Sidebar and quiet surfaces.
    pub side: Color32,
    pub hover: Color32,
    pub line: Color32,
    /// Outline for text boxes and secondary buttons.
    pub outline: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_soft: Color32,
    pub on_accent: Color32,
    pub danger: Color32,
    pub danger_soft: Color32,
    pub warn: Color32,
    pub warn_soft: Color32,
    pub ok: Color32,
    pub ok_soft: Color32,
    pub code_bg: Color32,
}

const LIGHT: Palette = Palette {
    page: Color32::WHITE,
    side: Color32::from_rgb(245, 246, 248),
    hover: Color32::from_rgb(233, 236, 240),
    line: Color32::from_rgb(222, 226, 231),
    outline: Color32::from_rgb(138, 143, 150),
    text: Color32::from_rgb(27, 31, 36),
    muted: Color32::from_rgb(87, 94, 104),
    accent: Color32::from_rgb(15, 108, 189),
    accent_hover: Color32::from_rgb(12, 88, 154),
    accent_soft: Color32::from_rgb(229, 240, 250),
    on_accent: Color32::WHITE,
    danger: Color32::from_rgb(176, 32, 28),
    danger_soft: Color32::from_rgb(253, 237, 236),
    warn: Color32::from_rgb(132, 80, 0),
    warn_soft: Color32::from_rgb(255, 245, 222),
    ok: Color32::from_rgb(14, 104, 58),
    ok_soft: Color32::from_rgb(231, 245, 236),
    code_bg: Color32::from_rgb(246, 247, 249),
};

/// Corner radius for buttons, inputs, boxes and rows.
pub const RADIUS: u8 = 6;

/// Text sizes. Everything on screen uses one of these.
pub const SMALL: f32 = 13.0;
pub const BODY: f32 = 15.0;
pub const SECTION: f32 = 17.0;
pub const TITLE: f32 = 25.0;

pub fn palette() -> Palette {
    LIGHT
}

pub fn icons() -> FontFamily {
    FontFamily::Name("icons".into())
}

pub fn semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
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

fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    if load_font(&mut fonts, "segoe", "segoeui.ttf") {
        if let Some(list) = fonts.families.get_mut(&FontFamily::Proportional) {
            list.insert(0, "segoe".into());
        }
    }
    // Cascadia Mono is a variable font and egui draws it too heavy.
    if load_font(&mut fonts, "consolas", "consola.ttf") {
        if let Some(list) = fonts.families.get_mut(&FontFamily::Monospace) {
            list.insert(0, "consolas".into());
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
    }
    let regular = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    if !icon_loaded {
        fonts.families.insert(icons(), regular.clone());
    }
    // Semibold falls back to the regular face for anything it lacks.
    let mut heavy = regular;
    if load_font(&mut fonts, "segoe-semibold", "seguisb.ttf") {
        heavy.insert(0, "segoe-semibold".into());
    }
    fonts.families.insert(semibold(), heavy);
    ctx.set_fonts(fonts);
}

pub fn install(ctx: &egui::Context) {
    install_fonts(ctx);
    // Stay light even when Windows is set to dark.
    ctx.set_theme(egui::Theme::Light);

    let p = palette();
    let mut v = Visuals::light();
    v.panel_fill = p.page;
    v.window_fill = p.page;
    v.window_stroke = Stroke::new(1.0_f32, p.line);
    v.extreme_bg_color = p.page;
    v.faint_bg_color = p.side;
    v.code_bg_color = p.code_bg;
    v.hyperlink_color = p.accent;
    v.warn_fg_color = p.warn;
    v.error_fg_color = p.danger;
    v.indent_has_left_vline = false;
    v.selection.bg_fill = Color32::from_rgb(190, 220, 247);
    v.selection.stroke = Stroke::new(1.0_f32, p.accent);
    v.window_corner_radius = CornerRadius::same(RADIUS + 2);
    v.menu_corner_radius = CornerRadius::same(RADIUS);

    // (state, fill, outline)
    let w = &mut v.widgets;
    for (state, fill, outline) in [
        (&mut w.noninteractive, p.side, p.line),
        (&mut w.inactive, p.page, p.outline),
        (&mut w.hovered, p.hover, p.accent),
        (&mut w.active, p.accent_soft, p.accent),
        (&mut w.open, p.hover, p.outline),
    ] {
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.bg_stroke = Stroke::new(1.0_f32, outline);
        state.fg_stroke = Stroke::new(1.0_f32, p.text);
        state.corner_radius = CornerRadius::same(RADIUS);
        state.expansion = 0.0;
    }

    ctx.style_mut_of(egui::Theme::Light, |style| {
        style.visuals = v;
        let sizes = [
            (TextStyle::Heading, FontId::new(TITLE, semibold())),
            (TextStyle::Body, FontId::proportional(BODY)),
            (TextStyle::Button, FontId::proportional(14.0)),
            (TextStyle::Small, FontId::proportional(SMALL)),
            (TextStyle::Monospace, FontId::monospace(14.0)),
        ];
        style.text_styles.extend(sizes);
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(14.0, 6.0);
        style.spacing.interact_size.y = 30.0;
        style.spacing.indent = 18.0;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(c: Color32) -> f32 {
        let channel = |v: u8| {
            let v = f32::from(v) / 255.0;
            if v <= 0.03928 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(c.r()) + 0.7152 * channel(c.g()) + 0.0722 * channel(c.b())
    }

    fn contrast(a: Color32, b: Color32) -> f32 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn text_stays_readable_on_every_surface() {
        let p = palette();
        for (name, text, surface) in [
            ("text on page", p.text, p.page),
            ("text on hover", p.text, p.hover),
            ("muted on page", p.muted, p.page),
            ("muted on side", p.muted, p.side),
            ("muted on hover", p.muted, p.hover),
            ("muted on code", p.muted, p.code_bg),
            ("muted on accent soft", p.muted, p.accent_soft),
            ("accent on page", p.accent, p.page),
            ("accent on side", p.accent, p.side),
            ("accent on soft", p.accent, p.accent_soft),
            ("button text", p.on_accent, p.accent),
            ("button text hovered", p.on_accent, p.accent_hover),
            ("danger", p.danger, p.danger_soft),
            ("warn", p.warn, p.warn_soft),
            ("ok", p.ok, p.ok_soft),
        ] {
            let ratio = contrast(text, surface);
            assert!(ratio >= 4.5, "{name} is only {ratio:.2}:1");
        }
        assert!(contrast(p.outline, p.page) >= 3.0, "input outline");
    }
}
