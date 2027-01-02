use std::time::Instant;

use iced::advanced::graphics::geometry::Renderer as _;
use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self, Quad};
use iced::advanced::widget::tree::{self, Tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, Widget};
use iced::border::Radius;
use iced::gradient::Linear;
use iced::widget::canvas::{self, Canvas, Geometry, LineCap, LineJoin, Path, Program, Stroke};
use iced::{
    Background, Border, Color, Element, Event, Font, Gradient, Length, Point, Radians, Rectangle,
    Renderer, Shadow, Size, Theme, Transformation, Vector, mouse, window,
};
use lumify_lyrics::{
    WordSpan, compute_word_spans_for_line, hop_state, word_hit, word_sung,
};
use lumify_theme::{MaterialScheme, Rgba};

use crate::style::{is_lite_renderer, to_iced};

// ---------------------------------------------------------------------------
// 1. Sliding Active Nav Pill Backdrop (smooth vertical glide between tabs)
// ---------------------------------------------------------------------------

struct SlidingPillProgram {
    pill_y: f32,
    pill_h: f32,
    scheme: MaterialScheme,
    glass_mix: f32,
}

impl<Message> Program<Message> for SlidingPillProgram {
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
        let g = if is_lite_renderer() {
            0.0
        } else {
            self.glass_mix.clamp(0.0, 1.0)
        };
        let fill = self.scheme.primary_container.with_alpha(0.86 - g * 0.34);
        let pill = Path::rounded_rectangle(
            Point::new(0.0, self.pill_y),
            Size::new(bounds.width, self.pill_h),
            16.0.into(),
        );
        frame.fill(&pill, to_iced(fill));

        let rim_alpha = 0.28 + g * 0.44;
        frame.stroke(
            &pill,
            Stroke {
                style: canvas::Style::Solid(Color::from_rgba(1.0, 1.0, 1.0, rim_alpha)),
                width: 1.15,
                ..Stroke::default()
            },
        );
        vec![frame.into_geometry()]
    }
}

pub fn sliding_nav_pill<'a, Message: 'a>(
    pill_y: f32,
    pill_h: f32,
    scheme: MaterialScheme,
    glass_mix: f32,
) -> Element<'a, Message> {
    Canvas::new(SlidingPillProgram {
        pill_y,
        pill_h,
        scheme,
        glass_mix,
    })
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

// ---------------------------------------------------------------------------
// 2. Spinning Interactive L Logo (Easter Egg Trigger!)
// ---------------------------------------------------------------------------

struct SpinningLogoProgram {
    angle_rad: f32,
    color: Rgba,
}

impl<Message> Program<Message> for SpinningLogoProgram {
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
        let cx = bounds.width * 0.5;
        let cy = bounds.height * 0.5;
        frame.translate(Vector::new(cx, cy));
        frame.rotate(self.angle_rad);

        let col = to_iced(self.color);
        let l_path = Path::new(|b| {
            b.move_to(Point::new(-6.0, -10.5));
            b.line_to(Point::new(-6.0, 9.0));
            b.line_to(Point::new(7.5, 9.0));
        });
        frame.stroke(
            &l_path,
            Stroke {
                style: canvas::Style::Solid(col),
                width: 5.4,
                line_cap: LineCap::Round,
                line_join: LineJoin::Round,
                ..Stroke::default()
            },
        );
        let sparkle = |cx: f32, cy: f32, r: f32| {
            let inner = r * 0.28;
            Path::new(|b| {
                b.move_to(Point::new(cx, cy - r));
                b.quadratic_curve_to(Point::new(cx + inner, cy - inner), Point::new(cx + r, cy));
                b.quadratic_curve_to(Point::new(cx + inner, cy + inner), Point::new(cx, cy + r));
                b.quadratic_curve_to(Point::new(cx - inner, cy + inner), Point::new(cx - r, cy));
                b.quadratic_curve_to(Point::new(cx - inner, cy - inner), Point::new(cx, cy - r));
                b.close();
            })
        };
        // Two diagonal 4-point sparkles at the upper-right of the L
        frame.fill(&sparkle(4.8, -5.0, 4.2), col);
        frame.fill(&sparkle(10.2, -10.4, 2.7), col);

        vec![frame.into_geometry()]
    }
}

pub fn spinning_logo<'a, Message: 'a>(angle_rad: f32, color: Rgba) -> Element<'a, Message> {
    Canvas::new(SpinningLogoProgram { angle_rad, color })
        .width(Length::Fixed(36.0))
        .height(Length::Fixed(36.0))
        .into()
}

// ---------------------------------------------------------------------------
// 2b. Liquid-Physics Morphing Play/Pause Button (Organic Fluid Loading Morph!)
// ---------------------------------------------------------------------------

struct LiquidPlayProgram<Message> {
    play_morph: f32,
    is_loading: bool,
    time: f32,
    primary: Rgba,
    secondary: Rgba,
    fg: Rgba,
    on_press: Message,
}

struct LiquidPlayState {
    hovered: bool,
    pressed: bool,
    hover_pos: f32,
    hover_vel: f32,
    press_pos: f32,
    press_vel: f32,
    load_pos: f32,
    last_tick: Option<std::time::Instant>,
}

impl Default for LiquidPlayState {
    fn default() -> Self {
        Self {
            hovered: false,
            pressed: false,
            hover_pos: 0.0,
            hover_vel: 0.0,
            press_pos: 0.0,
            press_vel: 0.0,
            load_pos: 0.0,
            last_tick: None,
        }
    }
}

impl LiquidPlayState {
    fn step(&mut self, target_h: f32, target_p: f32, target_load: f32) -> bool {
        let now = std::time::Instant::now();
        let dt = self
            .last_tick
            .map(|prev| (now - prev).as_secs_f32().clamp(0.001, 0.033))
            .unwrap_or(1.0 / 60.0);
        self.last_tick = Some(now);

        // Smooth bouncy spring physics matching motion_button
        let k = 260.0_f32;
        let d = 22.0_f32;
        let acc_h = k * (target_h - self.hover_pos) - d * self.hover_vel;
        self.hover_vel += acc_h * dt;
        self.hover_pos = (self.hover_pos + self.hover_vel * dt).clamp(-0.1, 1.25);

        let k_p = 360.0_f32;
        let d_p = 26.0_f32;
        let acc_p = k_p * (target_p - self.press_pos) - d_p * self.press_vel;
        self.press_vel += acc_p * dt;
        self.press_pos = (self.press_pos + self.press_vel * dt).clamp(-0.1, 1.25);

        let load_rate = 1.0 - (-9.5 * dt).exp();
        self.load_pos += (target_load - self.load_pos) * load_rate;

        (target_h - self.hover_pos).abs() > 0.003
            || self.hover_vel.abs() > 0.01
            || (target_p - self.press_pos).abs() > 0.003
            || self.press_vel.abs() > 0.01
            || (target_load - self.load_pos).abs() > 0.003
    }
}

impl<Message: Clone> Program<Message> for LiquidPlayProgram<Message> {
    type State = LiquidPlayState;

