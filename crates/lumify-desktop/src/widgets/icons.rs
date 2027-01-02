use iced::widget::canvas::{self, Canvas, Geometry, LineCap, LineJoin, Path, Program, Stroke};
use iced::widget::svg;
use iced::{Element, Length, Point, Rectangle, Renderer, Size, Theme, mouse};
use lumify_core::{RepeatMode, ShuffleMode};
use lumify_theme::Rgba;

const GOOGLE_MONO_SVG: &[u8] = include_bytes!("../../assets/icons/google_mono.svg");
const DISCORD_MONO_SVG: &[u8] = include_bytes!("../../assets/icons/discord_mono.svg");

use crate::style::to_iced;

#[derive(Debug, Clone, Copy)]
pub enum IconKind {
    Previous,
    /// Smoothly morphs between rounded Play triangle (0.0) and twin Pause bars (1.0).
    PlayPause(f32),
    Next,
    Shuffle(ShuffleMode),
    Repeat(RepeatMode),
    Volume(f32),
    Home,
    Discover,
    Library,
    Lyrics,
    Appearance,
    Settings,
    Search,
    Heart(bool),
    Sparkles,
    Equalizer,
    Translate,
    Download(bool),
    Playlist,
    Queue,
    Plus,
    Expand,
    Back,
    Close,
}

struct VectorIcon {
    kind: IconKind,
    color: Rgba,
}

impl<Message> Program<Message> for VectorIcon {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let w = bounds.width;
        let h = bounds.height;
        let cx = w * 0.5;
        let cy = h * 0.5;
        let col = to_iced(self.color);

        let stroke = |width: f32| Stroke {
            style: canvas::Style::Solid(col),
            width,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        };

