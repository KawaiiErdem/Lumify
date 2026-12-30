use iced::widget::canvas::{self, Canvas, Geometry, LineCap, LineJoin, Path, Program, Stroke};
use iced::{Element, Length, Point, Rectangle, Renderer, Size, Theme, mouse};
use lumify_core::{RepeatMode, ShuffleMode};
use lumify_theme::Rgba;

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
    Plus,
    Expand,
    Shrink,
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
                // Clean left bar + left-pointing rounded triangle
                let bar = Path::rounded_rectangle(
                    Point::new(w * 0.20, h * 0.24),
                    Size::new(2.4, h * 0.52),
                    1.2.into(),
                );
                frame.fill(&bar, col);
                let tri = Path::new(|b| {
                    b.move_to(Point::new(w * 0.34, cy));
                    b.line_to(Point::new(w * 0.78, h * 0.24));
                    b.line_to(Point::new(w * 0.78, h * 0.76));
                    b.close();
                });
                frame.fill(&tri, col);
                frame.stroke(&tri, stroke(1.8));
            }
            IconKind::Next => {
                let bar = Path::rounded_rectangle(
                    Point::new(w * 0.80 - 2.4, h * 0.24),
                    Size::new(2.4, h * 0.52),
                    1.2.into(),
                );
                frame.fill(&bar, col);
                let tri = Path::new(|b| {
                    b.move_to(Point::new(w * 0.66, cy));
                    b.line_to(Point::new(w * 0.22, h * 0.24));
                    b.line_to(Point::new(w * 0.22, h * 0.76));
                    b.close();
                });
                frame.fill(&tri, col);
                frame.stroke(&tri, stroke(1.8));
            }
            IconKind::PlayPause(morph) => {
                let t = morph.clamp(0.0, 1.0);
                if t < 0.5 {
                    let s = 1.0 - t * 0.35;
                    let tri = Path::new(|b| {
                        b.move_to(Point::new(cx - w * 0.20 * s, cy - h * 0.28 * s));
                        b.line_to(Point::new(cx + w * 0.28 * s, cy));
                        b.line_to(Point::new(cx - w * 0.20 * s, cy + h * 0.28 * s));
                        b.close();
                    });
                    frame.fill(&tri, col);
                    frame.stroke(&tri, stroke(2.2));
                } else {
                    let spread = ((t - 0.5) * 2.0).clamp(0.2, 1.0);
                    let bar_w = 3.4;
                    let bar_h = h * 0.54;
                    let offset = w * 0.14 * spread;
                    let left = Path::rounded_rectangle(
                        Point::new(cx - offset - bar_w * 0.5, cy - bar_h * 0.5),
                        Size::new(bar_w, bar_h),
                        1.7.into(),
                    );
                    let right = Path::rounded_rectangle(
                        Point::new(cx + offset - bar_w * 0.5, cy - bar_h * 0.5),
                        Size::new(bar_w, bar_h),
                        1.7.into(),
                    );
                    frame.fill(&left, col);
                    frame.fill(&right, col);
                }
            }
            IconKind::Shuffle(mode) => {
                let p = Path::new(|b| {
                    b.move_to(Point::new(w * 0.16, h * 0.34));
                    b.line_to(Point::new(w * 0.36, h * 0.34));
                    b.line_to(Point::new(w * 0.62, h * 0.70));
                    b.line_to(Point::new(w * 0.80, h * 0.70));

                    b.move_to(Point::new(w * 0.16, h * 0.70));
                    b.line_to(Point::new(w * 0.36, h * 0.70));
                    b.line_to(Point::new(w * 0.62, h * 0.34));
                    b.line_to(Point::new(w * 0.80, h * 0.34));

                    // Arrow heads
                    b.move_to(Point::new(w * 0.70, h * 0.24));
                    b.line_to(Point::new(w * 0.81, h * 0.34));
                    b.line_to(Point::new(w * 0.70, h * 0.44));

                    b.move_to(Point::new(w * 0.70, h * 0.60));
                    b.line_to(Point::new(w * 0.81, h * 0.70));
                    b.line_to(Point::new(w * 0.70, h * 0.80));
                });
                frame.stroke(&p, stroke(1.7));
                if mode == ShuffleMode::SmartAi {
                    // Spotify-style Smart Shuffle 4-point AI star badge on top-left/corner
                    let sx = w * 0.24;
                    let sy = h * 0.18;
                    let sr = w * 0.13;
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
                let p = Path::new(|b| {
                    b.move_to(Point::new(w * 0.22, h * 0.44));
                    b.line_to(Point::new(w * 0.22, h * 0.32));
                    b.line_to(Point::new(w * 0.78, h * 0.32));

                    b.move_to(Point::new(w * 0.68, h * 0.22));
                    b.line_to(Point::new(w * 0.79, h * 0.32));
                    b.line_to(Point::new(w * 0.68, h * 0.42));

                    b.move_to(Point::new(w * 0.78, h * 0.56));
                    b.line_to(Point::new(w * 0.78, h * 0.68));
                    b.line_to(Point::new(w * 0.22, h * 0.68));

                    b.move_to(Point::new(w * 0.32, h * 0.58));
                    b.line_to(Point::new(w * 0.21, h * 0.68));
                    b.line_to(Point::new(w * 0.32, h * 0.78));
                });
                frame.stroke(&p, stroke(1.7));
                if mode == RepeatMode::One {
                    let dot = Path::circle(Point::new(cx, cy), 2.1);
                    frame.fill(&dot, col);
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
            IconKind::Shrink => {
                let p = Path::new(|b| {
                    b.move_to(Point::new(w * 0.54, h * 0.24));
                    b.line_to(Point::new(w * 0.54, h * 0.46));
                    b.line_to(Point::new(w * 0.76, h * 0.46));
                    b.move_to(Point::new(w * 0.46, h * 0.76));
                    b.line_to(Point::new(w * 0.46, h * 0.54));
                    b.line_to(Point::new(w * 0.24, h * 0.54));
                });
                frame.stroke(&p, stroke(1.8));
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