    fn update(
        &self,
        state: &mut Self::State,
        event: &iced::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<Message>> {
        let over = cursor.is_over(bounds);
        let was_over = state.hovered;
        state.hovered = over;
        let target_h = if over { 1.0 } else { 0.0 };
        let target_p = if state.pressed { 1.0 } else { 0.0 };
        let target_load = if self.is_loading { 1.0 } else { 0.0 };

        match event {
            iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if over => {
                state.pressed = true;
                state.last_tick = Some(std::time::Instant::now());
                Some(canvas::Action::request_redraw())
            }
            iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                let was = state.pressed;
                state.pressed = false;
                state.last_tick = Some(std::time::Instant::now());
                if was && over {
                    Some(canvas::Action::publish(self.on_press.clone()))
                } else {
                    Some(canvas::Action::request_redraw())
                }
            }
            iced::Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if over != was_over {
                    state.last_tick = Some(std::time::Instant::now());
                    Some(canvas::Action::request_redraw())
                } else {
                    None
                }
            }
            iced::Event::Window(iced::window::Event::RedrawRequested(_)) => {
                if state.step(target_h, target_p, target_load) || self.is_loading {
                    Some(canvas::Action::request_redraw())
                } else {
                    state.last_tick = None;
                    None
                }
            }
            _ => None,
        }
    }

    fn mouse_interaction(
        &self,
        _state: &Self::State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if cursor.is_over(bounds) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }

    fn draw(
        &self,
        state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let cx = bounds.width * 0.5;
        let cy = bounds.height * 0.5;
        let base_r = bounds.width.min(bounds.height) * 0.43;
        let hover_t = state.hover_pos.clamp(0.0, 1.2);
        let press_t = state.press_pos.clamp(0.0, 1.2);
        let hover_scale = 1.0 + hover_t * 0.075 - press_t * 0.11;
        let load_m = state.load_pos.clamp(0.0, 1.0);

        // Smooth circle <-> rounded-squircle corner morph on hover/press (n: 2.0 -> 4.6),
        // PLUS organic rotating liquid-physics metaball when buffering!
        let superellipse_n = 2.0 + hover_t * 1.35 + press_t * 2.1 + self.play_morph * 0.45;
        let steps = 56;
        let t = self.time;
        let blob = Path::new(|b| {
            for i in 0..=steps {
                let theta = (i as f32 / steps as f32) * std::f32::consts::TAU;
                let ct = theta.cos();
                let st = theta.sin();
                // Superellipse radius for smooth circle -> soft squircle corner morph
                let sq_denom = (ct.abs().powf(superellipse_n) + st.abs().powf(superellipse_n))
                    .powf(1.0 / superellipse_n)
                    .max(0.001);
                let sq_r = 1.0 / sq_denom;
                let lobe3 = (theta * 3.0 + t * 5.2).sin() * 0.13;
                let lobe4 = (theta * 4.0 - t * 3.7).cos() * 0.075;
                let breathe = (t * 2.8).sin() * 0.04;
                let shape_r = sq_r * (1.0 - load_m) + (1.0 + lobe3 + lobe4 + breathe) * load_m;
                let r = base_r * hover_scale * shape_r;
                let p = Point::new(cx + ct * r, cy + st * r);
                if i == 0 {
                    b.move_to(p);
                } else {
                    b.line_to(p);
                }
            }
            b.close();
        });

        let body_col = if load_m > 0.05 {
            let pulse = 0.5 + 0.5 * (t * 3.6).sin();
            self.primary.lerp(self.secondary, pulse * 0.34 * load_m)
        } else {
            self.primary.lerp(self.fg, hover_t * 0.08 + press_t * 0.12)
        };
        frame.fill(&blob, to_iced(body_col));

        // Subtle luminous liquid rim highlight when morphing
        if load_m > 0.08 {
            let rim = Path::new(|b| {
                for i in 0..=24 {
                    let a = t * 4.4 + (i as f32 / 24.0) * std::f32::consts::PI * 1.15;
                    let lobe3 = (a * 3.0 + t * 5.2).sin() * 0.13;
                    let lobe4 = (a * 4.0 - t * 3.7).cos() * 0.075;
                    let r = base_r * hover_scale * (1.0 + load_m * (lobe3 + lobe4)) * 0.78;
                    let p = Point::new(cx + a.cos() * r, cy + a.sin() * r);
                    if i == 0 {
                        b.move_to(p);
                    } else {
                        b.line_to(p);
                    }
                }
            });
            frame.stroke(
                &rim,
                Stroke {
                    style: canvas::Style::Solid(to_iced(self.fg.with_alpha(0.55 * load_m))),
                    width: 2.4,
                    line_cap: LineCap::Round,
                    ..Stroke::default()
                },
            );
        }

        // Crisp Play / Pause glyph (fades smoothly during liquid loading morph)
        let glyph_alpha = (1.0 - load_m * 0.72).clamp(0.25, 1.0);
        let fg = to_iced(self.fg.with_alpha(glyph_alpha));
        let s = base_r * 0.44;
        if self.play_morph < 0.5 {
            let tri = Path::new(|b| {
                b.move_to(Point::new(cx - s * 0.45, cy - s * 0.85));
                b.line_to(Point::new(cx + s * 0.95, cy));
                b.line_to(Point::new(cx - s * 0.45, cy + s * 0.85));
                b.close();
            });
            frame.fill(&tri, fg);
        } else {
            let bw = s * 0.42;
            let bh = s * 1.65;
            let gap = s * 0.28;
            frame.fill_rectangle(Point::new(cx - gap - bw, cy - bh * 0.5), Size::new(bw, bh), fg);
            frame.fill_rectangle(Point::new(cx + gap, cy - bh * 0.5), Size::new(bw, bh), fg);
        }

        vec![frame.into_geometry()]
    }
}

pub fn liquid_play_button<'a, Message: Clone + 'a>(
    play_morph: f32,
    is_loading: bool,
    time: f32,
    diameter: f32,
    primary: Rgba,
    secondary: Rgba,
    fg: Rgba,
    on_press: Message,
) -> Element<'a, Message> {
    Canvas::new(LiquidPlayProgram {
        play_morph,
        is_loading,
        time,
        primary,
        secondary,
        fg,
        on_press,
    })
    .width(Length::Fixed(diameter))
    .height(Length::Fixed(diameter))
    .into()
}

// ---------------------------------------------------------------------------
// 3. Progressive Rounded Top & Bottom Frosted Edge Blur/Fade Overlay (Zero Sharp Corners!)
// ---------------------------------------------------------------------------

pub struct ScrollEdgeFade {
    top_height: f32,
    bottom_height: f32,
    color: Rgba,
    strength: f32,
    corner_radius: f32,
}

impl ScrollEdgeFade {
    pub fn new(
        color: Rgba,
        top_height: f32,
        bottom_height: f32,
        strength: f32,
        corner_radius: f32,
    ) -> Self {
        Self {
            top_height,
            bottom_height,
            color,
            strength: strength.clamp(0.0, 1.0),
            corner_radius: corner_radius.max(0.0),
        }
    }
}

impl<Message> Widget<Message, iced::Theme, iced::Renderer> for ScrollEdgeFade {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::Node::new(limits.max())
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut iced::Renderer,
        _theme: &iced::Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let top_a = (0.99 * self.strength).clamp(0.0, 0.99);
        let hi_a = (0.86 * self.strength).clamp(0.0, 0.92);
        let mid_a = (0.58 * self.strength).clamp(0.0, 0.78);
        let soft_a = (0.28 * self.strength).clamp(0.0, 0.48);
        let mist_a = (0.10 * self.strength).clamp(0.0, 0.24);

        // Top progressive frosted blur/fade (thick at very top edge, melting smoothly downward!)
        if self.top_height > 1.0 && bounds.height > self.top_height * 1.3 {
            let r = self.corner_radius.min(self.top_height * 0.95);
            let top_bounds = Rectangle {
                x: bounds.x,
                y: bounds.y,
                width: bounds.width,
                height: self.top_height,
            };
            let grad = Gradient::Linear(
                Linear::new(Radians(std::f32::consts::PI))
                    .add_stop(0.0, to_iced(self.color.with_alpha(top_a)))
                    .add_stop(0.22, to_iced(self.color.with_alpha(hi_a)))
                    .add_stop(0.46, to_iced(self.color.with_alpha(mid_a)))
                    .add_stop(0.72, to_iced(self.color.with_alpha(soft_a)))
                    .add_stop(0.88, to_iced(self.color.with_alpha(mist_a)))
                    .add_stop(1.0, to_iced(self.color.with_alpha(0.0))),
            );
            renderer.fill_quad(
                Quad {
                    bounds: top_bounds,
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius: Radius {
                            top_left: r,
                            top_right: r,
                            bottom_right: 0.0,
                            bottom_left: 0.0,
                        },
                    },
                    shadow: Shadow::default(),
                    snap: false,
                },
                Background::Gradient(grad),
            );
        }

        // Bottom progressive frosted blur/fade (melting smoothly upward from bottom edge!)
        if self.bottom_height > 1.0 && bounds.height > self.bottom_height * 1.3 {
            let r = self.corner_radius.min(self.bottom_height * 0.95);
            let bot_bounds = Rectangle {
                x: bounds.x,
                y: bounds.y + bounds.height - self.bottom_height,
                width: bounds.width,
                height: self.bottom_height,
            };
            let grad = Gradient::Linear(
                Linear::new(Radians(std::f32::consts::PI))
                    .add_stop(0.0, to_iced(self.color.with_alpha(0.0)))
                    .add_stop(0.12, to_iced(self.color.with_alpha(mist_a)))
                    .add_stop(0.28, to_iced(self.color.with_alpha(soft_a)))
                    .add_stop(0.54, to_iced(self.color.with_alpha(mid_a)))
                    .add_stop(0.78, to_iced(self.color.with_alpha(hi_a)))
                    .add_stop(1.0, to_iced(self.color.with_alpha(top_a))),
            );
            renderer.fill_quad(
                Quad {
                    bounds: bot_bounds,
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius: Radius {
                            top_left: 0.0,
                            top_right: 0.0,
                            bottom_right: r,
                            bottom_left: r,
                        },
                    },
                    shadow: Shadow::default(),
                    snap: false,
                },
                Background::Gradient(grad),
            );
        }
    }
}

pub fn scroll_edge_fade<'a, Message: 'a>(
    color: Rgba,
    top_height: f32,
    bottom_height: f32,
    strength: f32,
    corner_radius: f32,
) -> Element<'a, Message> {
    Element::new(ScrollEdgeFade::new(
        color,
        top_height,
        bottom_height,
        strength,
        corner_radius,
    ))
}

