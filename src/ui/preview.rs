//! Renders every page offscreen to `target/ui-preview/*.png`.
//! Run with `cargo test ui_preview -- --ignored --nocapture`.

use egui_kittest::Harness;

use super::{App, Page};
use crate::config::Paths;
use crate::engine::{EngineHandle, Mode, PauseReason, Snapshot};
use crate::input::PadInfo;
use crate::model::{Input, Mods, PadState, Vec2};
use crate::window::{WindowInfo, WindowState};

fn sample_snapshot() -> Snapshot {
    let mut pad = PadState { connected: true, left_stick: Vec2 { x: 0.55, y: 0.3 }, right_trigger: 0.6, ..Default::default() };
    pad.buttons.insert(Input::A.button().unwrap_or_default());
    Snapshot {
        mode: Mode::App("Firefox".into()),
        pad,
        pads: vec![PadInfo { name: "Xbox Wireless Controller".into(), battery: Some(78) }],
        mods: Mods::NONE,
        window: Some(WindowInfo {
            process: "firefox".into(),
            app_id: "firefox".into(),
            title: "Lounger — GitHub — Mozilla Firefox".into(),
            fullscreen: false,
        }),
        window_backend: Some("hyprland"),
        recent_apps: vec!["firefox".into(), "kitty".into(), "mpv".into(), "steam".into(), "nautilus".into()],
        output_backend: "uinput".into(),
        tick_hz: 250.0,
        notice: None,
        ..Default::default()
    }
}

fn render(name: &str, page: Page, snapshot: Snapshot, size: (f32, f32)) {
    render_with(name, page, snapshot, size, |_| {});
}

fn render_with(name: &str, page: Page, snapshot: Snapshot, size: (f32, f32), setup: impl FnOnce(&mut App)) {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/ui-preview");
    std::fs::create_dir_all(&dir).unwrap();
    let cfg = dir.join("config");
    let paths = Paths { root: cfg };
    paths.ensure().unwrap();
    let engine = EngineHandle::detached(snapshot);
    let window = std::sync::Arc::new(parking_lot::Mutex::new(WindowState::default()));
    let mut harness = Harness::builder()
        .with_size(egui::vec2(size.0, size.1))
        .with_pixels_per_point(1.0)
        .build_eframe(|cc| App::new(cc, paths, engine, window, page));
    harness.run_steps(2);
    setup(harness.state_mut());
    harness.run_steps(6);
    let img = harness.render().expect("render");
    img.save(dir.join(format!("{name}.png"))).unwrap();
    println!("wrote {}", dir.join(format!("{name}.png")).display());
}

use eframe::egui;

#[test]
#[ignore]
fn ui_preview() {
    let only = std::env::var("PAGES").unwrap_or_default();
    let want = |n: &str| only.is_empty() || only.split(',').any(|p| p == n);
    let full = (1180.0, 780.0);
    for (name, page) in [
        ("dashboard", Page::Dashboard),
        ("bindings", Page::Bindings),
        ("profiles", Page::Profiles),
        ("settings", Page::Settings),
        ("about", Page::About),
    ] {
        if want(name) {
            render(name, page, sample_snapshot(), full);
        }
    }
    if want("dashboard-empty") {
        let s =
            Snapshot { mode: Mode::NoController, window_backend: Some("hyprland"), output_backend: "uinput".into(), ..Default::default() };
        render("dashboard-empty", Page::Dashboard, s, full);
    }
    if want("dashboard-error") {
        let mut s = sample_snapshot();
        s.mode = Mode::Paused(PauseReason::Manual);
        s.output_error = Some("Permission denied opening /dev/uinput. Add the udev rule from packaging/60-lounger.rules.".into());
        s.profile_errors = vec!["desktop.cfg line 12: unknown key 'Foo'".into()];
        render("dashboard-error", Page::Dashboard, s, full);
    }
    if want("settings-dirty") {
        render_with("settings-dirty", Page::Settings, sample_snapshot(), full, |app| {
            app.settings.mouse.speed = 900.0;
            app.toast("Profile saved", super::theme::GOOD);
        });
    }
    if want("profiles-list") || want("bindings-app") {
        let cfg = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/ui-preview/config");
        let paths = Paths { root: cfg };
        paths.ensure().unwrap();
        let kodi = crate::profile::Profile {
            title: "Kodi".into(),
            processes: vec!["kodi".into(), "kodi.bin".into()],
            ..crate::profile::default_desktop_profile()
        };
        let kodi_path = paths.app_profile_path("Kodi");
        kodi.save(&kodi_path).unwrap();
        let ff = crate::profile::Profile {
            title: "Firefox".into(),
            processes: vec!["firefox".into()],
            ..crate::profile::default_desktop_profile()
        };
        let ff_path = paths.app_profile_path("Firefox");
        ff.save(&ff_path).unwrap();
        let empty = crate::profile::Profile { title: "Imported game".into(), ..Default::default() };
        let empty_path = paths.app_profile_path("Imported game");
        empty.save(&empty_path).unwrap();
        if want("profiles-list") {
            render("profiles-list", Page::Profiles, sample_snapshot(), full);
        }
        if want("bindings-app") {
            render_with("bindings-app", Page::Bindings, sample_snapshot(), full, |app| {
                app.open_editor(super::editor::Target::App(empty_path.clone()))
            });
        }
        // `app_profile_path` picks a fresh name, so remove the files we actually wrote.
        for p in [kodi_path, ff_path, empty_path] {
            let _ = std::fs::remove_file(p);
        }
    }
    if want("bindings-small") {
        render("bindings-small", Page::Bindings, sample_snapshot(), (860.0, 600.0));
    }
    if want("dashboard-small") {
        render("dashboard-small", Page::Dashboard, sample_snapshot(), (860.0, 600.0));
    }
}