        match self.kind {
            IconKind::Previous => {
                // Exact Spotify-style Previous: crisp solid left bar + flush solid left triangle
                let bar_w = (w * 0.125).clamp(2.2, 3.0);
                let bar_h = h * 0.56;
                let bar = Path::rounded_rectangle(
                    Point::new(w * 0.21, cy - bar_h * 0.5),
                    Size::new(bar_w, bar_h),
                    0.9.into(),
                );
                frame.fill(&bar, col);
                let tri = Path::new(|b| {
                    b.move_to(Point::new(w * 0.21 + bar_w + w * 0.02, cy));
                    b.line_to(Point::new(w * 0.79, cy - bar_h * 0.5));
                    b.line_to(Point::new(w * 0.79, cy + bar_h * 0.5));
                    b.close();
                });
                frame.fill(&tri, col);
            }
            IconKind::Next => {
                // Exact Spotify-style Next: flush solid right triangle + crisp solid right bar
                let bar_w = (w * 0.125).clamp(2.2, 3.0);
                let bar_h = h * 0.56;
                let bar_x = w * 0.79 - bar_w;
                let bar = Path::rounded_rectangle(
                    Point::new(bar_x, cy - bar_h * 0.5),
                    Size::new(bar_w, bar_h),
                    0.9.into(),
                );
                frame.fill(&bar, col);
                let tri = Path::new(|b| {
                    b.move_to(Point::new(bar_x - w * 0.02, cy));
                    b.line_to(Point::new(w * 0.21, cy - bar_h * 0.5));
                    b.line_to(Point::new(w * 0.21, cy + bar_h * 0.5));
                    b.close();
                });
                frame.fill(&tri, col);
            }
            IconKind::PlayPause(morph) => {
                let t = morph.clamp(0.0, 1.0);
                if t < 0.5 {
                    let s = 1.0 - t * 0.30;
                    let tri = Path::new(|b| {
                        b.move_to(Point::new(cx - w * 0.19 * s, cy - h * 0.29 * s));
                        b.line_to(Point::new(cx + w * 0.29 * s, cy));
                        b.line_to(Point::new(cx - w * 0.19 * s, cy + h * 0.29 * s));
                        b.close();
                    });
                    frame.fill(&tri, col);
                    frame.stroke(&tri, stroke(1.5));
                } else {
                    // Exact Spotify Pause: clean twin vertical solid bars
                    let spread = ((t - 0.5) * 2.0).clamp(0.25, 1.0);
                    let bar_w = (w * 0.17).clamp(3.2, 4.4);
                    let bar_h = h * 0.54;
                    let offset = w * 0.155 * spread;
                    let left = Path::rounded_rectangle(
                        Point::new(cx - offset - bar_w * 0.5, cy - bar_h * 0.5),
                        Size::new(bar_w, bar_h),
                        1.1.into(),
                    );
                    let right = Path::rounded_rectangle(
                        Point::new(cx + offset - bar_w * 0.5, cy - bar_h * 0.5),
                        Size::new(bar_w, bar_h),
                        1.1.into(),
                    );
                    frame.fill(&left, col);
                    frame.fill(&right, col);
                }
            }
            IconKind::Shuffle(mode) => {
                // Exact Spotify Shuffle: smooth S-curved crossing arrows + centered dot below when active!
                let top_y = h * 0.26;
                let bot_y = h * 0.62;
                let curves = Path::new(|b| {
                    // Top-left -> bottom-right smooth S-curve
                    b.move_to(Point::new(w * 0.18, top_y));
                    b.bezier_curve_to(
                        Point::new(w * 0.48, top_y),
                        Point::new(w * 0.46, bot_y),
                        Point::new(w * 0.79, bot_y),
                    );
                    // Bottom-left -> top-right smooth S-curve
                    b.move_to(Point::new(w * 0.18, bot_y));
                    b.bezier_curve_to(
                        Point::new(w * 0.48, bot_y),
                        Point::new(w * 0.46, top_y),
                        Point::new(w * 0.79, top_y),
                    );
                    // Top-right arrowhead
                    b.move_to(Point::new(w * 0.67, top_y - h * 0.11));
                    b.line_to(Point::new(w * 0.81, top_y));
                    b.line_to(Point::new(w * 0.67, top_y + h * 0.11));
                    // Bottom-right arrowhead
                    b.move_to(Point::new(w * 0.67, bot_y - h * 0.11));
                    b.line_to(Point::new(w * 0.81, bot_y));
                    b.line_to(Point::new(w * 0.67, bot_y + h * 0.11));
                });
                frame.stroke(&curves, stroke(1.85));

                if mode != ShuffleMode::Off {
                    let active_dot = Path::circle(Point::new(cx, h * 0.88), 2.1);
                    frame.fill(&active_dot, col);
                }
                if mode == ShuffleMode::SmartAi {
                    // Small sleek 4-point AI star above-left
                    let sx = w * 0.21;
                    let sy = h * 0.12;
                    let sr = w * 0.12;
                    let star = Path::new(|b| {
                        b.move_to(Point::new(sx, sy - sr));
                        b.quadratic_curve_to(Point::new(sx, sy), Point::new(sx + sr, sy));
                        b.quadratic_curve_to(Point::new(sx, sy), Point::new(sx, sy + sr));
                        b.quadratic_curve_to(Point::new(sx, sy), Point::new(sx - sr, sy));
                        b.quadratic_curve_to(Point::new(sx, sy), Point::new(sx, sy - sr));
                        b.close();
                    });
                    frame.fill(&star, col);
                }
            }
            IconKind::Repeat(mode) => {
                // Exact Spotify Repeat: rounded-rectangle loop with bottom-right return arrow + active dot below!
                let x0 = w * 0.20;
                let x1 = w * 0.80;
                let y0 = h * 0.20;
                let y1 = h * 0.64;
                let r = w * 0.14;
                let loop_path = Path::new(|b| {
                    // Start bottom-left, go up left side, round top-left, top edge, round top-right, down right side, round bottom-right, return left!
                    b.move_to(Point::new(x0 + r * 0.7, y1));
                    b.quadratic_curve_to(Point::new(x0, y1), Point::new(x0, y1 - r));
                    b.line_to(Point::new(x0, y0 + r));
                    b.quadratic_curve_to(Point::new(x0, y0), Point::new(x0 + r, y0));
                    b.line_to(Point::new(x1 - r, y0));
                    b.quadratic_curve_to(Point::new(x1, y0), Point::new(x1, y0 + r));
                    b.line_to(Point::new(x1, y1 - r));
                    b.quadratic_curve_to(Point::new(x1, y1), Point::new(x1 - r, y1));
                    b.line_to(Point::new(cx + w * 0.04, y1));
                    // Crisp left-pointing arrowhead on bottom edge
                    b.move_to(Point::new(cx + w * 0.15, y1 - h * 0.10));
                    b.line_to(Point::new(cx + w * 0.02, y1));
                    b.line_to(Point::new(cx + w * 0.15, y1 + h * 0.10));
                });
                frame.stroke(&loop_path, stroke(1.85));

                if mode != RepeatMode::Off {
                    let active_dot = Path::circle(Point::new(cx, h * 0.88), 2.1);
                    frame.fill(&active_dot, col);
                }
                if mode == RepeatMode::One {
                    let one_bar = Path::rounded_rectangle(
                        Point::new(cx - 1.2, h * 0.32),
                        Size::new(2.4, h * 0.20),
                        1.0.into(),
                    );
                    frame.fill(&one_bar, col);
                }
            }
            IconKind::Volume(vol) => {
                let cone = Path::new(|b| {
                    b.move_to(Point::new(w * 0.18, h * 0.40));
                    b.line_to(Point::new(w * 0.32, h * 0.40));
                    b.line_to(Point::new(w * 0.50, h * 0.24));
                    b.line_to(Point::new(w * 0.50, h * 0.76));
                    b.line_to(Point::new(w * 0.32, h * 0.60));
                    b.line_to(Point::new(w * 0.18, h * 0.60));
                    b.close();
                });
                frame.fill(&cone, col);
                if vol > 0.05 {
                    let w1 = Path::new(|b| {
                        b.move_to(Point::new(w * 0.62, h * 0.38));
                        b.quadratic_curve_to(
                            Point::new(w * 0.72, cy),
                            Point::new(w * 0.62, h * 0.62),
                        );
                    });
                    frame.stroke(&w1, stroke(1.7));
                }
                if vol > 0.50 {
                    let w2 = Path::new(|b| {
                        b.move_to(Point::new(w * 0.73, h * 0.27));
                        b.quadratic_curve_to(
                            Point::new(w * 0.88, cy),
                            Point::new(w * 0.73, h * 0.73),
                        );
                    });
                    frame.stroke(&w2, stroke(1.7));
                }
            }
            IconKind::Home => {
                let house = Path::new(|b| {
                    b.move_to(Point::new(w * 0.18, h * 0.48));
                    b.line_to(Point::new(cx, h * 0.20));
                    b.line_to(Point::new(w * 0.82, h * 0.48));
                    b.move_to(Point::new(w * 0.27, h * 0.43));
                    b.line_to(Point::new(w * 0.27, h * 0.78));
                    b.line_to(Point::new(w * 0.73, h * 0.78));
                    b.line_to(Point::new(w * 0.73, h * 0.43));
                });
                frame.stroke(&house, stroke(1.9));
            }
            IconKind::Library => {
                let p = Path::new(|b| {
                    b.move_to(Point::new(w * 0.24, h * 0.24));
                    b.line_to(Point::new(w * 0.24, h * 0.76));
                    b.move_to(Point::new(w * 0.44, h * 0.24));
                    b.line_to(Point::new(w * 0.44, h * 0.76));
                    b.move_to(Point::new(w * 0.62, h * 0.26));
                    b.line_to(Point::new(w * 0.78, h * 0.76));
                });
                frame.stroke(&p, stroke(2.0));
            }
            IconKind::Lyrics => {
                let p = Path::new(|b| {
                    b.move_to(Point::new(w * 0.22, h * 0.30));
                    b.line_to(Point::new(w * 0.78, h * 0.30));
                    b.move_to(Point::new(w * 0.22, cy));
                    b.line_to(Point::new(w * 0.66, cy));
                    b.move_to(Point::new(w * 0.22, h * 0.70));
                    b.line_to(Point::new(w * 0.52, h * 0.70));
                });
                frame.stroke(&p, stroke(2.0));
            }
            IconKind::Appearance => {
                let outer = Path::circle(Point::new(cx, cy), w.min(h) * 0.31);
                frame.stroke(&outer, stroke(1.9));
                let dot1 = Path::circle(Point::new(cx - w * 0.11, cy - h * 0.08), 1.9);
                let dot2 = Path::circle(Point::new(cx + w * 0.10, cy - h * 0.09), 1.9);
                let dot3 = Path::circle(Point::new(cx + w * 0.08, cy + h * 0.11), 2.2);
                frame.fill(&dot1, col);
                frame.fill(&dot2, col);
                frame.fill(&dot3, col);
            }
            IconKind::Settings => {
                let ring = Path::circle(Point::new(cx, cy), w.min(h) * 0.16);
                frame.stroke(&ring, stroke(1.9));
                let spokes = Path::new(|b| {
                    for i in 0..6 {
                        let a = i as f32 * std::f32::consts::PI / 3.0;
                        let r1 = w.min(h) * 0.20;
                        let r2 = w.min(h) * 0.32;
                        b.move_to(Point::new(cx + a.cos() * r1, cy + a.sin() * r1));
                        b.line_to(Point::new(cx + a.cos() * r2, cy + a.sin() * r2));
                    }
                });
                frame.stroke(&spokes, stroke(1.9));
            }
            IconKind::Discover => {
                let outer = Path::circle(Point::new(cx, cy), w.min(h) * 0.34);
                frame.stroke(&outer, stroke(1.8));
                let needle = Path::new(|b| {
                    b.move_to(Point::new(cx + w * 0.18, cy - h * 0.18));
                    b.line_to(Point::new(cx + w * 0.05, cy + h * 0.05));
                    b.line_to(Point::new(cx - w * 0.18, cy + h * 0.18));
                    b.line_to(Point::new(cx - w * 0.05, cy - h * 0.05));
                    b.close();
                });
                frame.fill(&needle, col);
            }
            IconKind::Search => {
                let lens = Path::circle(Point::new(w * 0.44, h * 0.44), w.min(h) * 0.25);
                frame.stroke(&lens, stroke(1.9));
                let handle = Path::new(|b| {
                    b.move_to(Point::new(w * 0.63, h * 0.63));
                    b.line_to(Point::new(w * 0.82, h * 0.82));
                });
                frame.stroke(&handle, stroke(2.1));
            }
            IconKind::Heart(filled) => {
                let heart = Path::new(|b| {
                    b.move_to(Point::new(cx, h * 0.78));
                    b.bezier_curve_to(
                        Point::new(w * 0.16, h * 0.56),
                        Point::new(w * 0.16, h * 0.24),
                        Point::new(w * 0.34, h * 0.24),
                    );
                    b.bezier_curve_to(
                        Point::new(w * 0.44, h * 0.24),
                        Point::new(cx, h * 0.33),
                        Point::new(cx, h * 0.38),
                    );
                    b.bezier_curve_to(
                        Point::new(cx, h * 0.33),
                        Point::new(w * 0.56, h * 0.24),
                        Point::new(w * 0.66, h * 0.24),
                    );
                    b.bezier_curve_to(
                        Point::new(w * 0.84, h * 0.24),
                        Point::new(w * 0.84, h * 0.56),
                        Point::new(cx, h * 0.78),
                    );
                    b.close();
                });
                if filled {
                    frame.fill(&heart, col);
                } else {
                    frame.stroke(&heart, stroke(1.8));
                }
            }
            IconKind::Sparkles => {
                let star = Path::new(|b| {
                    b.move_to(Point::new(cx, h * 0.14));
                    b.quadratic_curve_to(Point::new(cx, cy), Point::new(w * 0.86, cy));
                    b.quadratic_curve_to(Point::new(cx, cy), Point::new(cx, h * 0.86));
                    b.quadratic_curve_to(Point::new(cx, cy), Point::new(w * 0.14, cy));
                    b.quadratic_curve_to(Point::new(cx, cy), Point::new(cx, h * 0.14));
                    b.close();
                });
                frame.fill(&star, col);
            }
            IconKind::Equalizer => {
                let bars = [
                    (w * 0.24, h * 0.56, h * 0.28),
                    (w * 0.49, h * 0.24, h * 0.60),
                    (w * 0.74, h * 0.42, h * 0.42),
                ];
                for (bx, by, bh) in bars {
                    let r = Path::rounded_rectangle(
                        Point::new(bx - 1.7, by),
                        Size::new(3.4, bh),
                        1.7.into(),
                    );
                    frame.fill(&r, col);
                }
            }
            IconKind::Translate => {
                let p = Path::new(|b| {
                    b.move_to(Point::new(w * 0.18, h * 0.28));
                    b.line_to(Point::new(w * 0.58, h * 0.28));
                    b.move_to(Point::new(w * 0.38, h * 0.18));
                    b.line_to(Point::new(w * 0.38, h * 0.28));
                    b.move_to(Point::new(w * 0.26, h * 0.28));
                    b.quadratic_curve_to(Point::new(w * 0.36, h * 0.54), Point::new(w * 0.52, h * 0.66));
                    b.move_to(Point::new(w * 0.50, h * 0.28));
                    b.quadratic_curve_to(Point::new(w * 0.40, h * 0.54), Point::new(w * 0.22, h * 0.68));
                    // Small A on lower-right
                    b.move_to(Point::new(w * 0.58, h * 0.80));
                    b.line_to(Point::new(w * 0.72, h * 0.46));
                    b.line_to(Point::new(w * 0.86, h * 0.80));
                    b.move_to(Point::new(w * 0.63, h * 0.70));
                    b.line_to(Point::new(w * 0.81, h * 0.70));
                });
                frame.stroke(&p, stroke(1.7));
            }
            IconKind::Download(done) => {
                if done {
                    let check = Path::new(|b| {
                        b.move_to(Point::new(w * 0.22, h * 0.52));
                        b.line_to(Point::new(w * 0.42, h * 0.72));
                        b.line_to(Point::new(w * 0.80, h * 0.28));
                    });
                    frame.stroke(&check, stroke(2.1));
                } else {
                    let p = Path::new(|b| {
                        b.move_to(Point::new(cx, h * 0.20));
                        b.line_to(Point::new(cx, h * 0.64));
                        b.move_to(Point::new(w * 0.32, h * 0.48));
                        b.line_to(Point::new(cx, h * 0.66));
                        b.line_to(Point::new(w * 0.68, h * 0.48));
                        b.move_to(Point::new(w * 0.22, h * 0.78));
                        b.line_to(Point::new(w * 0.78, h * 0.78));
                    });
                    frame.stroke(&p, stroke(1.8));
                }
            }
            IconKind::Playlist => {
                let p = Path::new(|b| {
                    b.move_to(Point::new(w * 0.20, h * 0.28));
                    b.line_to(Point::new(w * 0.74, h * 0.28));
                    b.move_to(Point::new(w * 0.20, h * 0.50));
                    b.line_to(Point::new(w * 0.74, h * 0.50));
                    b.move_to(Point::new(w * 0.20, h * 0.72));
                    b.line_to(Point::new(w * 0.52, h * 0.72));
                });
                frame.stroke(&p, stroke(1.9));
                let dot = Path::circle(Point::new(w * 0.72, h * 0.72), 3.0);
                frame.fill(&dot, col);
            }
            IconKind::Queue => {
                // Spotify-style Queue icon: rounded top "Now Playing" pill + 2 upcoming lines below
                let top_pill = Path::rounded_rectangle(
                    Point::new(w * 0.18, h * 0.20),
                    Size::new(w * 0.64, h * 0.17),
                    2.0.into(),
                );
                frame.stroke(&top_pill, stroke(1.75));
                let lines = Path::new(|b| {
                    b.move_to(Point::new(w * 0.18, h * 0.56));
                    b.line_to(Point::new(w * 0.82, h * 0.56));
                    b.move_to(Point::new(w * 0.18, h * 0.76));
                    b.line_to(Point::new(w * 0.82, h * 0.76));
                });
                frame.stroke(&lines, stroke(1.9));
            }
            IconKind::Plus => {
                let p = Path::new(|b| {
                    b.move_to(Point::new(cx, h * 0.22));
                    b.line_to(Point::new(cx, h * 0.78));
                    b.move_to(Point::new(w * 0.22, cy));
                    b.line_to(Point::new(w * 0.78, cy));
                });
                frame.stroke(&p, stroke(2.0));
            }
            IconKind::Expand => {
                let p = Path::new(|b| {
                    // Top-right corner arrow
                    b.move_to(Point::new(w * 0.56, h * 0.22));
                    b.line_to(Point::new(w * 0.78, h * 0.22));
                    b.line_to(Point::new(w * 0.78, h * 0.44));
                    b.move_to(Point::new(w * 0.78, h * 0.22));
                    b.line_to(Point::new(w * 0.54, h * 0.46));
                    // Bottom-left corner arrow
                    b.move_to(Point::new(w * 0.44, h * 0.78));
                    b.line_to(Point::new(w * 0.22, h * 0.78));
                    b.line_to(Point::new(w * 0.22, h * 0.56));
                    b.move_to(Point::new(w * 0.22, h * 0.78));
                    b.line_to(Point::new(w * 0.46, h * 0.54));
                });
                frame.stroke(&p, stroke(1.8));
            }
            IconKind::Back => {
                // Crisp, unmistakable left-pointing back arrow `←`
                let arrow = Path::new(|b| {
                    b.move_to(Point::new(w * 0.78, cy));
                    b.line_to(Point::new(w * 0.24, cy));
                    b.move_to(Point::new(w * 0.48, h * 0.24));
                    b.line_to(Point::new(w * 0.22, cy));
                    b.line_to(Point::new(w * 0.48, h * 0.76));
                });
                frame.stroke(&arrow, stroke(2.0));
            }
            IconKind::Close => {
                let x = Path::new(|b| {
                    b.move_to(Point::new(w * 0.26, h * 0.26));
                    b.line_to(Point::new(w * 0.74, h * 0.74));
                    b.move_to(Point::new(w * 0.74, h * 0.26));
                    b.line_to(Point::new(w * 0.26, h * 0.74));
                });
                frame.stroke(&x, stroke(2.0));
            }
        }