// ---------------------------------------------------------------------------
// 4. Falling Sakura Petals Ambient Overlay (Non-blocking Canvas)
// ---------------------------------------------------------------------------

struct SakuraPetalsProgram {
    time: f32,
    primary: Rgba,
}

impl<Message> Program<Message> for SakuraPetalsProgram {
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
        let w = bounds.width.max(1.0);
        let h = bounds.height.max(1.0);
        let petal_col = self.primary.lerp(Rgba::rgb(1.0, 0.88, 0.93), 0.45);

        for i in 0..22 {
            let fi = i as f32;
            let seed_x = (fi * 0.6180339887).fract();
            let seed_y = (fi * 0.3819660113).fract();
            let speed = 0.032 + (fi % 5.0) * 0.011;
            let y_norm = (seed_y + self.time * speed).fract();
            let sway = (self.time * (0.9 + (fi % 3.0) * 0.35) + fi * 1.7).sin() * 28.0;
            let x = (seed_x * w + self.time * (14.0 + (fi % 4.0) * 4.0) + sway).rem_euclid(w + 40.0)
                - 20.0;
            let y = y_norm * (h + 40.0) - 20.0;
            let rot = self.time * (0.7 + (fi % 4.0) * 0.25) + fi;
            let scale = 0.65 + (fi % 4.0) * 0.22;
            let alpha = (0.34 + (fi % 3.0) * 0.14)
                * (1.0 - (y_norm - 0.5).abs() * 1.6).clamp(0.15, 1.0);

            frame.with_save(|f| {
                f.translate(Vector::new(x, y));
                f.rotate(rot);
                let petal = Path::new(|b| {
                    b.move_to(Point::new(0.0, -7.0 * scale));
                    b.bezier_curve_to(
                        Point::new(6.0 * scale, -4.5 * scale),
                        Point::new(5.5 * scale, 4.0 * scale),
                        Point::new(0.0, 7.0 * scale),
                    );
                    b.bezier_curve_to(
                        Point::new(-5.5 * scale, 4.0 * scale),
                        Point::new(-6.0 * scale, -4.5 * scale),
                        Point::new(0.0, -7.0 * scale),
                    );
                    b.close();
                });
                f.fill(&petal, to_iced(petal_col.with_alpha(alpha)));
            });
        }
        vec![frame.into_geometry()]
    }
}

pub fn sakura_petals_overlay<'a, Message: 'a>(time: f32, primary: Rgba) -> Element<'a, Message> {
    Canvas::new(SakuraPetalsProgram { time, primary })
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

// ---------------------------------------------------------------------------
// 5. Manga Paper Halftone & Torn-Edge Overlay (Non-blocking Canvas)
// ---------------------------------------------------------------------------

struct MangaPaperProgram {
    ink: Rgba,
}

impl<Message> Program<Message> for MangaPaperProgram {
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

        let dot_col = to_iced(self.ink.with_alpha(0.09));
        for gx in 0..14 {
            for gy in 0..9 {
                let px = w - 18.0 - gx as f32 * 14.0;
                let py = 16.0 + gy as f32 * 14.0;
                let r = (3.4 - (gx + gy) as f32 * 0.22).max(0.0);
                if r > 0.3 {
                    frame.fill(&Path::circle(Point::new(px, py), r), dot_col);
                }
            }
        }
        for gx in 0..12 {
            for gy in 0..8 {
                let px = 18.0 + gx as f32 * 14.0;
                let py = h - 18.0 - gy as f32 * 14.0;
                let r = (3.0 - (gx + gy) as f32 * 0.22).max(0.0);
                if r > 0.3 {
                    frame.fill(&Path::circle(Point::new(px, py), r), dot_col);
                }
            }
        }

        let tear = Path::new(|b| {
            b.move_to(Point::new(0.0, 4.0));
            let mut x = 0.0;
            let mut up = true;
            while x < w {
                x += 22.0;
                b.line_to(Point::new(x, if up { 8.5 } else { 3.5 }));
                up = !up;
            }
        });
        frame.stroke(
            &tear,
            Stroke {
                style: canvas::Style::Solid(to_iced(self.ink.with_alpha(0.18))),
                width: 1.4,
                ..Stroke::default()
            },
        );
        vec![frame.into_geometry()]
    }
}

pub fn manga_paper_overlay<'a, Message: 'a>(ink: Rgba) -> Element<'a, Message> {
    Canvas::new(MangaPaperProgram { ink })
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

// ---------------------------------------------------------------------------
// 6. Waterfall ("Şelale") Slide Wrapper — Strictly Clipped & Smoothly Fading (ZERO bleed!)
// ---------------------------------------------------------------------------

pub struct WaterfallItem<'a, Message> {
    content: Element<'a, Message>,
    offset_x: f32,
    opacity: f32,
    veil_color: Rgba,
    width: Length,
}

impl<'a, Message> WaterfallItem<'a, Message> {
    pub fn new(
        content: impl Into<Element<'a, Message>>,
        offset_x: f32,
        opacity: f32,
        veil_color: Rgba,
    ) -> Self {
        Self {
            content: content.into(),
            offset_x,
            opacity: opacity.clamp(0.0, 1.0),
            veil_color,
            width: Length::Fill,
        }
    }
}

impl<'a, Message> Widget<Message, iced::Theme, iced::Renderer> for WaterfallItem<'a, Message> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        Size::new(self.width, Length::Shrink)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        self.content
            .as_widget()
            .mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        if self.opacity <= 0.02 {
            return;
        }
        if (self.offset_x.abs() < 0.5 && self.opacity > 0.985) || is_lite_renderer() {
            self.content.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                layout,
                cursor,
                viewport,
            );
        } else {
            let bounds = layout.bounds();
            let shifted_bounds = Rectangle {
                x: bounds.x + self.offset_x,
                y: bounds.y,
                width: bounds.width,
                height: bounds.height,
            };
            // Strictly reject items shifted outside the center pane viewport!
            if shifted_bounds.intersection(viewport).is_none() {
                return;
            }
            // CRITICAL: Shift child viewport by `-offset_x` so ANY inner widget (`text_input`,
            // `HorizontalWheelRow`, `image`) clips strictly inside the center pane and NEVER
            // pushes a sub-layer over the right-hand music panel!
            let clipped_child_vp = Rectangle {
                x: viewport.x - self.offset_x,
                y: viewport.y,
                width: viewport.width,
                height: viewport.height,
            };
            renderer.with_transformation(Transformation::translate(self.offset_x, 0.0), |r| {
                self.content.as_widget().draw(
                    &tree.children[0],
                    r,
                    theme,
                    style,
                    layout,
                    cursor,
                    &clipped_child_vp,
                );
                let veil_a = (1.0 - self.opacity).clamp(0.0, 0.96);
                if veil_a > 0.02 {
                    r.fill_quad(
                        Quad {
                            bounds,
                            border: Border {
                                color: Color::TRANSPARENT,
                                width: 0.0,
                                radius: 12.0.into(),
                            },
                            shadow: Shadow::default(),
                            snap: false,
                        },
                        Background::Color(to_iced(self.veil_color.with_alpha(veil_a))),
                    );
                }
            });
        }
    }
}

pub fn waterfall_item<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
    motion: (f32, f32),
    veil_color: Rgba,
) -> Element<'a, Message> {
    Element::new(WaterfallItem::new(content, motion.0, motion.1, veil_color))
}

// ---------------------------------------------------------------------------
// 7. True Fade Transition Veil (Smooth Fade for Sub-Tabs, Onboarding & Modals)
// ---------------------------------------------------------------------------

pub struct FadeVeil<'a, Message> {
    content: Element<'a, Message>,
    opacity: f32,
    veil_color: Rgba,
    radius: f32,
}

impl<'a, Message> FadeVeil<'a, Message> {
    pub fn new(
        content: impl Into<Element<'a, Message>>,
        opacity: f32,
        veil_color: Rgba,
        radius: f32,
    ) -> Self {
        Self {
            content: content.into(),
            opacity: opacity.clamp(0.0, 1.0),
            veil_color,
            radius,
        }
    }
}

impl<'a, Message> Widget<Message, iced::Theme, iced::Renderer> for FadeVeil<'a, Message> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        self.content
            .as_widget()
            .mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
        let veil_alpha = (1.0 - self.opacity).clamp(0.0, 0.92);
        if veil_alpha > 0.015 {
            renderer.fill_quad(
                Quad {
                    bounds: layout.bounds(),
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius: self.radius.into(),
                    },
                    shadow: Shadow::default(),
                    snap: false,
                },
                Background::Color(to_iced(self.veil_color.with_alpha(veil_alpha))),
            );
        }
    }
}

pub fn fade_veil<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
    opacity: f32,
    veil_color: Rgba,
    radius: f32,
) -> Element<'a, Message> {
    Element::new(FadeVeil::new(content, opacity, veil_color, radius))
}

