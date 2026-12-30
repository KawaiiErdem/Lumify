use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self, Quad};
use iced::advanced::widget::tree::{self, Tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, Widget};
use iced::gradient::Linear;
use iced::widget::canvas::{self, Canvas, Geometry, LineCap, LineJoin, Path, Program, Stroke};
use iced::{
    Background, Border, Color, Element, Event, Gradient, Length, Point, Radians, Rectangle,
    Renderer, Shadow, Size, Theme, Transformation, Vector, mouse,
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
        let fill = self.scheme.primary_container.with_alpha(0.84 - g * 0.34);
        let pill = Path::rounded_rectangle(
            Point::new(0.0, self.pill_y),
            Size::new(bounds.width, self.pill_h),
            16.0.into(),
        );
        frame.fill(&pill, to_iced(fill));

        let rim_alpha = 0.24 + g * 0.42;
        frame.stroke(
            &pill,
            Stroke {
                style: canvas::Style::Solid(Color::from_rgba(1.0, 1.0, 1.0, rim_alpha)),
                width: 1.1,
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
        // Cute tiny sakura accent dot next to the L
        let dot = Path::circle(Point::new(7.5, -8.0), 2.5);
        frame.fill(&dot, col);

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
// 3. Progressive Top & Bottom Edge Fade/Blur Overlay (Non-blocking!)
// ---------------------------------------------------------------------------

pub struct ScrollEdgeFade {
    top_height: f32,
    bottom_height: f32,
    color: Rgba,
    strength: f32,
}

impl ScrollEdgeFade {
    pub fn new(color: Rgba, top_height: f32, bottom_height: f32, strength: f32) -> Self {
        Self {
            top_height,
            bottom_height,
            color,
            strength: strength.clamp(0.0, 1.0),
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
        let top_a = (0.90 * self.strength).clamp(0.0, 0.96);
        let mid_a = (0.42 * self.strength).clamp(0.0, 0.65);

        if self.top_height > 1.0 && bounds.height > self.top_height * 1.5 {
            let top_bounds = Rectangle {
                x: bounds.x,
                y: bounds.y,
                width: bounds.width,
                height: self.top_height,
            };
            let grad = Gradient::Linear(
                Linear::new(Radians(std::f32::consts::PI))
                    .add_stop(0.0, to_iced(self.color.with_alpha(top_a)))
                    .add_stop(0.45, to_iced(self.color.with_alpha(mid_a)))
                    .add_stop(1.0, to_iced(self.color.with_alpha(0.0))),
            );
            renderer.fill_quad(
                Quad {
                    bounds: top_bounds,
                    border: Border::default(),
                    shadow: Shadow::default(),
                    snap: false,
                },
                Background::Gradient(grad),
            );
        }

        if self.bottom_height > 1.0 && bounds.height > self.bottom_height * 1.5 {
            let bot_bounds = Rectangle {
                x: bounds.x,
                y: bounds.y + bounds.height - self.bottom_height,
                width: bounds.width,
                height: self.bottom_height,
            };
            let grad = Gradient::Linear(
                Linear::new(Radians(std::f32::consts::PI))
                    .add_stop(0.0, to_iced(self.color.with_alpha(0.0)))
                    .add_stop(0.55, to_iced(self.color.with_alpha(mid_a)))
                    .add_stop(1.0, to_iced(self.color.with_alpha(top_a))),
            );
            renderer.fill_quad(
                Quad {
                    bounds: bot_bounds,
                    border: Border::default(),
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
) -> Element<'a, Message> {
    Element::new(ScrollEdgeFade::new(color, top_height, bottom_height, strength))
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

        // Corner screentone halftone dots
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

        // Subtle torn-paper jagged accent strip along top edge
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
// 6. Waterfall ("Şelale") Slide & Offset Wrapper
// ---------------------------------------------------------------------------

pub struct WaterfallItem<'a, Message> {
    content: Element<'a, Message>,
    offset_x: f32,
    width: Length,
}

impl<'a, Message> WaterfallItem<'a, Message> {
    pub fn new(content: impl Into<Element<'a, Message>>, offset_x: f32) -> Self {
        Self {
            content: content.into(),
            offset_x,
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
        if self.offset_x.abs() < 0.5 || is_lite_renderer() {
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
            renderer.with_transformation(Transformation::translate(self.offset_x, 0.0), |r| {
                self.content.as_widget().draw(
                    &tree.children[0],
                    r,
                    theme,
                    style,
                    layout,
                    cursor,
                    viewport,
                );
            });
        }
    }
}

pub fn waterfall_item<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
    offset_x: f32,
) -> Element<'a, Message> {
    Element::new(WaterfallItem::new(content, offset_x))
}

// ---------------------------------------------------------------------------
// 7. Horizontal Wheel-Scrollable Shelf (Mouse Wheel converts smoothly to Left/Right!)
// ---------------------------------------------------------------------------

struct WheelScrollState {
    offset_x: f32,
    target_x: f32,
}

impl Default for WheelScrollState {
    fn default() -> Self {
        Self {
            offset_x: 0.0,
            target_x: 0.0,
        }
    }
}

pub struct HorizontalWheelRow<'a, Message> {
    content: Element<'a, Message>,
    height: Length,
}

impl<'a, Message> HorizontalWheelRow<'a, Message> {
    pub fn new(content: impl Into<Element<'a, Message>>) -> Self {
        Self {
            content: content.into(),
            height: Length::Shrink,
        }
    }

    pub fn height(mut self, h: impl Into<Length>) -> Self {
        self.height = h.into();
        self
    }
}

impl<'a, Message> Widget<Message, iced::Theme, iced::Renderer> for HorizontalWheelRow<'a, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<WheelScrollState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(WheelScrollState::default())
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
        let own_w = limits.max().width.min(limits.resolve(Length::Fill, self.height, child_node.size()).width);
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
        let child_layout = layout.children().next().unwrap();
        let max_scroll = (child_layout.bounds().width - bounds.width).max(0.0);
        let state = tree.state.downcast_mut::<WheelScrollState>();
        state.target_x = state.target_x.clamp(0.0, max_scroll);
        state.offset_x = state.offset_x.clamp(0.0, max_scroll);

        if let Event::Mouse(mouse::Event::WheelScrolled { delta }) = event
            && cursor.is_over(bounds)
            && max_scroll > 1.0
        {
            let step = match delta {
                mouse::ScrollDelta::Lines { x, y } => {
                    if x.abs() > 0.01 {
                        -x * 64.0
                    } else {
                        -y * 64.0
                    }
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

        if let Event::Window(iced::window::Event::RedrawRequested(_)) = event {
            let diff = state.target_x - state.offset_x;
            if diff.abs() > 0.35 {
                state.offset_x += diff * 0.24;
                shell.request_redraw();
            } else {
                state.offset_x = state.target_x;
            }
        }

        let shifted_cursor = if cursor.is_over(bounds) {
            cursor
                .position()
                .map(|p| mouse::Cursor::Available(Point::new(p.x + state.offset_x, p.y)))
                .unwrap_or(mouse::Cursor::Unavailable)
        } else {
            mouse::Cursor::Unavailable
        };

        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            child_layout,
            shifted_cursor,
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
        let bounds = layout.bounds();
        if !cursor.is_over(bounds) {
            return mouse::Interaction::default();
        }
        let state = tree.state.downcast_ref::<WheelScrollState>();
        let shifted_cursor = cursor
            .position()
            .map(|p| mouse::Cursor::Available(Point::new(p.x + state.offset_x, p.y)))
            .unwrap_or(mouse::Cursor::Unavailable);
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout.children().next().unwrap(),
            shifted_cursor,
            viewport,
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
        let state = tree.state.downcast_ref::<WheelScrollState>();
        let child_layout = layout.children().next().unwrap();
        let shifted_cursor = if cursor.is_over(bounds) {
            cursor
                .position()
                .map(|p| mouse::Cursor::Available(Point::new(p.x + state.offset_x, p.y)))
                .unwrap_or(mouse::Cursor::Unavailable)
        } else {
            mouse::Cursor::Unavailable
        };

        renderer.with_layer(bounds, |r| {
            r.with_transformation(Transformation::translate(-state.offset_x, 0.0), |r| {
                self.content.as_widget().draw(
                    &tree.children[0],
                    r,
                    theme,
                    style,
                    child_layout,
                    shifted_cursor,
                    viewport,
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
