//! `lounger --overlay`: transparent, click-through window that renders the
//! spiral keyboard and the help sheet from frames streamed on stdin.

use std::io::BufRead;
use std::sync::Arc;
use std::time::Instant;

use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Margin, Pos2, Rect, Stroke, StrokeKind, Vec2};
use parking_lot::Mutex;

use crate::keyboard::{TURNS, wrapped_diff};
use crate::overlay::{OverlayFrame, overlay_app_id};

#[derive(Default)]
struct Shared {
    frame: OverlayFrame,
    closed: bool,
}

pub fn run() -> eframe::Result {
    let shared = Arc::new(Mutex::new(Shared::default()));

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Lounger overlay")
            .with_app_id(overlay_app_id())
            .with_inner_size([620.0, 640.0])
            .with_decorations(false)
            .with_transparent(true)
            .with_resizable(false)
            .with_always_on_top()
            .with_mouse_passthrough(true)
            .with_active(false)
            .with_taskbar(false)
            .with_has_shadow(false),
        centered: true,
        persist_window: false,
        ..Default::default()
    };

    eframe::run_native(
        "lounger-overlay",
        options,
        Box::new(move |cc| {
            super::theme::install_fonts(&cc.egui_ctx);
            let ctx = cc.egui_ctx.clone();
            let s = shared.clone();
            std::thread::spawn(move || {
                let stdin = std::io::stdin();
                for line in stdin.lock().lines() {
                    let Ok(line) = line else { break };
                    if let Ok(frame) = serde_json::from_str::<OverlayFrame>(&line) {
                        s.lock().frame = frame;
                        ctx.request_repaint();
                    }
                }
                s.lock().closed = true;
                ctx.request_repaint();
            });
            Ok(Box::new(OverlayApp { shared, fade: 0.0, last: Instant::now(), smooth_rotation: None }))
        }),
    )
}

struct OverlayApp {
    shared: Arc<Mutex<Shared>>,
    fade: f32,
    last: Instant,
    smooth_rotation: Option<f32>,
}

impl eframe::App for OverlayApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let (frame, closed) = {
            let s = self.shared.lock();
            (s.frame.clone(), s.closed)
        };
        let dt = self.last.elapsed().as_secs_f32().min(0.05);
        self.last = Instant::now();
        let want = !frame.is_empty() && !closed;
        let target = if want { 1.0 } else { 0.0 };
        self.fade += (target - self.fade).clamp(-dt * 6.0, dt * 6.0);
        if !want && self.fade <= 0.001 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        if (self.fade - target).abs() > 0.001 {
            ctx.request_repaint();
        }

        let accent = Color32::from_rgb(frame.accent[0], frame.accent[1], frame.accent[2]);
        let rect = ui.max_rect();
        let painter = ui.painter_at(rect);
        let alpha = self.fade;

        if let Some(kb) = &frame.keyboard {
            // Smoothly chase the target rotation for a fluid spiral.
            let r = match self.smooth_rotation {
                Some(cur) => {
                    let d = kb.rotation - cur;
                    let next = cur + d * (1.0 - (-dt * 18.0).exp());
                    if d.abs() > 0.0005 {
                        ctx.request_repaint();
                    }
                    next
                }
                None => kb.rotation,
            };
            self.smooth_rotation = Some(r);
            draw_keyboard(&painter, rect, kb, r, accent, alpha);
        } else {
            self.smooth_rotation = None;
        }

        if let Some(help) = &frame.help {
            let w = (rect.width() - 40.0).min(560.0);
            let rows = help.rows.len() as f32;
            let h = (70.0 + rows * 24.0).min(rect.height() - 40.0);
            let panel = Rect::from_center_size(rect.center(), Vec2::new(w, h));
            painter.rect_filled(panel, CornerRadius::same(18), Color32::from_rgba_unmultiplied(14, 16, 22, (235.0 * alpha) as u8));
            painter.rect_stroke(panel, CornerRadius::same(18), Stroke::new(1.0, fade(accent, 0.6 * alpha)), StrokeKind::Inside);
            let m = Margin::same(22);
            let mut y = panel.top() + m.top as f32;
            painter.text(
                Pos2::new(panel.left() + 22.0, y),
                Align2::LEFT_TOP,
                &help.title,
                super::theme::bold(18.0),
                fade(Color32::WHITE, alpha),
            );
            y += 32.0;
            painter.hline(
                panel.left() + 22.0..=panel.right() - 22.0,
                y - 6.0,
                Stroke::new(1.0, fade(Color32::from_white_alpha(28), alpha)),
            );
            // Size the layer column to its widest entry so long chords don't overlap the input name.
            let layer_w = help
                .rows
                .iter()
                .map(|(l, _, _)| painter.layout_no_wrap(l.clone(), super::theme::bold(12.0), Color32::WHITE).size().x)
                .fold(0.0, f32::max);
            for (i, (layer, input, action)) in help.rows.iter().enumerate() {
                if y > panel.bottom() - 20.0 {
                    break;
                }
                if i % 2 == 1 {
                    let band = Rect::from_min_max(Pos2::new(panel.left() + 12.0, y - 4.0), Pos2::new(panel.right() - 12.0, y + 20.0));
                    painter.rect_filled(band, CornerRadius::same(6), fade(Color32::from_white_alpha(6), alpha));
                }
                painter.text(Pos2::new(panel.left() + 22.0, y), Align2::LEFT_TOP, layer, super::theme::bold(12.0), fade(accent, alpha));
                painter.text(
                    Pos2::new(panel.left() + 36.0 + layer_w, y),
                    Align2::LEFT_TOP,
                    input,
                    FontId::proportional(13.0),
                    fade(Color32::from_gray(175), alpha),
                );
                painter.text(
                    Pos2::new(panel.right() - 22.0, y),
                    Align2::RIGHT_TOP,
                    action,
                    FontId::proportional(13.0),
                    fade(Color32::WHITE, alpha),
                );
                y += 24.0;
            }
        }
    }
}