// ---------------------------------------------------------------------------
// 8. Optical Multi-Pass Gaussian Blurred Lyric Line (Apple Music style defocus!)
// ---------------------------------------------------------------------------

pub struct BlurredLyric<'a, Message> {
    content: Element<'a, Message>,
    color: Rgba,
    blur_radius: f32,
    scale: f32,
}

impl<'a, Message> BlurredLyric<'a, Message> {
    pub fn new(content: impl Into<Element<'a, Message>>, color: Rgba, blur_radius: f32) -> Self {
        Self {
            content: content.into(),
            color,
            blur_radius: blur_radius.clamp(0.0, 3.2),
            scale: 1.0,
        }
    }

    pub fn scale(mut self, scale: f32) -> Self {
        self.scale = scale.clamp(0.88, 1.25);
        self
    }
}

impl<'a, Message> Widget<Message, iced::Theme, iced::Renderer> for BlurredLyric<'a, Message> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        // Crucial performance fix: NEVER draw off-screen blurred lyric lines!
        if bounds.intersection(viewport).is_none() {
            return;
        }
        let base_style = renderer::Style {
            text_color: to_iced(self.color),
        };
        let use_scale = !is_lite_renderer() && (self.scale - 1.0).abs() > 0.002;
        let xform = if use_scale {
            // Anchor smoothly at left-center so scaled active lyric expands gracefully rightward without shifting left margin!
            Transformation::translate(bounds.x, bounds.center_y())
                * Transformation::scale(self.scale)
                * Transformation::translate(-bounds.x, -bounds.center_y())
        } else {
            Transformation::IDENTITY
        };

        let draw_passes = |ren: &mut iced::Renderer| {
            if self.blur_radius < 0.20 || is_lite_renderer() {
                self.content.as_widget().draw(
                    &tree.children[0],
                    ren,
                    theme,
                    &base_style,
                    layout,
                    cursor,
                    viewport,
                );
                return;
            }

            let r = self.blur_radius;
            let core_style = renderer::Style {
                text_color: to_iced(self.color.with_alpha((self.color.a * 0.42).clamp(0.02, 0.50))),
            };
            self.content.as_widget().draw(
                &tree.children[0],
                ren,
                theme,
                &core_style,
                layout,
                cursor,
                viewport,
            );

            let halo_style = renderer::Style {
                text_color: to_iced(self.color.with_alpha((self.color.a * 0.18).clamp(0.02, 0.24))),
            };
            // Fast 4-pass diagonal optical blur (2x faster text throughput than 8-pass, silky defocus!)
            for (dx, dy) in [(-r, -r), (r, -r), (-r, r), (r, r)] {
                ren.with_transformation(Transformation::translate(dx * 0.75, dy * 0.75), |sub| {
                    self.content.as_widget().draw(
                        &tree.children[0],
                        sub,
                        theme,
                        &halo_style,
                        layout,
                        cursor,
                        viewport,
                    );
                });
            }
        };

        if use_scale {
            renderer.with_transformation(xform, draw_passes);
        } else {
            draw_passes(renderer);
        }
    }
}

pub fn blurred_lyric_scaled<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
    color: Rgba,
    blur_radius: f32,
    scale: f32,
) -> Element<'a, Message> {
    Element::new(BlurredLyric::new(content, color, blur_radius).scale(scale))
}

// ---------------------------------------------------------------------------
// 8b. Sekaipop-Exact Karaoke Lyric Line (Auto-Fit Single Row + Crisp DiamondDot + 6-Diamond Burst!)
// ---------------------------------------------------------------------------

pub struct KaraokeLyricLine<'a, Message> {
    words: Vec<Element<'a, Message>>,
    has_gap: Vec<bool>,
    spans: Vec<WordSpan>,
    time_sec: f32,
    focus: f32,
    /// Distance from continuous lyric cursor (`line_index - cursor_v`): drives pre-line word wave!
    cursor_dist: f32,
    font_size: f32,
    headroom: f32,
    dim_color: Rgba,
    lit_color: Rgba,
    marker_color: Rgba,
    accent_color: Rgba,
    outline_color: Rgba,
    is_blank: bool,
    line_start_sec: f32,
    next_line_sec: f32,
}

impl<'a, Message: 'a> KaraokeLyricLine<'a, Message> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        line: &lumify_core::SyncedLyricLine,
        next_line_sec: f32,
        rate: f32,
        time_sec: f32,
        focus: f32,
        cursor_dist: f32,
        font_size: f32,
        font: Font,
        headroom: f32,
        dim_color: Rgba,
        lit_color: Rgba,
        marker_color: Rgba,
        accent_color: Rgba,
        outline_color: Rgba,
    ) -> Self {
        let line_start_sec = line.timestamp_ms as f32 / 1000.0;
        let trimmed = line.text.trim();
        let is_blank = trimmed.is_empty() || trimmed == "♪" || trimmed == "♫" || trimmed == "...";
        let (tokens, spans) = if is_blank {
            (Vec::new(), Vec::new())
        } else {
            compute_word_spans_for_line(line, next_line_sec, rate)
        };
        let mut words = Vec::with_capacity(tokens.len());
        let mut has_gap = Vec::with_capacity(tokens.len());
        for tok in tokens {
            let sz = if tok.is_adlib {
                (font_size * 0.78).max(11.0)
            } else {
                font_size
            };
            words.push(
                iced::widget::text(tok.text)
                    .size(sz)
                    .font(font)
                    .wrapping(iced::widget::text::Wrapping::None)
                    .into(),
            );
            has_gap.push(tok.has_gap);
        }
        Self {
            words,
            has_gap,
            spans,
            time_sec,
            focus: focus.clamp(0.0, 1.0),
            cursor_dist,
            font_size,
            headroom: headroom.max(0.0),
            dim_color,
            lit_color,
            marker_color,
            accent_color,
            outline_color,
            is_blank,
            line_start_sec,
            next_line_sec,
        }
    }
}

impl<'a, Message> Widget<Message, iced::Theme, iced::Renderer> for KaraokeLyricLine<'a, Message> {
    fn children(&self) -> Vec<Tree> {
        self.words.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.words);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let max_w = limits.max().width.max(40.0);
        // CONSTANT top_pad (independent of `focus`!) guarantees 0.0px layout height shift on line change:
        // ZERO down-then-up jump and ZERO scroll-target oscillation/jitter!
        let top_pad = self.headroom;

        if self.is_blank || self.words.is_empty() {
            return layout::Node::new(Size::new(max_w, (self.font_size * 1.6).max(24.0)));
        }

        let word_gap = (self.font_size * 0.23).max(3.5);
        let unlim = layout::Limits::new(Size::ZERO, Size::new(max_w, f32::INFINITY));

        let mut raw_nodes = Vec::with_capacity(self.words.len());
        let mut total_single_w = 0.0_f32;
        for (i, (word, child_tree)) in self
            .words
            .iter_mut()
            .zip(tree.children.iter_mut())
            .enumerate()
        {
            let node = word.as_widget_mut().layout(child_tree, renderer, &unlim);
            let sz = node.size();
            let gap = if i > 0 && self.has_gap.get(i).copied().unwrap_or(true) {
                word_gap
            } else {
                0.0
            };
            total_single_w += gap + sz.width;
            raw_nodes.push(node);
        }

        // Balanced wrapping prevents lonely orphan last words while keeping row_gap tight and natural!
        let wrap_limit = if total_single_w <= max_w {
            max_w
        } else if total_single_w <= max_w * 1.85 {
            (total_single_w * 0.56).max(max_w * 0.62).min(max_w)
        } else {
            max_w
        };
        let row_gap = (self.font_size * 0.22 + 5.0).max(6.0);

        let mut nodes = Vec::with_capacity(raw_nodes.len());
        let mut cx = 0.0_f32;
        let mut cy = top_pad;
        let mut row_h = 0.0_f32;
        for (i, node) in raw_nodes.into_iter().enumerate() {
            let sz = node.size();
            let gap = if i > 0 && self.has_gap.get(i).copied().unwrap_or(true) {
                word_gap
            } else {
                0.0
            };
            if cx > 0.5 && cx + gap + sz.width > wrap_limit {
                cx = 0.0;
                cy += row_h + row_gap;
                row_h = 0.0;
            } else if cx > 0.5 {
                cx += gap;
            }
            nodes.push(node.move_to(Point::new(cx, cy)));
            cx += sz.width;
            row_h = row_h.max(sz.height);
        }
        let total_h = (cy + row_h + 6.0).max(top_pad + self.font_size * 1.3);
        layout::Node::with_children(Size::new(max_w, total_h), nodes)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        if bounds.intersection(viewport).is_none() {
            return;
        }

