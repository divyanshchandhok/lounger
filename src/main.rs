#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]

mod bindings;
mod config;
mod engine;
mod input;
mod keyboard;
mod keys;
mod model;
mod output;
mod overlay;
mod profile;
mod ui;
mod window;

use eframe::egui;

fn arg_value(flag: &str) -> Option<String> {
    let args: Vec<String> = std::env::args().collect();
    args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1).cloned())
}

fn main() -> eframe::Result {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info,wgpu=warn,naga=warn,eframe=warn,egui_wgpu=warn"))
        .init();

    if std::env::args().any(|a| a == "--overlay") {
        return ui::overlay_app::run();
    }

    let paths = config::Paths::discover();
    if let Err(e) = paths.ensure() {
        log::error!("could not create config directory {}: {e}", paths.root.display());
    }
    log::info!("config directory: {}", paths.root.display());

    let start_page = arg_value("--page").and_then(|p| ui::Page::from_name(&p)).unwrap_or(ui::Page::Dashboard);
    // Lets compositor rules target a specific instance (e.g. a preview build).
    let app_id = std::env::var("LOUNGER_APP_ID").unwrap_or_else(|_| "lounger".into());

    let window = window::spawn_watcher();
    let engine = engine::spawn(paths.clone(), window.clone());

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Lounger")
            .with_app_id(app_id)
            .with_inner_size([1180.0, 780.0])
            .with_min_inner_size([860.0, 600.0]),
        ..Default::default()
    };

    eframe::run_native("lounger", options, Box::new(move |cc| Ok(Box::new(ui::App::new(cc, paths, engine, window, start_page)))))
}
