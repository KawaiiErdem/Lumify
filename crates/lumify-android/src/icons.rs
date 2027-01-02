//! Crisp geometric vector icons ported 1:1 from `lumify-desktop/src/widgets/icons.rs`
//! onto `egui::Painter` so Android (Phone & Tablet) has the EXACT same razor-sharp
//! icons as Desktop — zero mismatched system emojis!

use egui::{Color32, CornerRadius, Pos2, Rect, Shape, Stroke, Vec2};
use lumify_core::{RepeatMode, ShuffleMode};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VecIcon {
    Home,
    Discover,
    Library,
    Appearance,
    Settings,
    Search,
    Play,
    Pause,
    Prev,
    Next,
    Shuffle(ShuffleMode),
    Repeat(RepeatMode),
    Heart(bool),
    Lyrics,
    Equalizer,
    Expand,
    Back,
    Close,
    Volume(bool), // true = muted
    Download,
    Album,
    Translate,
    Plus,
    ChevronDown,
    Refresh,
}

pub fn draw_vec_icon(
    painter: &egui::Painter,
    center: Pos2,
    size: f32,
    icon: VecIcon,
    color: Color32,
) {
    let s = size;
    let half = s * 0.5;
    let x0 = center.x - half;
    let y0 = center.y - half;
    let p = |nx: f32, ny: f32| Pos2::new(x0 + nx * s, y0 + ny * s);
    let sw = (s * 0.095).clamp(1.6, 2.6);
    let st = Stroke::new(sw, color);

    match icon {
        VecIcon::Play => {
            let pts = vec![p(0.28, 0.18), p(0.82, 0.50), p(0.28, 0.82)];
            painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        VecIcon::Pause => {
            let bw = s * 0.20;
            let bh = s * 0.60;
            let r1 = Rect::from_min_size(Pos2::new(x0 + s * 0.24, y0 + s * 0.20), Vec2::new(bw, bh));
            let r2 = Rect::from_min_size(Pos2::new(x0 + s * 0.56, y0 + s * 0.20), Vec2::new(bw, bh));
            painter.rect_filled(r1, CornerRadius::same(3), color);
            painter.rect_filled(r2, CornerRadius::same(3), color);
        }
        VecIcon::Prev => {
            let bw = (s * 0.13).clamp(2.0, 3.2);
            let bh = s * 0.58;
            let bar = Rect::from_min_size(Pos2::new(x0 + s * 0.20, center.y - bh * 0.5), Vec2::new(bw, bh));
            painter.rect_filled(bar, CornerRadius::same(2), color);
            let tri = vec![
                Pos2::new(bar.right() + s * 0.03, center.y),
                Pos2::new(x0 + s * 0.80, center.y - bh * 0.5),
                Pos2::new(x0 + s * 0.80, center.y + bh * 0.5),
            ];
            painter.add(Shape::convex_polygon(tri, color, Stroke::NONE));
        }
        VecIcon::Next => {
            let bw = (s * 0.13).clamp(2.0, 3.2);
            let bh = s * 0.58;
            let bar = Rect::from_min_size(
                Pos2::new(x0 + s * 0.80 - bw, center.y - bh * 0.5),
                Vec2::new(bw, bh),
            );
            let tri = vec![
                Pos2::new(x0 + s * 0.20, center.y - bh * 0.5),
                Pos2::new(bar.left() - s * 0.03, center.y),
                Pos2::new(x0 + s * 0.20, center.y + bh * 0.5),
            ];
            painter.add(Shape::convex_polygon(tri, color, Stroke::NONE));
            painter.rect_filled(bar, CornerRadius::same(2), color);
        }
        VecIcon::Home => {
            let roof = vec![p(0.14, 0.48), p(0.50, 0.16), p(0.86, 0.48)];
            painter.add(Shape::line(roof, st));
            let walls = vec![
                p(0.24, 0.44),
                p(0.24, 0.84),
                p(0.76, 0.84),
                p(0.76, 0.44),
            ];
            painter.add(Shape::line(walls, st));
        }
        VecIcon::Discover => {
            painter.circle_stroke(center, s * 0.37, st);
            let needle = vec![p(0.66, 0.34), p(0.56, 0.56), p(0.34, 0.66), p(0.44, 0.44)];
            painter.add(Shape::convex_polygon(needle, color, Stroke::NONE));
        }
        VecIcon::Library => {
            painter.line_segment([p(0.22, 0.20), p(0.22, 0.80)], st);
            painter.line_segment([p(0.46, 0.20), p(0.46, 0.80)], st);
            painter.line_segment([p(0.66, 0.22), p(0.82, 0.80)], st);
        }
        VecIcon::Appearance => {
            painter.circle_stroke(center, s * 0.36, st);
            painter.circle_filled(p(0.38, 0.38), s * 0.075, color);
            painter.circle_filled(p(0.62, 0.38), s * 0.075, color);
            painter.circle_filled(p(0.38, 0.62), s * 0.075, color);
            painter.circle_filled(p(0.64, 0.60), s * 0.09, color);
        }
        VecIcon::Settings => {
            painter.circle_stroke(center, s * 0.20, st);
            for i in 0..8 {
                let ang = (i as f32) * std::f32::consts::FRAC_PI_4;
                let a = Pos2::new(center.x + ang.cos() * s * 0.28, center.y + ang.sin() * s * 0.28);
                let b = Pos2::new(center.x + ang.cos() * s * 0.41, center.y + ang.sin() * s * 0.41);
                painter.line_segment([a, b], st);
            }
        }
        VecIcon::Search => {
            let c = p(0.44, 0.44);
            painter.circle_stroke(c, s * 0.26, st);
            painter.line_segment([p(0.63, 0.63), p(0.84, 0.84)], Stroke::new(sw * 1.15, color));
        }
        VecIcon::Heart(filled) => {
            let pts = vec![
                p(0.50, 0.82),
                p(0.16, 0.50),
                p(0.18, 0.30),
                p(0.34, 0.22),
                p(0.50, 0.34),
                p(0.66, 0.22),
                p(0.82, 0.30),
                p(0.84, 0.50),
            ];
            if filled {
                painter.circle_filled(p(0.33, 0.37), s * 0.19, color);
                painter.circle_filled(p(0.67, 0.37), s * 0.19, color);
                let tri = vec![p(0.15, 0.43), p(0.85, 0.43), p(0.50, 0.84)];
                painter.add(Shape::convex_polygon(tri, color, Stroke::NONE));
            } else {
                painter.add(Shape::closed_line(pts, st));
            }
        }
        VecIcon::Shuffle(mode) => {
            painter.add(Shape::line(vec![p(0.16, 0.30), p(0.38, 0.30), p(0.64, 0.70), p(0.84, 0.70)], st));
            painter.add(Shape::line(vec![p(0.16, 0.70), p(0.38, 0.70), p(0.64, 0.30), p(0.84, 0.30)], st));
            painter.add(Shape::line(vec![p(0.74, 0.22), p(0.84, 0.30), p(0.74, 0.38)], st));
            painter.add(Shape::line(vec![p(0.74, 0.62), p(0.84, 0.70), p(0.74, 0.78)], st));
            if mode == ShuffleMode::SmartAi {
                // 4-point sparkle badge at top-left for AI Smart Mix!
                let sc = p(0.26, 0.18);
                let r = s * 0.11;
                painter.line_segment([Pos2::new(sc.x - r, sc.y), Pos2::new(sc.x + r, sc.y)], st);
                painter.line_segment([Pos2::new(sc.x, sc.y - r), Pos2::new(sc.x, sc.y + r)], st);
            }
        }
        VecIcon::Repeat(mode) => {
            painter.add(Shape::line(vec![p(0.20, 0.46), p(0.20, 0.28), p(0.78, 0.28)], st));
            painter.add(Shape::line(vec![p(0.68, 0.18), p(0.78, 0.28), p(0.68, 0.38)], st));
            painter.add(Shape::line(vec![p(0.80, 0.54), p(0.80, 0.72), p(0.22, 0.72)], st));
            painter.add(Shape::line(vec![p(0.32, 0.62), p(0.22, 0.72), p(0.32, 0.82)], st));
            if mode == RepeatMode::One {
                painter.circle_filled(center, s * 0.11, color);
            }
        }
        VecIcon::Lyrics => {
            painter.line_segment([p(0.18, 0.28), p(0.82, 0.28)], Stroke::new(sw * 1.15, color));
            painter.line_segment([p(0.18, 0.50), p(0.68, 0.50)], Stroke::new(sw * 1.15, color));
            painter.line_segment([p(0.18, 0.72), p(0.52, 0.72)], Stroke::new(sw * 1.15, color));
        }
        VecIcon::Equalizer => {
            painter.line_segment([p(0.26, 0.62), p(0.26, 0.82)], Stroke::new(sw * 1.4, color));
            painter.line_segment([p(0.50, 0.26), p(0.50, 0.82)], Stroke::new(sw * 1.4, color));
            painter.line_segment([p(0.74, 0.44), p(0.74, 0.82)], Stroke::new(sw * 1.4, color));
        }
        VecIcon::Expand => {
            painter.add(Shape::line(vec![p(0.54, 0.20), p(0.80, 0.20), p(0.80, 0.46)], st));
            painter.line_segment([p(0.80, 0.20), p(0.54, 0.46)], st);
            painter.add(Shape::line(vec![p(0.46, 0.80), p(0.20, 0.80), p(0.20, 0.54)], st));
            painter.line_segment([p(0.20, 0.80), p(0.46, 0.54)], st);
        }
        VecIcon::Back => {
            painter.add(Shape::line(vec![p(0.60, 0.22), p(0.32, 0.50), p(0.60, 0.78)], st));
        }
        VecIcon::ChevronDown => {
            painter.add(Shape::line(vec![p(0.22, 0.38), p(0.50, 0.66), p(0.78, 0.38)], st));
        }
        VecIcon::Close => {
            painter.line_segment([p(0.25, 0.25), p(0.75, 0.75)], st);
            painter.line_segment([p(0.75, 0.25), p(0.25, 0.75)], st);
        }
        VecIcon::Volume(muted) => {
            let speaker = vec![p(0.16, 0.40), p(0.34, 0.40), p(0.54, 0.22), p(0.54, 0.78), p(0.34, 0.60), p(0.16, 0.60)];
            painter.add(Shape::closed_line(speaker, st));
            if muted {
                painter.line_segment([p(0.66, 0.38), p(0.86, 0.62)], st);
                painter.line_segment([p(0.86, 0.38), p(0.66, 0.62)], st);
            } else {
                painter.add(Shape::line(vec![p(0.68, 0.36), p(0.75, 0.50), p(0.68, 0.64)], st));
                painter.add(Shape::line(vec![p(0.78, 0.26), p(0.88, 0.50), p(0.78, 0.74)], st));
            }
        }
        VecIcon::Download => {
            painter.line_segment([p(0.50, 0.18), p(0.50, 0.66)], st);
            painter.add(Shape::line(vec![p(0.30, 0.48), p(0.50, 0.68), p(0.70, 0.48)], st));
            painter.line_segment([p(0.22, 0.82), p(0.78, 0.82)], st);
        }
        VecIcon::Album => {
            painter.circle_stroke(center, s * 0.36, st);
            painter.circle_stroke(center, s * 0.12, st);
        }
        VecIcon::Translate => {
            painter.line_segment([p(0.18, 0.30), p(0.62, 0.30)], st);
            painter.line_segment([p(0.40, 0.18), p(0.40, 0.30)], st);
            painter.add(Shape::line(vec![p(0.24, 0.72), p(0.48, 0.30)], st));
            painter.add(Shape::line(vec![p(0.28, 0.42), p(0.56, 0.68)], st));
            painter.add(Shape::line(vec![p(0.60, 0.80), p(0.72, 0.44), p(0.84, 0.80)], st));
            painter.line_segment([p(0.64, 0.68), p(0.80, 0.68)], st);
        }
        VecIcon::Plus => {
            painter.line_segment([p(0.50, 0.22), p(0.50, 0.78)], st);
            painter.line_segment([p(0.22, 0.50), p(0.78, 0.50)], st);
        }
        VecIcon::Refresh => {
            let mut arc = Vec::with_capacity(14);
            for i in 0..14 {
                let a = -0.5 + (i as f32 / 13.0) * 5.0;
                arc.push(Pos2::new(
                    center.x + a.cos() * s * 0.32,
                    center.y + a.sin() * s * 0.32,
                ));
            }
            painter.add(Shape::line(arc, st));
            painter.add(Shape::line(vec![p(0.72, 0.18), p(0.80, 0.36), p(0.62, 0.38)], st));
        }
    }
}