        // Empty / instrumental gap line: 3 crisp breathing diamonds lighting up one by one (sekaipop style!)
        if self.is_blank || self.words.is_empty() {
            let mut frame = canvas::Frame::new(renderer, bounds.size());
            let room = (self.next_line_sec - self.line_start_sec).max(0.5);
            let leaving = if self.focus > 0.1 {
                ((self.next_line_sec - self.time_sec) / 0.45).clamp(0.0, 1.0)
            } else {
                1.0
            };
            let spacing = (self.font_size * 0.72).max(12.0);
            let cy = bounds.height * 0.52;
            for k in 0..3 {
                let lit = self.focus > 0.1
                    && self.time_sec >= self.line_start_sec + (k as f32 + 1.0) * room / 4.2;
                let breath = 1.0 + 0.15 * (self.time_sec * 5.0 + k as f32 * 1.1).sin();
                let r = (self.font_size * 0.22 * leaving * breath).max(1.5);
                let cx = 14.0 + k as f32 * spacing;
                let col = if lit {
                    self.marker_color.with_alpha(0.96)
                } else {
                    self.dim_color.with_alpha(0.45)
                };
                draw_diamond(&mut frame, Point::new(cx, cy), r, 0.0, col, self.outline_color.with_alpha(0.55));
            }
            renderer.with_transformation(Transformation::translate(bounds.x, bounds.y), |r| {
                r.draw_geometry(frame.into_geometry());
            });
            return;
        }

        let word_bounds: Vec<Rectangle> = layout.children().map(|c| c.bounds()).collect();
        let dim_style = renderer::Style {
            text_color: to_iced(self.dim_color),
        };
        let lit_style = renderer::Style {
            text_color: to_iced(self.lit_color),
        };

        // 1. Draw each word in exact 1:1 pixel coordinates (ZERO truncation, ZERO split-clip bugs!):
        //    - Sekaipop pre-line staggered word wave (`0 < d < 0.95`)
        //    - Snappy landing dip on marker strike
        //    - Pixel-accurate left-to-right color sweep across `wb.width * sung`
        let n_words = self.words.len().max(1);
        for (i, ((word, child_tree), child_layout)) in self
            .words
            .iter()
            .zip(tree.children.iter())
            .zip(layout.children())
            .enumerate()
        {
            let span = self.spans.get(i).copied().unwrap_or(WordSpan {
                from_sec: 0.0,
                to_sec: 1.0,
                is_adlib: false,
            });
            let sung = word_sung(span, self.time_sec);
            let hit = if span.is_adlib {
                0.0
            } else {
                word_hit(span, self.time_sec) * self.focus
            };

            let stagger = 0.13_f32;
            let lift = if self.cursor_dist > -0.01 && self.cursor_dist < 0.95 {
                let wave = ((1.0 - self.cursor_dist) * (1.0 + stagger * (n_words - 1) as f32)
                    - i as f32 * stagger)
                    .clamp(0.0, 1.0);
                (std::f32::consts::PI * wave).sin()
            } else {
                0.0
            };

            let wb = child_layout.bounds();
            let ad_lift = if span.is_adlib { -self.font_size * 0.08 } else { 0.0 };
            let dy = -self.font_size * 0.18 * lift + 2.2 * hit + ad_lift;
            let base_style = if span.is_adlib {
                renderer::Style {
                    text_color: to_iced(self.dim_color.with_alpha(self.dim_color.a * 0.72)),
                }
            } else {
                dim_style
            };

            if dy.abs() > 0.05 {
                renderer.with_transformation(Transformation::translate(0.0, dy), |r| {
                    word.as_widget().draw(
                        child_tree,
                        r,
                        theme,
                        &base_style,
                        child_layout,
                        cursor,
                        viewport,
                    );
                });
            } else {
                word.as_widget().draw(
                    child_tree,
                    renderer,
                    theme,
                    &base_style,
                    child_layout,
                    cursor,
                    viewport,
                );
            }

            if sung > 0.005 && self.focus > 0.04 {
                let lit_rect = Rectangle {
                    x: wb.x - 1.0,
                    y: wb.y - 8.0,
                    width: wb.width * sung + 1.5,
                    height: wb.height + 18.0,
                };
                if let Some(clipped) = lit_rect.intersection(viewport) {
                    let word_lit_style = if span.is_adlib {
                        renderer::Style {
                            text_color: to_iced(self.accent_color.with_alpha(0.92)),
                        }
                    } else {
                        lit_style
                    };
                    renderer.with_layer(clipped, |r| {
                        if dy.abs() > 0.05 {
                            r.with_transformation(Transformation::translate(0.0, dy), |sub| {
                                word.as_widget().draw(
                                    child_tree,
                                    sub,
                                    theme,
                                    &word_lit_style,
                                    child_layout,
                                    cursor,
                                    viewport,
                                );
                            });
                        } else {
                            word.as_widget().draw(
                                child_tree,
                                r,
                                theme,
                                &word_lit_style,
                                child_layout,
                                cursor,
                                viewport,
                            );
                        }
                    });
                }
            }
        }

        // 2. Draw crisp sekaipop `DiamondDot` hopping energetically word-to-word + 6-diamond `Burst`!
        let marker_alpha = (self.focus * self.focus).clamp(0.0, 1.0);
        if marker_alpha > 0.03
            && let Some((from_i, to_i, hop_p, arch)) = hop_state(&self.spans, self.time_sec)
            && let (Some(wa), Some(wb)) = (word_bounds.get(from_i), word_bounds.get(to_i))
        {
            let mut frame = canvas::Frame::new(renderer, bounds.size());

            let ax = wa.center_x() - bounds.x;
            let ay = wa.y - bounds.y;
            let bx = wb.center_x() - bounds.x;
            let by = wb.y - bounds.y;
            let top_pad = self.headroom;

            // Lively linear X leap + energetic parabolic arch + 180-degree spin (exact sekaipop!)
            let mx = ax + (bx - ax) * hop_p;
            let base_y = ay + (by - ay) * hop_p;
            let r_base = (self.font_size * 0.20).clamp(3.4, 5.2);
            let hop_h = (top_pad - r_base * 2.1 - 4.0).clamp(6.0, 14.0);
            let my = (base_y - (r_base * 1.35).max(5.0) - arch * hop_h).max(r_base * 1.5 + 1.5);

            let scale = 1.0 + 0.28 * arch;
            let r = r_base * scale;

            // Crisp rotating DiamondDot ONLY (zero boxy/muddy background disc!)
            draw_diamond(
                &mut frame,
                Point::new(mx, my),
                r,
                std::f32::consts::PI * hop_p,
                self.marker_color.with_alpha(0.99 * marker_alpha),
                self.outline_color.with_alpha(0.75 * marker_alpha),
            );
            frame.fill(
                &Path::circle(Point::new(mx, my), r * 0.28),
                Color::from_rgba(1.0, 1.0, 1.0, 0.92 * marker_alpha),
            );

            // Sekaipop 6-diamond `Burst` flying off the struck word!
            if let Some(&cur_span) = self.spans.get(from_i) {
                let hit = word_hit(cur_span, self.time_sec);
                if hit > 0.02 {
                    let p = 1.0 - hit;
                    let ease_out = 1.0 - (1.0 - p) * (1.0 - p);
                    let max_r = (self.font_size * 0.85).min(top_pad * 0.88).max(11.0);
                    let spread = ease_out * max_r + r_base * 0.6;
                    let mini_r = (r_base * 0.60 * (1.0 - p * 0.72)).max(1.2);
                    let spark_a = hit * 0.92 * marker_alpha;
                    let burst_angles = [-2.72_f32, -2.24, -1.78, -1.36, -0.90, -0.42];
                    let burst_cols = [
                        self.marker_color,
                        self.accent_color,
                        Rgba::rgb(1.0, 1.0, 1.0),
                    ];
                    for (bi, &angle) in burst_angles.iter().enumerate() {
                        let sx = ax + angle.cos() * spread;
                        let sy = (ay - 4.0 + angle.sin() * spread).max(mini_r + 1.5);
                        let col = burst_cols[bi % burst_cols.len()].with_alpha(spark_a);
                        draw_diamond(
                            &mut frame,
                            Point::new(sx, sy),
                            mini_r,
                            p * 2.4 + bi as f32 * 0.6,
                            col,
                            self.outline_color.with_alpha(0.35 * spark_a),
                        );
                    }
                }
            }

            renderer.with_transformation(Transformation::translate(bounds.x, bounds.y), |r| {
                r.draw_geometry(frame.into_geometry());
            });
        }
    }
}

fn draw_diamond(
    frame: &mut canvas::Frame,
    center: Point,
    radius: f32,
    rotation: f32,
    fill: Rgba,
    stroke: Rgba,
) {
    frame.with_save(|f| {
        f.translate(Vector::new(center.x, center.y));
        f.rotate(rotation);
        let d = radius;
        let path = Path::new(|b| {
            b.move_to(Point::new(0.0, -d));
            b.line_to(Point::new(d * 0.88, 0.0));
            b.line_to(Point::new(0.0, d));
            b.line_to(Point::new(-d * 0.88, 0.0));
            b.close();
        });
        f.fill(&path, to_iced(fill));
        if stroke.a > 0.05 {
            f.stroke(
                &path,
                Stroke {
                    style: canvas::Style::Solid(to_iced(stroke)),
                    width: 1.15,
                    line_join: LineJoin::Round,
                    ..Stroke::default()
                },
            );
        }
    });
}

