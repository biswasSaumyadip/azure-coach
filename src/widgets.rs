//! Small painted pieces shared by every screen.

use std::sync::Arc;

use eframe::egui::{
    self, epaint::PathStroke, Align, Align2, Color32, CornerRadius, FontId, Frame, Galley, Layout,
    Margin, Pos2, Rect, Response, RichText, Sense, Shape, Stroke, StrokeKind, Ui, WidgetInfo,
    WidgetType,
};

use crate::theme::{self, Palette, RADIUS};

pub const ICON_DONE: char = '\u{E73E}';
pub const ICON_LOCKED: char = '\u{E72E}';
const ICON_CLOSED: char = '\u{E76C}';
const ICON_OPEN: char = '\u{E70D}';

/// Longest comfortable line of text.
const READING_WIDTH: f32 = 720.0;

/// A scrolling page with the scroll bar at the window edge and text at a readable width.
pub fn page(ui: &mut Ui, id: impl std::hash::Hash, add: impl FnOnce(&mut Ui)) {
    page_width(ui, id, Some(READING_WIDTH), add);
}

/// Same as [`page`], but the content uses the full window width.
pub fn wide_page(ui: &mut Ui, id: impl std::hash::Hash, add: impl FnOnce(&mut Ui)) {
    page_width(ui, id, None, add);
}

fn page_width(ui: &mut Ui, id: impl std::hash::Hash, max_width: Option<f32>, add: impl FnOnce(&mut Ui)) {
    egui::ScrollArea::vertical()
        .id_salt(id)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            Frame::new()
                .inner_margin(Margin {
                    left: 32,
                    right: 32,
                    top: 26,
                    bottom: 32,
                })
                .show(ui, |ui| {
                    let width = match max_width {
                        Some(max) => ui.available_width().min(max),
                        None => ui.available_width(),
                    };
                    ui.set_width(width);
                    add(ui);
                });
        });
}

pub fn title(ui: &mut Ui, text: &str) {
    ui.label(heavy(text, theme::TITLE));
}

pub fn subtitle(ui: &mut Ui, p: Palette, text: &str) {
    ui.label(RichText::new(text).color(p.muted));
    ui.add_space(14.0);
}

/// A heading inside a page, with space above it.
pub fn section(ui: &mut Ui, text: &str) {
    ui.add_space(18.0);
    ui.label(heavy(text, theme::SECTION));
    ui.add_space(2.0);
}

/// A label for one part of a step.
pub fn part(ui: &mut Ui, text: &str) {
    ui.add_space(14.0);
    ui.label(heavy(text, theme::BODY));
}

pub fn heavy(text: &str, size: f32) -> RichText {
    RichText::new(text).size(size).family(theme::semibold())
}

pub fn small(p: Palette, text: impl Into<String>) -> RichText {
    RichText::new(text).size(theme::SMALL).color(p.muted)
}

/// Lesson text. Paragraphs get space between them, and drawings keep their alignment.
pub fn prose(ui: &mut Ui, text: &str) {
    for (i, block) in paragraphs(text).into_iter().enumerate() {
        if i > 0 {
            ui.add_space(5.0);
        }
        if is_drawing(&block) {
            ui.label(RichText::new(block).monospace().line_height(Some(20.0)));
        } else {
            ui.label(RichText::new(block).line_height(Some(22.0)));
        }
    }
}

fn paragraphs(text: &str) -> Vec<String> {
    let mut blocks = vec![String::new()];
    for line in text.trim_matches(['\r', '\n']).lines() {
        if line.trim().is_empty() {
            blocks.push(String::new());
            continue;
        }
        let block = blocks.last_mut().expect("starts with one block");
        if !block.is_empty() {
            block.push('\n');
        }
        block.push_str(line.trim_end());
    }
    blocks.retain(|b| !b.is_empty());
    blocks
}

fn is_drawing(block: &str) -> bool {
    block.lines().any(|l| l.contains("-->") || l.starts_with("  ["))
}

