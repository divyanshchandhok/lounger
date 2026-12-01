//! Small vector icons drawn with the painter, so they look the same on every
//! platform and never depend on an emoji font being installed.

use eframe::egui::{self, Color32, CornerRadius, Painter, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Vec2, epaint::PathStroke};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Home,
    Gamepad,
    Layers,
    Sliders,
    Info,
    Play,
    Pause,
    Check,
    Close,
    Warning,
    Error,
    Keyboard,
    Folder,
    File,
    Plus,
    Trash,
    Edit,
    Undo,
    Import,
    Window,
    Bolt,
    ChevronRight,
}

/// Paint `icon` centered in `rect` (designed on a 16×16 grid).
pub fn paint(p: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let s = rect.width().min(rect.height()) / 16.0;
    let o = rect.center() - Vec2::splat(8.0 * s);
    let at = |x: f32, y: f32| o + Vec2::new(x * s, y * s);
    let w = (1.5 * s).max(1.0);
    let st = Stroke::new(w, color);
    let line = |pts: &[(f32, f32)]| {
        p.add(Shape::line(pts.iter().map(|&(x, y)| at(x, y)).collect(), PathStroke::new(w, color)));
    };
    let rrect = |x0: f32, y0: f32, x1: f32, y1: f32, r: f32| {
        p.rect_stroke(Rect::from_min_max(at(x0, y0), at(x1, y1)), CornerRadius::same((r * s) as u8), st, StrokeKind::Middle);
    };
    match icon {
        Icon::Home => {
            for (x, y) in [(2.0, 2.0), (9.0, 2.0), (2.0, 9.0), (9.0, 9.0)] {
                rrect(x, y, x + 5.0, y + 5.0, 1.5);
            }
        }
        Icon::Gamepad => {
            rrect(1.5, 4.0, 14.5, 12.5, 4.0);
            line(&[(4.0, 8.25), (7.0, 8.25)]);
            line(&[(5.5, 6.75), (5.5, 9.75)]);
            p.circle_filled(at(10.5, 7.2), 0.95 * s, color);
            p.circle_filled(at(12.0, 9.2), 0.95 * s, color);
        }
        Icon::Layers => {
            line(&[(8.0, 2.0), (14.5, 5.5), (8.0, 9.0), (1.5, 5.5), (8.0, 2.0)]);
            line(&[(1.5, 8.5), (8.0, 12.0), (14.5, 8.5)]);
            line(&[(1.5, 11.5), (8.0, 15.0), (14.5, 11.5)]);
        }
        Icon::Sliders => {
            for (y, x) in [(4.0, 10.5), (8.0, 5.0), (12.0, 9.0)] {
                line(&[(1.5, y), (14.5, y)]);
                p.circle_filled(at(x, y), 2.0 * s, color);
            }
        }
        Icon::Info => {
            p.circle_stroke(at(8.0, 8.0), 6.5 * s, st);
            line(&[(8.0, 7.2), (8.0, 11.5)]);
            p.circle_filled(at(8.0, 4.9), 0.95 * s, color);
        }
        Icon::Play => {
            p.add(Shape::convex_polygon(vec![at(4.5, 2.5), at(13.0, 8.0), at(4.5, 13.5)], color, Stroke::NONE));
        }
        Icon::Pause => {
            p.rect_filled(Rect::from_min_max(at(4.0, 3.0), at(6.8, 13.0)), CornerRadius::same((s) as u8), color);
            p.rect_filled(Rect::from_min_max(at(9.2, 3.0), at(12.0, 13.0)), CornerRadius::same((s) as u8), color);
        }
        Icon::Check => line(&[(3.0, 8.5), (6.5, 12.0), (13.0, 4.5)]),
        Icon::Close => {
            line(&[(4.0, 4.0), (12.0, 12.0)]);
            line(&[(12.0, 4.0), (4.0, 12.0)]);
        }
        Icon::Warning => {
            p.add(Shape::closed_line(vec![at(8.0, 1.8), at(15.0, 14.0), at(1.0, 14.0)], PathStroke::new(w, color)));
            line(&[(8.0, 6.2), (8.0, 9.6)]);
            p.circle_filled(at(8.0, 11.8), 0.9 * s, color);
        }
        Icon::Error => {
            p.circle_stroke(at(8.0, 8.0), 6.5 * s, st);
            line(&[(5.6, 5.6), (10.4, 10.4)]);
            line(&[(10.4, 5.6), (5.6, 10.4)]);
        }
        Icon::Keyboard => {
            rrect(1.0, 3.5, 15.0, 12.5, 2.0);
            for y in [6.2, 8.4] {
                for x in [4.0, 6.7, 9.3, 12.0] {
                    p.circle_filled(at(x, y), 0.7 * s, color);
                }
            }
            line(&[(5.0, 10.6), (11.0, 10.6)]);
        }
        Icon::Folder => {
            line(&[(1.5, 4.0), (1.5, 13.0), (14.5, 13.0), (14.5, 5.5), (8.0, 5.5), (6.5, 3.0), (1.5, 3.0), (1.5, 4.0)]);
        }
        Icon::File => {
            line(&[(3.5, 1.5), (9.5, 1.5), (12.5, 4.5), (12.5, 14.5), (3.5, 14.5), (3.5, 1.5)]);
            line(&[(9.5, 1.5), (9.5, 4.5), (12.5, 4.5)]);
        }
        Icon::Plus => {
            line(&[(8.0, 2.5), (8.0, 13.5)]);
            line(&[(2.5, 8.0), (13.5, 8.0)]);
        }
        Icon::Trash => {
            line(&[(2.0, 4.0), (14.0, 4.0)]);
            line(&[(6.0, 4.0), (6.5, 2.0), (9.5, 2.0), (10.0, 4.0)]);
            line(&[(3.5, 4.0), (4.5, 14.0), (11.5, 14.0), (12.5, 4.0)]);
            line(&[(6.7, 7.0), (6.7, 11.0)]);
            line(&[(9.3, 7.0), (9.3, 11.0)]);
        }
        Icon::Edit => {
            line(&[(10.5, 2.5), (13.5, 5.5), (5.5, 13.5), (2.5, 13.5), (2.5, 10.5), (10.5, 2.5)]);
            line(&[(8.5, 4.5), (11.5, 7.5)]);
        }
        Icon::Undo => {
            line(&[(5.0, 2.5), (2.0, 5.5), (5.0, 8.5)]);
            let mut pts = vec![at(2.0, 5.5), at(9.5, 5.5)];
            for i in 0..=12 {
                let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * i as f32 / 12.0;
                pts.push(at(9.5 + 4.0 * a.cos(), 9.5 + 4.0 * a.sin()));
            }
            pts.push(at(5.0, 13.5));
            p.add(Shape::line(pts, PathStroke::new(w, color)));
        }
        Icon::Import => {
            line(&[(8.0, 1.5), (8.0, 10.0)]);
            line(&[(4.5, 6.5), (8.0, 10.0), (11.5, 6.5)]);
            line(&[(2.0, 10.5), (2.0, 14.0), (14.0, 14.0), (14.0, 10.5)]);
        }
        Icon::Window => {
            rrect(1.5, 2.5, 14.5, 13.5, 2.0);
            line(&[(1.5, 5.5), (14.5, 5.5)]);
        }
        Icon::Bolt => {
            p.add(Shape::closed_line(
                vec![at(9.5, 1.5), at(3.0, 9.0), at(7.5, 9.0), at(6.5, 14.5), at(13.0, 7.0), at(8.5, 7.0)],
                PathStroke::new(w, color),
            ));
        }
        Icon::ChevronRight => line(&[(6.0, 3.5), (10.5, 8.0), (6.0, 12.5)]),
    }
}

/// An icon as a standalone widget.
pub fn show(ui: &mut egui::Ui, icon: Icon, size: f32, color: Color32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint(ui.painter(), rect, icon, color);
    resp
}

/// Center of an icon box placed at the left of `rect`, for custom widgets.
pub fn left_box(rect: Rect, pad: f32, size: f32) -> Rect {
    Rect::from_center_size(Pos2::new(rect.left() + pad + size / 2.0, rect.center().y), Vec2::splat(size))
}