#[allow(clippy::too_many_arguments)]
pub fn karaoke_lyric_line<'a, Message: 'a>(
    line: &lumify_core::SyncedLyricLine,
    next_line_sec: f32,
    rate: f32,
    time_sec: f32,
    focus: f32,
    cursor_dist: f32,
    font_size: f32,
    font: Font,
    headroom: f32,
    dim_color: Rgba,
    lit_color: Rgba,
    marker_color: Rgba,
    accent_color: Rgba,
    outline_color: Rgba,
) -> Element<'a, Message> {
    Element::new(KaraokeLyricLine::new(
        line,
        next_line_sec,
        rate,
        time_sec,
        focus,
        cursor_dist,
        font_size,
        font,
        headroom,
        dim_color,
        lit_color,
        marker_color,
        accent_color,
        outline_color,
    ))
}

// ---------------------------------------------------------------------------
// 8c. Smooth Transform Wrapper (Fullscreen Cover Flight & Bass-Reactive Cover Pulse!)
// ---------------------------------------------------------------------------

pub struct TransformBox<'a, Message> {
    content: Element<'a, Message>,
    offset: Vector,
    scale: f32,
}

impl<'a, Message> TransformBox<'a, Message> {
    pub fn new(content: impl Into<Element<'a, Message>>, offset: Vector, scale: f32) -> Self {
        Self {
            content: content.into(),
            offset,
            scale: scale.clamp(0.4, 1.8),
        }
    }
}

impl<'a, Message> Widget<Message, iced::Theme, iced::Renderer> for TransformBox<'a, Message> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        self.content
            .as_widget()
            .mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let needs_xform = !is_lite_renderer()
            && (self.offset.x.abs() > 0.3
                || self.offset.y.abs() > 0.3
                || (self.scale - 1.0).abs() > 0.002);
        if !needs_xform {
            self.content.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                layout,
                cursor,
                viewport,
            );
            return;
        }
        let b = layout.bounds();
        let cx = b.center_x();
        let cy = b.center_y();
        let xform = Transformation::translate(cx + self.offset.x, cy + self.offset.y)
            * Transformation::scale(self.scale)
            * Transformation::translate(-cx, -cy);
        let expanded_vp = Rectangle {
            x: viewport.x - self.offset.x.abs() - 120.0,
            y: viewport.y - self.offset.y.abs() - 120.0,
            width: viewport.width + self.offset.x.abs() * 2.0 + 240.0,
            height: viewport.height + self.offset.y.abs() * 2.0 + 240.0,
        };
        renderer.with_transformation(xform, |r| {
            self.content.as_widget().draw(
                &tree.children[0],
                r,
                theme,
                style,
                layout,
                cursor,
                &expanded_vp,
            );
        });
    }
}

pub fn transform_box<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
    dx: f32,
    dy: f32,
    scale: f32,
) -> Element<'a, Message> {
    Element::new(TransformBox::new(content, Vector::new(dx, dy), scale))
}

// ---------------------------------------------------------------------------
// 8d. Music-Reactive Living Light Visualizer Bars (Minimalist Bass Pulse!)
// ---------------------------------------------------------------------------

struct AudioSpectrumProgram {
    time: f32,
    energy: f32,
    primary: Rgba,
    tertiary: Rgba,
}

impl<Message> Program<Message> for AudioSpectrumProgram {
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
        let bars = 9usize;
        let gap = 5.0_f32;
        let bar_w = ((bounds.width - gap * (bars - 1) as f32) / bars as f32).clamp(3.0, 6.0);
        let total_w = bars as f32 * bar_w + (bars - 1) as f32 * gap;
        let start_x = (bounds.width - total_w) * 0.5;
        let max_h = (bounds.height - 2.0).max(6.0);
        let e = self.energy.clamp(0.0, 1.2);

        for i in 0..bars {
            let fi = i as f32;
            let center_bias = 1.0 - ((fi - (bars - 1) as f32 * 0.5).abs() / (bars as f32 * 0.55));
            let wave = 0.5 + 0.5 * (self.time * (3.2 + (fi % 3.0) * 1.1) + fi * 0.95).sin();
            let h = (3.5 + max_h * (0.12 + e * 0.88) * (0.35 + 0.65 * wave) * (0.55 + 0.45 * center_bias))
                .clamp(3.5, max_h);
            let x = start_x + fi * (bar_w + gap);
            let y = (bounds.height - h) * 0.5;
            let t_col = fi / (bars - 1) as f32;
            let col = self.primary.lerp(self.tertiary, t_col).with_alpha(0.55 + e * 0.42);
            let pill = Path::rounded_rectangle(Point::new(x, y), Size::new(bar_w, h), (bar_w * 0.5).into());
            frame.fill(&pill, to_iced(col));
        }

        vec![frame.into_geometry()]
    }
}

pub fn audio_spectrum_glow<'a, Message: 'a>(
    time: f32,
    energy: f32,
    primary: Rgba,
    tertiary: Rgba,
) -> Element<'a, Message> {
    Canvas::new(AudioSpectrumProgram {
        time,
        energy,
        primary,
        tertiary,
    })
    .width(Length::Fixed(128.0))
    .height(Length::Fixed(22.0))
    .into()
}

// ---------------------------------------------------------------------------
// 9. True Smooth Momentum Vertical Scroll (ZERO Visible Scrollbars, Silky Inertia!)
// ---------------------------------------------------------------------------

struct SmoothVScrollState {
    offset_y: f32,
    target_y: f32,
    last_tick: Option<Instant>,
}

impl Default for SmoothVScrollState {
    fn default() -> Self {
        Self {
            offset_y: 0.0,
            target_y: 0.0,
            last_tick: None,
        }
    }
}

pub struct SmoothVerticalScroll<'a, Message> {
    content: Element<'a, Message>,
    smooth_enabled: bool,
}

impl<'a, Message> SmoothVerticalScroll<'a, Message> {
    pub fn new(content: impl Into<Element<'a, Message>>, smooth_enabled: bool) -> Self {
        Self {
            content: content.into(),
            smooth_enabled,
        }
    }
}