pub fn bullet(ui: &mut Ui, text: &str) {
    ui.horizontal_top(|ui| {
        ui.label("\u{2022}");
        ui.vertical(|ui| ui.label(text));
    });
}

pub fn primary_button(ui: &mut Ui, p: Palette, enabled: bool, label: &str) -> Response {
    if !enabled {
        return ui.add_enabled(false, egui::Button::new(label));
    }
    ui.scope(|ui| {
        let widgets = &mut ui.visuals_mut().widgets;
        for (state, fill) in [
            (&mut widgets.inactive, p.accent),
            (&mut widgets.hovered, p.accent_hover),
            (&mut widgets.active, p.accent_hover),
        ] {
            state.weak_bg_fill = fill;
            state.bg_stroke = Stroke::NONE;
        }
        ui.add(egui::Button::new(
            RichText::new(label).color(p.on_accent).family(theme::semibold()),
        ))
    })
    .inner
}

/// A button with no outline until hovered, for actions that should stay quiet.
pub fn quiet_button(ui: &mut Ui, p: Palette, label: &str) -> Response {
    ui.scope(|ui| {
        let widgets = &mut ui.visuals_mut().widgets;
        widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
        for state in [&mut widgets.inactive, &mut widgets.hovered, &mut widgets.active] {
            state.bg_stroke = Stroke::NONE;
        }
        ui.spacing_mut().button_padding.x = 8.0;
        ui.add(egui::Button::new(RichText::new(label).color(p.accent)))
    })
    .inner
}

#[derive(Clone, Copy)]
pub enum Tone {
    Info,
    Good,
    Warn,
    Bad,
}

impl Tone {
    fn colors(self, p: Palette) -> (Color32, Color32) {
        match self {
            Tone::Info => (p.accent, p.accent_soft),
            Tone::Good => (p.ok, p.ok_soft),
            Tone::Warn => (p.warn, p.warn_soft),
            Tone::Bad => (p.danger, p.danger_soft),
        }
    }
}

/// A tinted message box. The heading carries the tone, the rest is normal text.
pub fn message(ui: &mut Ui, p: Palette, tone: Tone, heading: &str, add: impl FnOnce(&mut Ui)) -> Response {
    let (strong, soft) = tone.colors(p);
    Frame::new()
        .fill(soft)
        .corner_radius(CornerRadius::same(RADIUS))
        .inner_margin(Margin::symmetric(14, 11))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            if !heading.is_empty() {
                ui.label(heavy(heading, theme::BODY).color(strong));
            }
            add(ui);
        })
        .response
}

pub fn command_block(ui: &mut Ui, p: Palette, label: &str, command: &str) {
    ui.add_space(4.0);
    Frame::new()
        .fill(p.code_bg)
        .stroke(Stroke::new(1.0_f32, p.line))
        .corner_radius(CornerRadius::same(RADIUS))
        .inner_margin(Margin {
            left: 14,
            right: 8,
            top: 6,
            bottom: 12,
        })
        .show(ui, |ui| {
            let copied_at = ui.id().with(("copied", command));
            let now = ui.input(|i| i.time);
            let recent = ui
                .data(|d| d.get_temp::<f64>(copied_at))
                .is_some_and(|at| now - at < 1.5);
            ui.horizontal(|ui| {
                ui.label(small(p, label));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if quiet_button(ui, p, if recent { "Copied" } else { "Copy" }).clicked() {
                        ui.ctx().copy_text(command.to_string());
                        ui.data_mut(|d| d.insert_temp(copied_at, now));
                        ui.ctx()
                            .request_repaint_after(std::time::Duration::from_millis(1600));
                    }
                });
            });
            ui.label(
                RichText::new(command.trim_end())
                    .monospace()
                    .line_height(Some(20.0)),
            );
        });
}