        vec![frame.into_geometry()]
    }
}

pub fn icon_canvas<'a, Message: 'a>(
    kind: IconKind,
    size: f32,
    color: Rgba,
) -> Element<'a, Message> {
    Canvas::new(VectorIcon { kind, color })
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .into()
}

fn brand_mono_color(is_dark: bool) -> iced::Color {
    if is_dark {
        iced::Color::WHITE
    } else {
        iced::Color::from_rgb(0.06, 0.06, 0.08)
    }
}

/// Crisp monochrome Google `G` logo: pure white in Dark theme, pure black in Light theme.
pub fn google_brand_icon<'a, Message: 'a>(size: f32, is_dark: bool) -> Element<'a, Message> {
    let col = brand_mono_color(is_dark);
    svg(svg::Handle::from_memory(GOOGLE_MONO_SVG))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .style(move |_, _| svg::Style { color: Some(col) })
        .into()
}

/// Crisp monochrome Discord logo: pure white in Dark theme, pure black in Light theme.
pub fn discord_brand_icon<'a, Message: 'a>(size: f32, is_dark: bool) -> Element<'a, Message> {
    let col = brand_mono_color(is_dark);
    svg(svg::Handle::from_memory(DISCORD_MONO_SVG))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .style(move |_, _| svg::Style { color: Some(col) })
        .into()
}