impl<'a, Message> Widget<Message, iced::Theme, iced::Renderer>
    for SmoothVerticalScroll<'a, Message>
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<SmoothVScrollState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(SmoothVScrollState::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let own_size = limits.max();
        let child_limits = layout::Limits::new(
            Size::new(limits.min().width, 0.0),
            Size::new(own_size.width, f32::INFINITY),
        );
        let child_node =
            self.content
                .as_widget_mut()
                .layout(&mut tree.children[0], renderer, &child_limits);
        layout::Node::with_children(own_size, vec![child_node])
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let visible_bounds = bounds.intersection(viewport).unwrap_or(bounds);
        let child_layout = layout.children().next().unwrap();
        let max_scroll = (child_layout.bounds().height - bounds.height).max(0.0);

        let state = tree.state.downcast_mut::<SmoothVScrollState>();
        state.target_y = state.target_y.clamp(0.0, max_scroll);
        state.offset_y = state.offset_y.clamp(0.0, max_scroll);

        // Pass event to child FIRST so HorizontalWheelRow inside can capture wheel when hovered!
        let shifted_cursor = if cursor.is_over(visible_bounds) {
            cursor
                .position()
                .map(|p| mouse::Cursor::Available(Point::new(p.x, p.y + state.offset_y)))
                .unwrap_or(mouse::Cursor::Unavailable)
        } else {
            mouse::Cursor::Unavailable
        };
        let child_viewport = Rectangle {
            x: visible_bounds.x,
            y: visible_bounds.y + state.offset_y,
            width: visible_bounds.width,
            height: visible_bounds.height,
        };

        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            child_layout,
            shifted_cursor,
            renderer,
            clipboard,
            shell,
            &child_viewport,
        );

        // If child didn't capture the wheel event, apply smooth vertical momentum scroll!
        if !shell.is_event_captured()
            && let Event::Mouse(mouse::Event::WheelScrolled { delta }) = event
            && cursor.is_over(visible_bounds)
            && max_scroll > 1.0
        {
            let step = match delta {
                mouse::ScrollDelta::Lines { y, .. } => -y * 86.0,
                mouse::ScrollDelta::Pixels { y, .. } => -y,
            };
            let next = (state.target_y + step).clamp(0.0, max_scroll);
            if (next - state.target_y).abs() > 0.1 {
                state.target_y = next;
                if !self.smooth_enabled {
                    state.offset_y = next;
                }
                shell.capture_event();
                shell.request_redraw();
            }
        }

        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            let dt = state
                .last_tick
                .map(|prev| (*now - prev).as_secs_f32().clamp(0.001, 0.05))
                .unwrap_or(1.0 / 60.0);
            let diff = state.target_y - state.offset_y;
            if diff.abs() > 0.25 {
                let factor = 1.0 - (-14.0 * dt).exp();
                state.offset_y += diff * factor;
                state.last_tick = Some(*now);
                shell.request_redraw();
            } else {
                state.offset_y = state.target_y;
                state.last_tick = None;
            }
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        let bounds = layout.bounds();
        let visible_bounds = match bounds.intersection(viewport) {
            Some(v) => v,
            None => return mouse::Interaction::default(),
        };
        if !cursor.is_over(visible_bounds) {
            return mouse::Interaction::default();
        }
        let state = tree.state.downcast_ref::<SmoothVScrollState>();
        let shifted_cursor = cursor
            .position()
            .map(|p| mouse::Cursor::Available(Point::new(p.x, p.y + state.offset_y)))
            .unwrap_or(mouse::Cursor::Unavailable);
        let child_viewport = Rectangle {
            x: visible_bounds.x,
            y: visible_bounds.y + state.offset_y,
            width: visible_bounds.width,
            height: visible_bounds.height,
        };
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout.children().next().unwrap(),
            shifted_cursor,
            &child_viewport,
            renderer,
        )
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let Some(visible_bounds) = bounds.intersection(viewport) else {
            return;
        };
        let state = tree.state.downcast_ref::<SmoothVScrollState>();
        let child_layout = layout.children().next().unwrap();
        let shifted_cursor = if cursor.is_over(visible_bounds) {
            cursor
                .position()
                .map(|p| mouse::Cursor::Available(Point::new(p.x, p.y + state.offset_y)))
                .unwrap_or(mouse::Cursor::Unavailable)
        } else {
            mouse::Cursor::Unavailable
        };
        let child_viewport = Rectangle {
            x: visible_bounds.x,
            y: visible_bounds.y + state.offset_y,
            width: visible_bounds.width,
            height: visible_bounds.height,
        };

        renderer.with_layer(visible_bounds, |r| {
            r.with_transformation(Transformation::translate(0.0, -state.offset_y), |r| {
                self.content.as_widget().draw(
                    &tree.children[0],
                    r,
                    theme,
                    style,
                    child_layout,
                    shifted_cursor,
                    &child_viewport,
                );
            });
        });
    }
}

pub fn smooth_vertical_scroll<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
    smooth_enabled: bool,
) -> Element<'a, Message> {
    Element::new(SmoothVerticalScroll::new(content, smooth_enabled))
}

// ---------------------------------------------------------------------------
// 10. Horizontal Left-Click Drag Shelf (NO Wheel Hijack, ZERO Empty Right Space!)
// ---------------------------------------------------------------------------

struct DragScrollState {
    offset_x: f32,
    target_x: f32,
    dragging: bool,
    did_drag: bool,
    press_x: f32,
    start_offset_x: f32,
    last_tick: Option<Instant>,
}

impl Default for DragScrollState {
    fn default() -> Self {
        Self {
            offset_x: 0.0,
            target_x: 0.0,
            dragging: false,
            did_drag: false,
            press_x: 0.0,
            start_offset_x: 0.0,
            last_tick: None,
        }
    }
}

pub struct HorizontalWheelRow<'a, Message> {
    content: Element<'a, Message>,
    height: Length,
    allow_wheel: bool,
}

impl<'a, Message> HorizontalWheelRow<'a, Message> {
    pub fn new(content: impl Into<Element<'a, Message>>) -> Self {
        Self {
            content: content.into(),
            height: Length::Shrink,
            allow_wheel: false,
        }
    }

    pub fn allow_wheel(mut self, allow: bool) -> Self {
        self.allow_wheel = allow;
        self
    }
}

impl<'a, Message> Widget<Message, iced::Theme, iced::Renderer> for HorizontalWheelRow<'a, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<DragScrollState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(DragScrollState::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, self.height)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let child_limits = layout::Limits::new(
            Size::new(0.0, limits.min().height),
            Size::new(f32::INFINITY, limits.max().height),
        );
        let child_node =
            self.content
                .as_widget_mut()
                .layout(&mut tree.children[0], renderer, &child_limits);
        let own_w = limits
            .max()
            .width
            .min(limits.resolve(Length::Fill, self.height, child_node.size()).width);
        let own_h = child_node.size().height;
        layout::Node::with_children(Size::new(own_w, own_h), vec![child_node])
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let Some(clipped) = bounds.intersection(viewport) else {
            return;
        };
        let child_layout = layout.children().next().unwrap();
        // Exact clamp against actual rendered child width — ZERO empty trailing void!
        let max_scroll = (child_layout.bounds().width - bounds.width).max(0.0);
        let state = tree.state.downcast_mut::<DragScrollState>();
        state.target_x = state.target_x.clamp(0.0, max_scroll);
        state.offset_x = state.offset_x.clamp(0.0, max_scroll);

        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(pos) = cursor.position_over(clipped)
                    && max_scroll > 1.0
                {
                    state.dragging = true;
                    state.did_drag = false;
                    state.press_x = pos.x;
                    state.start_offset_x = state.offset_x;
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if state.dragging
                    && let Some(pos) = cursor.position()
                {
                    let delta_x = pos.x - state.press_x;
                    if delta_x.abs() > 6.0 {
                        state.did_drag = true;
                    }
                    if state.did_drag {
                        let next = (state.start_offset_x - delta_x).clamp(0.0, max_scroll);
                        state.target_x = next;
                        state.offset_x = next;
                        shell.capture_event();
                        shell.request_redraw();
                        return;
                    }
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if state.dragging {
                    let was_drag = state.did_drag;
                    state.dragging = false;
                    state.did_drag = false;
                    if was_drag {
                        // Swallow release so dragging a shelf does NOT accidentally click/play a card!
                        shell.capture_event();
                        return;
                    }
                }
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                if self.allow_wheel && cursor.is_over(clipped) && max_scroll > 1.0 {
                    let step = match delta {
                        mouse::ScrollDelta::Lines { x, y } => {
                            if x.abs() > 0.01 { -x * 74.0 } else { -y * 74.0 }
                        }
                        mouse::ScrollDelta::Pixels { x, y } => {
                            if x.abs() > 0.5 { -x } else { -y }
                        }
                    };
                    let next = (state.target_x + step).clamp(0.0, max_scroll);
                    if (next - state.target_x).abs() > 0.1 {
                        state.target_x = next;
                        shell.capture_event();
                        shell.request_redraw();
                    }
                }
            }
            Event::Window(window::Event::RedrawRequested(now)) => {
                let dt = state
                    .last_tick
                    .map(|prev| (*now - prev).as_secs_f32().clamp(0.001, 0.05))
                    .unwrap_or(1.0 / 60.0);
                let diff = state.target_x - state.offset_x;
                if diff.abs() > 0.25 {
                    let factor = 1.0 - (-15.0 * dt).exp();
                    state.offset_x += diff * factor;
                    state.last_tick = Some(*now);
                    shell.request_redraw();
                } else {
                    state.offset_x = state.target_x;
                    state.last_tick = None;
                }
            }
            _ => {}
        }

        let shifted_cursor = if cursor.is_over(clipped) && !state.did_drag {
            cursor
                .position()
                .map(|p| mouse::Cursor::Available(Point::new(p.x + state.offset_x, p.y)))
                .unwrap_or(mouse::Cursor::Unavailable)
        } else {
            mouse::Cursor::Unavailable
        };
        let child_viewport = Rectangle {
            x: clipped.x + state.offset_x,
            y: clipped.y,
            width: clipped.width,
            height: clipped.height,
        };

        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            child_layout,
            shifted_cursor,
            renderer,
            clipboard,
            shell,
            &child_viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        let bounds = layout.bounds();
        let Some(clipped) = bounds.intersection(viewport) else {
            return mouse::Interaction::default();
        };
        if !cursor.is_over(clipped) {
            return mouse::Interaction::default();
        }
        let state = tree.state.downcast_ref::<DragScrollState>();
        if state.did_drag {
            return mouse::Interaction::Grabbing;
        }
        let shifted_cursor = cursor
            .position()
            .map(|p| mouse::Cursor::Available(Point::new(p.x + state.offset_x, p.y)))
            .unwrap_or(mouse::Cursor::Unavailable);
        let child_viewport = Rectangle {
            x: clipped.x + state.offset_x,
            y: clipped.y,
            width: clipped.width,
            height: clipped.height,
        };
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout.children().next().unwrap(),
            shifted_cursor,
            &child_viewport,
            renderer,
        )
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let Some(clipped) = bounds.intersection(viewport) else {
            return;
        };
        let state = tree.state.downcast_ref::<DragScrollState>();
        let child_layout = layout.children().next().unwrap();
        let shifted_cursor = if cursor.is_over(clipped) && !state.did_drag {
            cursor
                .position()
                .map(|p| mouse::Cursor::Available(Point::new(p.x + state.offset_x, p.y)))
                .unwrap_or(mouse::Cursor::Unavailable)
        } else {
            mouse::Cursor::Unavailable
        };
        // CRITICAL: Shift child_viewport by +offset_x so widgets scrolled into view from the right
        // are NEVER culled into an empty void!
        let child_viewport = Rectangle {
            x: clipped.x + state.offset_x,
            y: clipped.y,
            width: clipped.width,
            height: clipped.height,
        };

        // Always clip strictly within parent viewport bounds so shelves NEVER escape upward!
        renderer.with_layer(clipped, |r| {
            r.with_transformation(Transformation::translate(-state.offset_x, 0.0), |r| {
                self.content.as_widget().draw(
                    &tree.children[0],
                    r,
                    theme,
                    style,
                    child_layout,
                    shifted_cursor,
                    &child_viewport,
                );
            });
        });
    }
}