pub fn progress_bar(ui: &mut Ui, p: Palette, width: f32, fraction: f32) {
    let height = 5.0;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), Sense::hover());
    let round = CornerRadius::same(3);
    ui.painter().rect_filled(rect, round, p.line);
    if fraction > 0.0 {
        let filled = (width * fraction.min(1.0)).max(height);
        let fill = Rect::from_min_size(rect.min, egui::vec2(filled, height));
        ui.painter().rect_filled(fill, round, p.accent);
    }
}

/// One segment per step, filled up to and including the current one.
pub fn step_bar(ui: &mut Ui, p: Palette, current: usize, total: usize) {
    let total = total.max(1);
    let gap = 4.0;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 5.0), Sense::hover());
    let width = (rect.width() - gap * (total as f32 - 1.0)) / total as f32;
    for i in 0..total {
        let left = rect.left() + i as f32 * (width + gap);
        ui.painter().rect_filled(
            Rect::from_min_size(egui::pos2(left, rect.top()), egui::vec2(width, rect.height())),
            CornerRadius::same(3),
            if i <= current { p.accent } else { p.line },
        );
    }
}

pub fn chip(ui: &mut Ui, p: Palette, text: &str) -> Response {
    let galley = wrapped(ui, text, FontId::proportional(theme::SMALL), p.text, f32::INFINITY);
    let (rect, response) = ui.allocate_exact_size(galley.size() + egui::vec2(18.0, 8.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::same(RADIUS), p.accent_soft);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, p.text);
    response
}

/// A round Back or Forward button. The arrow is drawn here, not taken from a font.
pub fn circle_nav_button(
    ui: &mut Ui,
    p: Palette,
    back: bool,
    enabled: bool,
    tip: &str,
) -> Response {
    let size = 28.0;
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(size, size), sense);
    let fill = if enabled && (response.hovered() || response.is_pointer_button_down_on()) {
        p.hover
    } else {
        p.side
    };
    let arrow = if !enabled {
        p.muted
    } else if response.hovered() || response.is_pointer_button_down_on() {
        p.accent_hover
    } else {
        p.accent
    };
    ui.painter().circle_filled(rect.center(), size / 2.0, fill);
    ui.painter().circle_stroke(
        rect.center(),
        size / 2.0 - 0.5,
        Stroke::new(1.0_f32, p.line),
    );
    if enabled && response.has_focus() {
        ui.painter().circle_stroke(
            rect.center(),
            size / 2.0 - 0.75,
            Stroke::new(1.5_f32, p.accent),
        );
    }
    paint_nav_arrow(ui, rect.center(), back, arrow);
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, tip));
    if enabled {
        response.on_hover_text(tip)
    } else {
        response
    }
}

/// A sharp filled arrow with a bold shaft and a crisp head.
fn paint_nav_arrow(ui: &Ui, center: Pos2, back: bool, color: Color32) {
    let dir = if back { -1.0 } else { 1.0 };
    let map = |x: f32, y: f32| Pos2::new(center.x + dir * x, center.y + y);

    let tip = map(7.1, 0.0);
    let top = map(0.35, -4.55);
    let bot = map(0.35, 4.55);
    let head = if back {
        vec![tip, top, bot]
    } else {
        vec![tip, bot, top]
    };
    ui.painter()
        .add(Shape::convex_polygon(head, color, PathStroke::NONE));

    let tail = map(-6.35, 0.0);
    let neck = map(1.2, 0.0);
    let shaft = Rect::from_min_max(
        Pos2::new(tail.x.min(neck.x), center.y - 1.65),
        Pos2::new(tail.x.max(neck.x), center.y + 1.65),
    );
    ui.painter()
        .rect_filled(shaft, CornerRadius::ZERO, color);
}

