use std::ops::RangeInclusive;
use std::time::Instant;

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self, Quad};
use iced::advanced::widget::tree::{self, Tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, Widget};
use iced::gradient::Linear;
use iced::{
    Background, Border, Color, Element, Event, Gradient, Length, Radians, Rectangle, Shadow, Size,
    Vector, mouse, touch, window,
};
use lumify_theme::{MaterialScheme, Rgba, Spring, SpringConfig};

use crate::style::{is_lite_renderer, to_iced};

/// Samsung One UI / Apple Music inspired expanding capsule slider.
/// Thin sleek pill at rest (4.5px, no clunky knob); smoothly expands vertically on hover (12px)
/// and swells to a lush 16px tactile capsule while dragging.
pub struct ExpandingSlider<'a, Message> {
    range: RangeInclusive<f32>,
    value: f32,
    on_change: Box<dyn Fn(f32) -> Message + 'a>,
    width: Length,
    idle_thickness: f32,
    hover_thickness: f32,
    drag_thickness: f32,
    scheme: MaterialScheme,
    glass_mix: f32,
    animation_intensity: f32,
}

impl<'a, Message> ExpandingSlider<'a, Message> {
    pub fn new(
        range: RangeInclusive<f32>,
        value: f32,
        on_change: impl Fn(f32) -> Message + 'a,
        scheme: MaterialScheme,
        glass_mix: f32,
    ) -> Self {
        Self {
            range,
            value,
            on_change: Box::new(on_change),
            width: Length::Fill,
            idle_thickness: 5.0,
            hover_thickness: 12.5,
            drag_thickness: 16.5,
            scheme,
            glass_mix,
            animation_intensity: 1.2,
        }
    }

    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    pub fn thicknesses(mut self, idle: f32, hover: f32, drag: f32) -> Self {
        self.idle_thickness = idle;
        self.hover_thickness = hover;
        self.drag_thickness = drag;
        self
    }

    pub fn intensity(mut self, intensity: f32) -> Self {
        self.animation_intensity = intensity;
        self
    }

    fn normalized(&self) -> f32 {
        let start = *self.range.start();
        let end = *self.range.end();
        if (end - start).abs() < 1e-6 {
            0.0
        } else {
            ((self.value - start) / (end - start)).clamp(0.0, 1.0)
        }
    }

    fn value_at(&self, bounds: Rectangle, cursor_x: f32) -> f32 {
        let ratio = ((cursor_x - bounds.x) / bounds.width.max(1.0)).clamp(0.0, 1.0);
        let start = *self.range.start();
        let end = *self.range.end();
        start + (end - start) * ratio
    }
}

pub fn expanding_slider<'a, Message>(
    range: RangeInclusive<f32>,
    value: f32,
    on_change: impl Fn(f32) -> Message + 'a,
    scheme: MaterialScheme,
    glass_mix: f32,
) -> ExpandingSlider<'a, Message> {
    ExpandingSlider::new(range, value, on_change, scheme, glass_mix)
}

struct SliderState {
    expand: Spring,
    is_hovered: bool,
    is_dragging: bool,
    last_tick: Option<Instant>,
}

impl Default for SliderState {
    fn default() -> Self {
        Self {
            expand: Spring::new(0.0, SpringConfig::BOUNCY),
            is_hovered: false,
            is_dragging: false,
            last_tick: None,
        }
    }
}