fn fade(c: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (c.a() as f32 * a.clamp(0.0, 1.0)) as u8)
}

fn draw_keyboard(p: &egui::Painter, rect: Rect, kb: &crate::overlay::KeyboardFrame, rotation: f32, accent: Color32, alpha: f32) {
    let n = kb.labels.len().max(1);
    let center = rect.center();
    let radius = rect.width().min(rect.height()) * 0.36;
    let focal = 300.0;
    let depth = 190.0;

    // Backdrop.
    p.circle_filled(center, radius * 1.32, Color32::from_rgba_unmultiplied(12, 14, 20, (215.0 * alpha) as u8));
    p.circle_stroke(center, radius * 1.32, Stroke::new(1.0, fade(accent, 0.35 * alpha)));

    // Keys, far ones first so the selection is drawn on top.
    let mut order: Vec<(usize, f32)> = (0..n)
        .map(|i| {
            let slot_rot = TURNS * i as f32 / n as f32;
            (i, wrapped_diff(rotation, slot_rot, TURNS) / (TURNS * 0.5))
        })
        .collect();
    order.sort_by(|a, b| b.1.abs().partial_cmp(&a.1.abs()).unwrap_or(std::cmp::Ordering::Equal));

    for (i, d) in order {
        let slot_rot = TURNS * i as f32 / n as f32;
        let scale = focal / (focal + d * depth);
        let angle = slot_rot * std::f32::consts::TAU;
        // 0 turns = up, clockwise.
        let pos = center + Vec2::new(angle.sin(), -angle.cos()) * radius * scale;
        let opacity = (1.0 - d.abs()).clamp(0.0, 1.0).powf(1.3) * alpha;
        if opacity < 0.02 {
            continue;
        }
        let selected = i == kb.selected;
        let r = 22.0 * scale;
        if selected {
            p.circle_filled(pos, r * 1.25, fade(accent, alpha));
            p.circle_stroke(pos, r * 1.45, Stroke::new(2.0, fade(Color32::WHITE, 0.5 * alpha)));
        } else {
            p.circle_filled(pos, r, Color32::from_rgba_unmultiplied(34, 39, 52, (255.0 * opacity) as u8));
        }
        let color = if selected { fade(Color32::WHITE, alpha) } else { fade(Color32::from_gray(220), opacity) };
        p.text(pos, Align2::CENTER_CENTER, &kb.labels[i], FontId::proportional((if selected { 22.0 } else { 17.0 }) * scale), color);
    }

    // Center: big preview of the selected key and modifier state.
    let sel = kb.labels.get(kb.selected).cloned().unwrap_or_default();
    p.circle_filled(center, radius * 0.42, Color32::from_rgba_unmultiplied(22, 25, 34, (240.0 * alpha) as u8));
    p.text(center - Vec2::new(0.0, 8.0), Align2::CENTER_CENTER, &sel, FontId::proportional(54.0), fade(Color32::WHITE, alpha));
    let mut tags = Vec::new();
    if kb.shift {
        tags.push("SHIFT");
    }
    if kb.symbols {
        tags.push("SYMBOLS");
    }
    if kb.page == "Symbols" {
        tags.push("PAGE 2");
    }
    let tag = if tags.is_empty() { "A type · Y space · X delete".to_string() } else { tags.join(" · ") };
    p.text(center + Vec2::new(0.0, 34.0), Align2::CENTER_CENTER, tag, FontId::proportional(12.0), fade(accent, alpha));

    // Stick direction indicator.
    let stick = Vec2::new(kb.stick[0], -kb.stick[1]);
    if stick.length() > 0.2 {
        let tip = center + stick.normalized() * radius * 0.42;
        p.circle_filled(tip, 4.0, fade(accent, alpha));
    }
}