/// A compact top-bar tab. The current screen is marked in accent.
/// Width and height always follow the semibold face, so selecting a tab cannot
/// shove the rest of the bar when the label gets heavier.
pub fn tab(ui: &mut Ui, p: Palette, selected: bool, label: &str) -> bool {
    let color = if selected { p.accent } else { p.text };
    let draw_font = FontId::new(
        14.0,
        if selected {
            theme::semibold()
        } else {
            egui::FontFamily::Proportional
        },
    );
    let size_galley = wrapped(
        ui,
        label,
        FontId::new(14.0, theme::semibold()),
        color,
        f32::INFINITY,
    );
    let galley = wrapped(ui, label, draw_font, color, f32::INFINITY);
    let size = size_galley.size() + egui::vec2(16.0, 10.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    row_background(ui, p, rect, &response, selected, true);
    ui.painter().galley(
        egui::pos2(
            rect.center().x - galley.size().x / 2.0,
            rect.center().y - galley.size().y / 2.0,
        ),
        galley,
        color,
    );
    describe(&response, true, selected, label);
    response.clicked()
}

/// A quiet link used for "All phases" in the lesson sidebar.
pub fn side_link(ui: &mut Ui, p: Palette, label: &str) -> bool {
    let galley = wrapped(
        ui,
        label,
        FontId::new(14.0, theme::semibold()),
        p.accent,
        ui.available_width() - 16.0,
    );
    let height = galley.size().y + 12.0;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), height), Sense::click());
    row_background(ui, p, rect, &response, false, true);
    ui.painter()
        .galley(egui::pos2(rect.left() + 8.0, rect.top() + 6.0), galley, p.accent);
    describe(&response, true, false, label);
    response.clicked()
}

/// A phase heading. Click to open or close its lessons.
pub fn phase_header(ui: &mut Ui, p: Palette, open: bool, title: &str, count: &str) -> bool {
    let width = ui.available_width();
    let count_font = FontId::proportional(theme::SMALL);
    let count_galley = wrapped(ui, count, count_font, p.muted, f32::INFINITY);
    let galley = wrapped(
        ui,
        title,
        FontId::new(14.0, theme::semibold()),
        p.text,
        width - 28.0 - count_galley.size().x - 18.0,
    );
    let height = galley.size().y + 12.0;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), Sense::click());
    row_background(ui, p, rect, &response, false, true);
    let first_line = rect.top() + 6.0 + 9.5;
    ui.painter().text(
        egui::pos2(rect.left() + 13.0, first_line),
        Align2::CENTER_CENTER,
        if open { ICON_OPEN } else { ICON_CLOSED },
        FontId::new(10.0, theme::icons()),
        p.muted,
    );
    ui.painter().galley(egui::pos2(rect.left() + 28.0, rect.top() + 6.0), galley, p.text);
    ui.painter().galley(
        egui::pos2(
            rect.right() - 10.0 - count_galley.size().x,
            first_line - count_galley.size().y / 2.0,
        ),
        count_galley,
        p.muted,
    );
    describe(&response, true, open, &format!("{title}, {count} done"));
    response.clicked()
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LessonMark {
    Done,
    Open,
    Locked,
}

pub fn lesson_row(ui: &mut Ui, p: Palette, selected: bool, mark: LessonMark, id: &str, title: &str) -> bool {
    let enabled = mark != LessonMark::Locked;
    let width = ui.available_width();
    let color = if selected {
        p.accent
    } else if enabled {
        p.text
    } else {
        p.muted
    };
    let font = FontId::proportional(13.5);
    let title_left = 62.0;
    let galley = wrapped(ui, title, font.clone(), color, width - title_left - 8.0);
    let height = galley.size().y + 10.0;
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), sense);
    row_background(ui, p, rect, &response, selected, enabled);
    let icon = match mark {
        LessonMark::Done => Some((ICON_DONE, p.ok)),
        LessonMark::Locked => Some((ICON_LOCKED, p.muted)),
        LessonMark::Open => None,
    };
    if let Some((icon, icon_color)) = icon {
        ui.painter().text(
            egui::pos2(rect.left() + 13.0, rect.top() + 14.0),
            Align2::CENTER_CENTER,
            icon,
            FontId::new(11.0, theme::icons()),
            icon_color,
        );
    }
    let top = rect.top() + 5.0;
    ui.painter()
        .text(egui::pos2(rect.left() + 28.0, top), Align2::LEFT_TOP, id, font, color);
    ui.painter()
        .galley(egui::pos2(rect.left() + title_left, top), galley, color);
    describe(&response, enabled, selected, &format!("Lesson {id} {title}"));
    if !enabled {
        response.on_hover_text("Finish the previous lesson to unlock this one.");
        return false;
    }
    response.clicked()
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Idle,
    Selected,
    Right,
    Wrong,
    /// Another choice, after the answer is shown.
    Dimmed,
}