impl<'a, Message> Widget<Message, iced::Theme, iced::Renderer> for ExpandingSlider<'a, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<SliderState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(SliderState::default())
    }

    fn size(&self) -> Size<Length> {
        Size {
            width: self.width,
            height: Length::Fixed(24.0),
        }
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::atomic(limits, self.width, Length::Fixed(24.0))
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &iced::Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let state = tree.state.downcast_mut::<SliderState>();
        let over = cursor.is_over(bounds);

        if over != state.is_hovered {
            state.is_hovered = over;
            let target = if state.is_dragging {
                1.0
            } else if over {
                0.62
            } else {
                0.0
            };
            state.expand.set_target(target);
            shell.request_redraw();
        }

        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerPressed { .. }) => {
                if let Some(pos) = cursor.position_over(bounds) {
                    state.is_dragging = true;
                    state.expand.set_target(1.0);
                    state.expand.impulse(6.5);
                    let next_val = self.value_at(bounds, pos.x);
                    shell.publish((self.on_change)(next_val));
                    shell.capture_event();
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { .. })
            | Event::Touch(touch::Event::FingerMoved { .. }) => {
                if state.is_dragging
                    && let Some(pos) = cursor.position()
                {
                    let next_val = self.value_at(bounds, pos.x);
                    shell.publish((self.on_change)(next_val));
                    shell.capture_event();
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerLifted { .. })
            | Event::Touch(touch::Event::FingerLost { .. }) => {
                if state.is_dragging {
                    state.is_dragging = false;
                    state.expand.set_target(if over { 0.62 } else { 0.0 });
                    shell.capture_event();
                    shell.request_redraw();
                }
            }
            Event::Window(window::Event::RedrawRequested(now)) => {
                let dt = state
                    .last_tick
                    .map(|prev| (*now - prev).as_secs_f32().clamp(0.001, 0.05))
                    .unwrap_or(1.0 / 60.0);
                state.last_tick = Some(*now);

                if !state.expand.is_settled() {
                    state.expand.step(dt, self.animation_intensity);
                    if !state.expand.is_settled() {
                        shell.request_redraw();
                    } else {
                        state.last_tick = None;
                    }
                } else {
                    state.last_tick = None;
                }
            }
            _ => {}
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        let state = tree.state.downcast_ref::<SliderState>();
        if state.is_dragging {
            mouse::Interaction::Grabbing
        } else if cursor.is_over(layout.bounds()) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        _theme: &iced::Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let state = tree.state.downcast_ref::<SliderState>();

        let e = state.expand.value.clamp(-0.1, 1.35);
        let thickness = if e <= 0.62 {
            let t = (e / 0.62).clamp(0.0, 1.0);
            self.idle_thickness + (self.hover_thickness - self.idle_thickness) * t
        } else {
            let t = ((e - 0.62) / 0.38).clamp(0.0, 1.6);
            self.hover_thickness + (self.drag_thickness - self.hover_thickness) * t
        }
        .clamp(3.0, 22.0);

        let track_y = bounds.center_y() - thickness * 0.5;
        let track_bounds = Rectangle {
            x: bounds.x,
            y: track_y,
            width: bounds.width,
            height: thickness,
        };
        let radius = thickness * 0.5;
        let lite = is_lite_renderer();
        let g = if lite {
            0.0
        } else {
            self.glass_mix.clamp(0.0, 1.0)
        };

        // 1. Background capsule track
        let rail_bg = self
            .scheme
            .surface_container_highest
            .lerp(Rgba::rgb(1.0, 1.0, 1.0), 0.14 * g)
            .with_alpha(0.55 - g * 0.20 + e.clamp(0.0, 1.0) * 0.16);
        let rail_border = Rgba::new(1.0, 1.0, 1.0, (0.08 + g * 0.22) * e.clamp(0.2, 1.0));

        renderer.fill_quad(
            Quad {
                bounds: track_bounds,
                border: Border {
                    color: to_iced(rail_border),
                    width: if g > 0.2 { 1.0 } else { 0.0 },
                    radius: radius.into(),
                },
                shadow: Shadow::default(),
                snap: false,
            },
            Background::Color(to_iced(rail_bg)),
        );

        // 2. Filled active capsule
        let ratio = self.normalized();
        if ratio > 0.002 {
            let fill_w = (bounds.width * ratio).max(thickness).min(bounds.width);
            let fill_bounds = Rectangle {
                x: bounds.x,
                y: track_y,
                width: fill_w,
                height: thickness,
            };

            let fill_bright = self
                .scheme
                .primary
                .lerp(Rgba::rgb(1.0, 1.0, 1.0), (e * 0.16).clamp(0.0, 0.24));

            let fill_bg = if e > 0.18 || g > 0.25 {
                let top_c = fill_bright.lerp(Rgba::rgb(1.0, 1.0, 1.0), 0.22 * g + 0.08);
                Background::Gradient(Gradient::Linear(
                    Linear::new(Radians(std::f32::consts::PI))
                        .add_stop(0.0, to_iced(top_c))
                        .add_stop(1.0, to_iced(self.scheme.primary)),
                ))
            } else {
                Background::Color(to_iced(fill_bright))
            };

            renderer.fill_quad(
                Quad {
                    bounds: fill_bounds,
                    border: Border {
                        color: Color::from_rgba(1.0, 1.0, 1.0, (0.18 + g * 0.35) * e.clamp(0.0, 1.0)),
                        width: if e > 0.15 { 1.0 } else { 0.0 },
                        radius: radius.into(),
                    },
                    shadow: if !lite && e > 0.12 {
                        Shadow {
                            color: to_iced(self.scheme.primary.with_alpha(0.28 * e.clamp(0.0, 1.0))),
                            offset: Vector::new(0.0, 2.0),
                            blur_radius: 10.0 * e.clamp(0.0, 1.0),
                        }
                    } else {
                        Shadow::default()
                    },
                    snap: false,
                },
                fill_bg,
            );

            // Subtle tactile inner edge indicator when expanded (One UI capsule tip)
            if e > 0.25 && fill_w > thickness + 4.0 {
                let pip_h = (thickness * 0.52).max(4.0);
                let pip_bounds = Rectangle {
                    x: bounds.x + fill_w - 6.5,
                    y: bounds.center_y() - pip_h * 0.5,
                    width: 2.5,
                    height: pip_h,
                };
                renderer.fill_quad(
                    Quad {
                        bounds: pip_bounds,
                        border: Border {
                            color: Color::TRANSPARENT,
                            width: 0.0,
                            radius: 99.0.into(),
                        },
                        shadow: Shadow::default(),
                        snap: false,
                    },
                    Background::Color(to_iced(
                        self.scheme
                            .on_primary
                            .with_alpha((0.65 * e).clamp(0.0, 0.85)),
                    )),
                );
            }
        }
    }
}

impl<'a, Message> From<ExpandingSlider<'a, Message>> for Element<'a, Message>
where
    Message: 'a,
{
    fn from(s: ExpandingSlider<'a, Message>) -> Self {
        Element::new(s)
    }
}
