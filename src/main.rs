#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod check;
mod coach;
mod content;
mod glossary;
mod mcq;
mod model;
mod progress;
mod shortcuts;
#[cfg(test)]
mod snapshot;
mod theme;
mod ui;
mod vars;
mod widgets;

use eframe::egui::ViewportBuilder;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size([1180.0, 780.0])
            .with_min_inner_size([960.0, 620.0])
            .with_title("Azure Coach")
            .with_icon(app_icon()),
        ..Default::default()
    };
    eframe::run_native(
        "Azure Coach",
        options,
        Box::new(|cc| {
            theme::install(&cc.egui_ctx);
            Ok(Box::new(ui::CoachApp::new()))
        }),
    )
}

fn app_icon() -> eframe::egui::IconData {
    const RGBA: &[u8] = include_bytes!("../assets/azure-coach-64.rgba");
    eframe::egui::IconData {
        rgba: RGBA.to_vec(),
        width: 64,
        height: 64,
    }
}