/// One quiz choice as a full-width row.
pub fn answer_row(ui: &mut Ui, p: Palette, state: Answer, letter: char, text: &str) -> bool {
    let live = matches!(state, Answer::Idle | Answer::Selected);
    let (strong, fill) = match state {
        Answer::Selected => (p.accent, p.accent_soft),
        Answer::Right => (p.ok, p.ok_soft),
        Answer::Wrong => (p.danger, p.danger_soft),
        Answer::Idle | Answer::Dimmed => (p.line, p.page),
    };
    let text_color = if state == Answer::Dimmed { p.muted } else { p.text };
    let width = ui.available_width();
    let galley = wrapped(ui, text, FontId::proportional(theme::BODY), text_color, width - 60.0);
    let height = (galley.size().y + 22.0).max(44.0);
    let sense = if live { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), sense);
    let hovered = state == Answer::Idle && response.hovered();
    let round = CornerRadius::same(RADIUS);
    ui.painter()
        .rect_filled(rect, round, if hovered { p.side } else { fill });
    let outlined = state == Answer::Idle && (hovered || response.has_focus());
    ui.painter().rect_stroke(
        rect,
        round,
        Stroke::new(
            if live && !outlined && state == Answer::Idle { 1.0_f32 } else { 1.5_f32 },
            if outlined { p.accent } else { strong },
        ),
        StrokeKind::Inside,
    );
    let letter_color = match state {
        Answer::Idle | Answer::Dimmed => p.muted,
        _ => strong,
    };
    ui.painter().text(
        egui::pos2(rect.left() + 22.0, rect.center().y),
        Align2::CENTER_CENTER,
        letter,
        FontId::new(theme::BODY, theme::semibold()),
        letter_color,
    );
    let text_pos = egui::pos2(rect.left() + 44.0, rect.center().y - galley.size().y / 2.0);
    ui.painter().galley(text_pos, galley, text_color);
    describe(&response, live, state == Answer::Selected, &format!("{letter}. {text}"));
    live && response.clicked()
}

fn row_background(ui: &Ui, p: Palette, rect: Rect, response: &Response, selected: bool, enabled: bool) {
    let round = CornerRadius::same(RADIUS);
    if selected {
        ui.painter().rect_filled(rect, round, p.accent_soft);
    } else if enabled && response.hovered() {
        ui.painter().rect_filled(rect, round, p.hover);
    }
    if response.has_focus() {
        ui.painter()
            .rect_stroke(rect, round, Stroke::new(1.5_f32, p.accent), StrokeKind::Inside);
    }
}

fn wrapped(ui: &Ui, text: &str, font: FontId, color: Color32, width: f32) -> Arc<Galley> {
    ui.painter().layout(text.to_owned(), font, color, width)
}

fn describe(response: &Response, enabled: bool, selected: bool, label: &str) {
    response.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, enabled, selected, label));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drawings_are_told_apart_from_sentences() {
        let blocks = paragraphs("Draw this:\r\n\r\n[Laptop] --> [Storage]\r\n\r\n[vnet]\r\n  [subnet]\r\n\r\n1. First\r\n2. Second\r\n");
        assert_eq!(blocks.len(), 4);
        assert!(!is_drawing(&blocks[0]));
        assert!(is_drawing(&blocks[1]));
        assert!(is_drawing(&blocks[2]));
        assert!(!is_drawing(&blocks[3]));
    }
}