pub fn horizontal_wheel_row<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
) -> HorizontalWheelRow<'a, Message> {
    HorizontalWheelRow::new(content)
}

impl<'a, Message: 'a> From<HorizontalWheelRow<'a, Message>> for Element<'a, Message> {
    fn from(w: HorizontalWheelRow<'a, Message>) -> Self {
        Element::new(w)
    }
}

// ---------------------------------------------------------------------------
// 11. Silky Continuous-Cursor Upward-Gliding Synced Lyrics Viewport (Sekaipop Style!)
// ---------------------------------------------------------------------------

struct LyricsScrollState {
    offset_y: f32,
    target_y: f32,
    last_active_floor: Option<usize>,
    last_child_count: usize,
    manual_until: Option<Instant>,
    last_tick: Option<Instant>,
}

impl Default for LyricsScrollState {
    fn default() -> Self {
        Self {
            offset_y: 0.0,
            target_y: 0.0,
            last_active_floor: None,
            last_child_count: 0,
            manual_until: None,
            last_tick: None,
        }
    }
}

pub struct SmoothLyricsViewport<'a, Message> {
    content: Element<'a, Message>,
    cursor_v: Option<f32>,
}

impl<'a, Message> SmoothLyricsViewport<'a, Message> {
    pub fn new(content: impl Into<Element<'a, Message>>, cursor_v: Option<f32>) -> Self {
        Self {
            content: content.into(),
            cursor_v,
        }
    }
}

impl<'a, Message> Widget<Message, iced::Theme, iced::Renderer>
    for SmoothLyricsViewport<'a, Message>
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<LyricsScrollState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(LyricsScrollState::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let own_size = limits.max();
        let child_limits = layout::Limits::new(
            Size::new(limits.min().width, 0.0),
            Size::new(own_size.width, f32::INFINITY),
        );
        let child_node =
            self.content
                .as_widget_mut()
                .layout(&mut tree.children[0], renderer, &child_limits);
        layout::Node::with_children(own_size, vec![child_node])
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let visible_bounds = bounds.intersection(viewport).unwrap_or(bounds);
        let child_layout = layout.children().next().unwrap();
        let max_scroll = (child_layout.bounds().height - bounds.height).max(0.0);

        let state = tree.state.downcast_mut::<LyricsScrollState>();
        let child_nodes: Vec<Rectangle> = child_layout.children().map(|c| c.bounds()).collect();
        let child_count = child_nodes.len();
        if child_count != state.last_child_count {
            state.last_child_count = child_count;
            state.manual_until = None;
            state.offset_y = 0.0;
            state.target_y = 0.0;
        }

        // Continuous floating-point cursor glide: smoothly interpolates between floor(cursor_v)
        // and ceil(cursor_v) 0.45s BEFORE the next line starts (zero stepping or jumpiness!).
        let manual_active = state
            .manual_until
            .is_some_and(|t| t > Instant::now());
        let cur_floor = self.cursor_v.map(|c| c.max(0.0).floor() as usize);
        if cur_floor != state.last_active_floor || !manual_active {
            if cur_floor != state.last_active_floor {
                state.last_active_floor = cur_floor;
                state.manual_until = None;
            }
            if let Some(c) = self.cursor_v
                && child_count > 0
            {
                let clamped = c.clamp(0.0, (child_count - 1) as f32);
                let i0 = (clamped.floor() as usize).min(child_count - 1);
                let i1 = (clamped.ceil() as usize).min(child_count - 1);
                let frac = (clamped - i0 as f32).clamp(0.0, 1.0);
                let y0 = child_nodes[i0].center_y() - child_layout.bounds().y;
                let y1 = child_nodes[i1].center_y() - child_layout.bounds().y;
                let rel_center_y = y0 + (y1 - y0) * frac;
                let desired = (rel_center_y - bounds.height * 0.40).clamp(0.0, max_scroll);
                if (desired - state.target_y).abs() > 0.35 {
                    state.target_y = desired;
                    shell.request_redraw();
                }
            }
        }

        if let Event::Mouse(mouse::Event::WheelScrolled { delta }) = event
            && cursor.is_over(visible_bounds)
            && max_scroll > 1.0
        {
            let step = match delta {
                mouse::ScrollDelta::Lines { y, .. } => -y * 64.0,
                mouse::ScrollDelta::Pixels { y, .. } => -y,
            };
            state.target_y = (state.target_y + step).clamp(0.0, max_scroll);
            state.manual_until = Some(Instant::now() + std::time::Duration::from_secs(4));
            shell.capture_event();
            shell.request_redraw();
        }

        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            let dt = state
                .last_tick
                .map(|prev| (*now - prev).as_secs_f32().clamp(0.001, 0.05))
                .unwrap_or(1.0 / 60.0);
            let diff = state.target_y - state.offset_y;
            if diff.abs() > 0.25 {
                // Smooth sekaipop-style upward glide (silky exponential ease)
                let factor = 1.0 - (-9.5 * dt).exp();
                state.offset_y += diff * factor;
                state.last_tick = Some(*now);
                shell.request_redraw();
            } else {
                state.offset_y = state.target_y;
                state.last_tick = None;
            }
        }

        let shifted_cursor = if cursor.is_over(visible_bounds) {
            cursor
                .position()
                .map(|p| mouse::Cursor::Available(Point::new(p.x, p.y + state.offset_y)))
                .unwrap_or(mouse::Cursor::Unavailable)
        } else {
            mouse::Cursor::Unavailable
        };
        let child_viewport = Rectangle {
            x: visible_bounds.x,
            y: visible_bounds.y + state.offset_y,
            width: visible_bounds.width,
            height: visible_bounds.height,
        };
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            child_layout,
            shifted_cursor,
            renderer,
            clipboard,
            shell,
            &child_viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        let bounds = layout.bounds();
        let Some(visible_bounds) = bounds.intersection(viewport) else {
            return mouse::Interaction::default();
        };
        if !cursor.is_over(visible_bounds) {
            return mouse::Interaction::default();
        }
        let state = tree.state.downcast_ref::<LyricsScrollState>();
        let shifted_cursor = cursor
            .position()
            .map(|p| mouse::Cursor::Available(Point::new(p.x, p.y + state.offset_y)))
            .unwrap_or(mouse::Cursor::Unavailable);
        let child_viewport = Rectangle {
            x: visible_bounds.x,
            y: visible_bounds.y + state.offset_y,
            width: visible_bounds.width,
            height: visible_bounds.height,
        };
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout.children().next().unwrap(),
            shifted_cursor,
            &child_viewport,
            renderer,
        )
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let Some(visible_bounds) = bounds.intersection(viewport) else {
            return;
        };
        let state = tree.state.downcast_ref::<LyricsScrollState>();
        let child_layout = layout.children().next().unwrap();
        let shifted_cursor = if cursor.is_over(visible_bounds) {
            cursor
                .position()
                .map(|p| mouse::Cursor::Available(Point::new(p.x, p.y + state.offset_y)))
                .unwrap_or(mouse::Cursor::Unavailable)
        } else {
            mouse::Cursor::Unavailable
        };
        let child_viewport = Rectangle {
            x: visible_bounds.x,
            y: visible_bounds.y + state.offset_y,
            width: visible_bounds.width,
            height: visible_bounds.height,
        };
        renderer.with_layer(visible_bounds, |r| {
            r.with_transformation(Transformation::translate(0.0, -state.offset_y), |r| {
                self.content.as_widget().draw(
                    &tree.children[0],
                    r,
                    theme,
                    style,
                    child_layout,
                    shifted_cursor,
                    &child_viewport,
                );
            });
        });
    }
}

pub fn smooth_lyrics_viewport<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
    cursor_v: Option<f32>,
) -> Element<'a, Message> {
    Element::new(SmoothLyricsViewport::new(content, cursor_v))
}
