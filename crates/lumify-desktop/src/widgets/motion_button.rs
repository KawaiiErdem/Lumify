use std::time::Instant;

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self, Quad};
use iced::advanced::widget::tree::{self, Tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, Widget};
use iced::gradient::Linear;
use iced::{
    Background, Border, Color, Element, Event, Gradient, Length, Padding, Radians, Rectangle,
    Shadow, Size, Transformation, Vector, mouse, touch, window,
};
use lumify_theme::{MaterialScheme, Rgba, Spring, SpringConfig};

use crate::style::{is_lite_renderer, to_iced};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ButtonVariant {
    /// Prominent accent pill that morphs shape and swells with glass sheen on click.
    Primary,
    /// Clean tonal / optical glass surface button (expands into translucent curved glass on hover/press).
    Surface { selected: bool },
    /// Subtle minimal icon/nav button (transparent at rest, blooms into glass/tonal capsule on hover/click).
    Ghost { selected: bool },
    /// Full-width track list row: 0% hover scaling, smooth tint + subtle left selection bar.
    Row { selected: bool },
    /// Album / Quick Mix card: ultra-subtle 1.2% lift with gentle specular rim glow.
    Card { selected: bool },
    /// Minimal icon/nav slot used with the sliding nav pill backdrop (transparent when selected).
    Nav { selected: bool },
    /// Color palette swatch button with smooth spring lift.
    Swatch { fill: Rgba, selected: bool },
}

pub struct MotionButton<'a, Message> {
    content: Element<'a, Message>,
    on_press: Option<Message>,
    width: Length,
    height: Length,
    padding: Padding,
    base_radius: f32,
    morph_radius: Option<f32>,
    variant: ButtonVariant,
    scheme: MaterialScheme,
    glass_mix: f32,
    prism_border: bool,
    animation_intensity: f32,
}

impl<'a, Message> MotionButton<'a, Message> {
    pub fn new(
        content: impl Into<Element<'a, Message>>,
        scheme: MaterialScheme,
        glass_mix: f32,
    ) -> Self {
        Self {
            content: content.into(),
            on_press: None,
            width: Length::Shrink,
            height: Length::Shrink,
            padding: Padding::from([10, 18]),
            base_radius: 999.0,
            morph_radius: None,
            variant: ButtonVariant::Surface { selected: false },
            scheme,
            glass_mix,
            prism_border: false,
            animation_intensity: 1.2,
        }
    }

    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn on_press(mut self, msg: Message) -> Self {
        self.on_press = Some(msg);
        self
    }

    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    pub fn height(mut self, height: impl Into<Length>) -> Self {
        self.height = height.into();
        self
    }

    pub fn padding(mut self, padding: impl Into<Padding>) -> Self {
        self.padding = padding.into();
        self
    }

    pub fn radius(mut self, base: f32) -> Self {
        self.base_radius = base;
        self
    }

    pub fn morph_to(mut self, target_radius: f32) -> Self {
        self.morph_radius = Some(target_radius);
        self
    }

    pub fn prism(mut self, enabled: bool) -> Self {
        self.prism_border = enabled;
        self
    }

    pub fn intensity(mut self, intensity: f32) -> Self {
        self.animation_intensity = intensity;
        self
    }
}

pub fn motion_button<'a, Message>(
    content: impl Into<Element<'a, Message>>,
    scheme: MaterialScheme,
    glass_mix: f32,
) -> MotionButton<'a, Message> {
    MotionButton::new(content, scheme, glass_mix)
}

struct MotionState {
    hover: Spring,
    press: Spring,
    glass_bloom: Spring,
    is_pressed: bool,
    is_hovered: bool,
    cursor_uv: [f32; 2],
    last_tick: Option<Instant>,
}

impl Default for MotionState {
    fn default() -> Self {
        Self {
            hover: Spring::new(0.0, SpringConfig::FLUID),
            press: Spring::new(0.0, SpringConfig::BOUNCY),
            glass_bloom: Spring::new(0.0, SpringConfig::BOUNCY),
            is_pressed: false,
            is_hovered: false,
            cursor_uv: [0.3, 0.2],
            last_tick: None,
        }
    }
}

impl MotionState {
    fn is_animating(&self) -> bool {
        !self.hover.is_settled() || !self.press.is_settled() || !self.glass_bloom.is_settled()
    }
}

impl<'a, Message> Widget<Message, iced::Theme, iced::Renderer> for MotionButton<'a, Message>
where
    Message: Clone + 'a,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<MotionState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(MotionState::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        Size {
            width: self.width,
            height: self.height,
        }
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::padded(limits, self.width, self.height, self.padding, |limits| {
            self.content
                .as_widget_mut()
                .layout(&mut tree.children[0], renderer, limits)
        })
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
            layout.children().next().unwrap(),
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );

        let bounds = layout.bounds();
        let state = tree.state.downcast_mut::<MotionState>();

        let over = cursor.is_over(bounds) && self.on_press.is_some();
        if over != state.is_hovered {
            state.is_hovered = over;
            state.hover.set_target(if over { 1.0 } else { 0.0 });
            shell.request_redraw();
        }

        if let Some(pos) = cursor.position_in(bounds) {
            state.cursor_uv = [
                (pos.x / bounds.width.max(1.0)).clamp(0.0, 1.0),
                (pos.y / bounds.height.max(1.0)).clamp(0.0, 1.0),
            ];
        }

        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerPressed { .. }) => {
                if over {
                    state.is_pressed = true;
                    state.press.set_target(1.0);
                    state.press.impulse(6.0);
                    state.glass_bloom.set_target(1.0);
                    state.glass_bloom.impulse(11.0);
                    shell.capture_event();
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerLifted { .. }) => {
                if state.is_pressed {
                    state.is_pressed = false;
                    state.press.set_target(0.0);
                    state.glass_bloom.set_target(0.0);
                    if over && let Some(msg) = &self.on_press {
                        // Bounce outward with liquid-glass swell on click release
                        state.glass_bloom.impulse(9.5);
                        shell.publish(msg.clone());
                    }
                    shell.capture_event();
                    shell.request_redraw();
                }
            }
            Event::Touch(touch::Event::FingerLost { .. }) => {
                state.is_pressed = false;
                state.press.set_target(0.0);
                state.glass_bloom.set_target(0.0);
            }
            Event::Window(window::Event::RedrawRequested(now)) => {
                let dt = state
                    .last_tick
                    .map(|prev| (*now - prev).as_secs_f32().clamp(0.001, 0.05))
                    .unwrap_or(1.0 / 60.0);
                state.last_tick = Some(*now);

                if state.is_animating() {
                    state.hover.step(dt, self.animation_intensity);
                    state.press.step(dt, self.animation_intensity);
                    state.glass_bloom.step(dt, self.animation_intensity);
                    if state.is_animating() {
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
        _tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        if self.on_press.is_some() && cursor.is_over(layout.bounds()) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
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
        let content_layout = layout.children().next().unwrap();
        let state = tree.state.downcast_ref::<MotionState>();

        let h = state.hover.value.clamp(0.0, 1.35);
        let p = state.press.value.clamp(-0.25, 1.35);
        let bloom = state.glass_bloom.value.clamp(0.0, 1.5);
        let lite = is_lite_renderer();
        let g = if lite {
            0.0
        } else {
            self.glass_mix.clamp(0.0, 1.0)
        };

        // Refined spring scaling per variant: lively & tactile on pills/buttons, rock-steady on rows.
        let is_light = self.scheme.background.r > 0.55;
        let (hover_scale, press_scale) = if lite {
            (0.0, 0.0)
        } else {
            match self.variant {
                ButtonVariant::Row { .. } => (0.0, -p * 0.003),
                ButtonVariant::Nav { .. } => (h * 0.032, -p * 0.036 + bloom * 0.016),
                ButtonVariant::Card { .. } => (h * 0.014, -p * 0.012 + bloom * 0.008),
                ButtonVariant::Ghost { .. } => (
                    h * 0.068,
                    if g > 0.35 {
                        p * 0.045 + bloom * 0.035
                    } else {
                        -p * 0.062 + bloom * 0.032
                    },
                ),
                _ => (
                    h * 0.040,
                    if g > 0.35 {
                        p * 0.042 + bloom * 0.030
                    } else {
                        -p * 0.042 + bloom * 0.024
                    },
                ),
            }
        };
        let scale = (1.0 + hover_scale + press_scale).clamp(0.92, 1.095);

        // Dynamic corner-radius shape morphing (rows keep steady radius)
        let max_r = bounds.height.min(bounds.width) * 0.5;
        let r0 = self.base_radius.min(max_r);
        let radius = if matches!(self.variant, ButtonVariant::Row { .. }) {
            r0
        } else {
            let r_target = self
                .morph_radius
                .unwrap_or_else(|| if r0 > 24.0 { 13.0_f32.min(max_r) } else { max_r })
                .min(max_r);
            let morph_t = (h * 0.45 + p * 0.55).clamp(0.0, 1.0);
            r0 + (r_target - r0) * morph_t
        };

        // Effective optical glass intensity
        let glass_fx = (g * (0.65 + h * 0.35) + bloom * g * 0.55).clamp(0.0, 1.0);

        let (base_fill, text_col, base_border, border_w, shadow_alpha) = match self.variant {
            ButtonVariant::Primary => {
                let c = self
                    .scheme
                    .primary
                    .lerp(Rgba::rgb(1.0, 1.0, 1.0), (h * 0.12 + bloom * 0.14).clamp(0.0, 0.30));
                let alpha = (1.0 - glass_fx * 0.32).clamp(0.62, 1.0);
                let txt = if glass_fx > 0.55 {
                    self.scheme.on_surface
                } else {
                    self.scheme.on_primary
                };
                let rim = Rgba::new(1.0, 1.0, 1.0, 0.22 + glass_fx * 0.58 + h * 0.14);
                (c.with_alpha(alpha), txt, rim, 1.0 + glass_fx * 0.6, 0.20 + h * 0.12)
            }
            ButtonVariant::Surface { selected } => {
                let rest = if selected {
                    self.scheme.primary_container.with_alpha(0.94 - g * 0.34)
                } else {
                    self.scheme
                        .surface_container_high
                        .with_alpha(0.76 - g * 0.38)
                };
                let active_tint = if selected {
                    self.scheme.primary_container.lerp(self.scheme.primary, 0.22)
                } else if is_light {
                    // Clearly visible tonal primary tint on hover in Light Mode (never invisible white-on-white!)
                    self.scheme
                        .surface_container_highest
                        .lerp(self.scheme.primary_container, 0.52)
                } else {
                    self.scheme
                        .surface_container_highest
                        .lerp(Rgba::rgb(1.0, 1.0, 1.0), 0.14 + 0.10 * g)
                };
                let fill = rest.lerp(
                    active_tint.with_alpha((0.90 - g * 0.30 + bloom * 0.10).clamp(0.26, 0.96)),
                    (h * 0.78 + bloom * 0.32).clamp(0.0, 1.0),
                );
                let txt = if selected {
                    self.scheme.on_primary_container
                } else {
                    self.scheme.on_surface
                };
                let rim_alpha = if selected {
                    0.82 + glass_fx * 0.16
                } else if is_light {
                    0.18 + h * 0.42 + glass_fx * 0.18
                } else {
                    0.14 + h * 0.26 + glass_fx * 0.28
                };
                let rim = if selected {
                    self.scheme
                        .primary
                        .lerp(Rgba::rgb(1.0, 1.0, 1.0), glass_fx * 0.30)
                        .with_alpha(rim_alpha.clamp(0.0, 0.96))
                } else if is_light {
                    self.scheme
                        .outline
                        .lerp(self.scheme.primary, h.clamp(0.0, 1.0) * 0.65)
                        .with_alpha(rim_alpha.clamp(0.0, 0.72))
                } else {
                    Rgba::new(1.0, 1.0, 1.0, rim_alpha.clamp(0.0, 0.65))
                };
                let bw = if selected { 1.8 } else { 1.0 + h * 0.35 + glass_fx * 0.25 };
                (fill, txt, rim, bw, 0.08 + h * 0.14 + glass_fx * 0.08)
            }
            ButtonVariant::Ghost { selected } => {
                let alpha = if selected {
                    0.22 + h * 0.32
                } else {
                    (h * 0.54 + bloom * 0.30) * (0.88 - g * 0.28)
                };
                let fill_rgb = if selected {
                    self.scheme.primary_container
                } else if is_light {
                    self.scheme
                        .surface_container_highest
                        .lerp(self.scheme.primary_container, 0.38)
                } else {
                    self.scheme
                        .surface_container_highest
                        .lerp(Rgba::rgb(1.0, 1.0, 1.0), g * 0.24)
                };
                let txt = if selected {
                    self.scheme.primary
                } else {
                    self.scheme
                        .on_surface_variant
                        .lerp(self.scheme.on_surface, h.clamp(0.0, 1.0))
                };
                let rim_a = if selected {
                    h * 0.35 + 0.10 * g
                } else {
                    (h * 0.42 + bloom * 0.42) * (0.20 + g * 0.45)
                };
                let rim_col = if is_light {
                    self.scheme.primary.with_alpha(rim_a.clamp(0.0, 0.65))
                } else {
                    Rgba::new(1.0, 1.0, 1.0, rim_a.clamp(0.0, 0.85))
                };
                (
                    fill_rgb.with_alpha(alpha.clamp(0.0, 0.90)),
                    txt,
                    rim_col,
                    if rim_a > 0.04 { 1.1 } else { 0.0 },
                    (h + bloom) * 0.08 * g,
                )
            }
            ButtonVariant::Row { selected } => {
                let base_a = if selected {
                    0.52 - g * 0.18
                } else {
                    0.0
                };
                let hover_a = (h * 0.55 + p * 0.22) * (0.88 - g * 0.30);
                let fill_rgb = if selected {
                    self.scheme.primary_container
                } else {
                    self.scheme
                        .surface_container_highest
                        .lerp(Rgba::rgb(1.0, 1.0, 1.0), 0.10 * g)
                };
                let txt = if selected {
                    self.scheme.primary
                } else {
                    self.scheme.on_surface
                };
                let rim_a = if selected {
                    0.18 + g * 0.22
                } else {
                    (h * 0.22) * g
                };
                (
                    fill_rgb.with_alpha((base_a + hover_a).clamp(0.0, 0.72)),
                    txt,
                    Rgba::new(1.0, 1.0, 1.0, rim_a.clamp(0.0, 0.45)),
                    if rim_a > 0.04 { 0.9 } else { 0.0 },
                    0.0,
                )
            }
            ButtonVariant::Card { selected } => {
                let rest = if selected {
                    self.scheme.primary_container.with_alpha(0.76 - g * 0.36)
                } else {
                    self.scheme
                        .surface_container_high
                        .with_alpha(0.74 - g * 0.42)
                };
                let hover_rgb = if selected {
                    self.scheme.primary_container
                } else {
                    self.scheme
                        .surface_container_highest
                        .lerp(Rgba::rgb(1.0, 1.0, 1.0), 0.16 * g)
                };
                let fill = rest.lerp(
                    hover_rgb.with_alpha((0.88 - g * 0.36 + bloom * 0.08).clamp(0.24, 0.94)),
                    (h * 0.70 + bloom * 0.25).clamp(0.0, 1.0),
                );
                let txt = if selected {
                    self.scheme.on_primary_container
                } else {
                    self.scheme.on_surface
                };
                let rim_a = if selected {
                    0.48 + glass_fx * 0.30
                } else {
                    0.12 + h * 0.28 + glass_fx * 0.36
                };
                (
                    fill,
                    txt,
                    Rgba::new(1.0, 1.0, 1.0, rim_a.clamp(0.0, 0.85)),
                    if selected { 1.3 } else { 1.0 },
                    0.06 + h * 0.12 + glass_fx * 0.08,
                )
            }
            ButtonVariant::Nav { selected } => {
                // Active background is rendered by the smooth sliding nav pill backdrop!
                let hover_a = if selected {
                    0.0
                } else {
                    (h * 0.38 + bloom * 0.16) * (0.85 - g * 0.28)
                };
                let fill_rgb = self
                    .scheme
                    .surface_container_highest
                    .lerp(Rgba::rgb(1.0, 1.0, 1.0), g * 0.18);
                let txt = if selected {
                    self.scheme.primary
                } else {
                    self.scheme
                        .on_surface_variant
                        .lerp(self.scheme.on_surface, h.clamp(0.0, 1.0))
                };
                let rim_a = if selected {
                    0.0
                } else {
                    (h * 0.26) * g
                };
                (
                    fill_rgb.with_alpha(hover_a.clamp(0.0, 0.72)),
                    txt,
                    Rgba::new(1.0, 1.0, 1.0, rim_a),
                    if rim_a > 0.03 { 1.0 } else { 0.0 },
                    0.0,
                )
            }
            ButtonVariant::Swatch { fill, selected } => {
                let c = fill.lerp(Rgba::rgb(1.0, 1.0, 1.0), (h * 0.16).clamp(0.0, 0.25));
                let rim = if selected {
                    self.scheme.on_surface
                } else {
                    Rgba::new(1.0, 1.0, 1.0, 0.24 + h * 0.30)
                };
                (
                    c,
                    Rgba::rgb(0.11, 0.08, 0.10),
                    rim,
                    if selected { 2.4 } else { 1.0 },
                    0.10 + h * 0.12,
                )
            }
        };

        let border_color = if self.prism_border && (glass_fx > 0.15 || h > 0.2) {
            // Optional colorful prism border ONLY when user explicitly enables it in theme settings
            let prism = self.scheme.primary.lerp(self.scheme.tertiary, state.cursor_uv[0]);
            to_iced(prism.with_alpha(base_border.a.max(0.55)))
        } else {
            to_iced(base_border)
        };

        let cx = bounds.center_x();
        let cy = bounds.center_y();
        let xform = if (scale - 1.0).abs() < 0.001 {
            Transformation::IDENTITY
        } else {
            Transformation::translate(cx, cy)
                * Transformation::scale(scale)
                * Transformation::translate(-cx, -cy)
        };

        let draw_inner = |renderer: &mut iced::Renderer| {
            // 1. Main body (directional optical refraction gradient when glass effect is active)
            let bg = if glass_fx > 0.12 && !matches!(self.variant, ButtonVariant::Swatch { .. }) {
                let angle = Radians(
                    2.35 + (state.cursor_uv[0] - 0.5) * 0.85 - (state.cursor_uv[1] - 0.5) * 0.55,
                );
                let top_highlight = base_fill.lerp(
                    Rgba::new(1.0, 1.0, 1.0, (base_fill.a + 0.24 * glass_fx).clamp(0.0, 0.95)),
                    (0.32 + bloom * 0.22) * glass_fx,
                );
                let bottom_rim = base_fill.lerp(
                    Rgba::new(1.0, 1.0, 1.0, (base_fill.a + 0.12 * glass_fx).clamp(0.0, 0.92)),
                    0.14 * glass_fx,
                );
                Background::Gradient(Gradient::Linear(
                    Linear::new(angle)
                        .add_stop(0.0, to_iced(top_highlight))
                        .add_stop(0.52, to_iced(base_fill))
                        .add_stop(1.0, to_iced(bottom_rim)),
                ))
            } else {
                Background::Color(to_iced(base_fill))
            };

            if base_fill.a > 0.004 || border_w > 0.01 {
                renderer.fill_quad(
                    Quad {
                        bounds,
                        border: Border {
                            color: border_color,
                            width: border_w,
                            radius: radius.into(),
                        },
                        shadow: if !lite && shadow_alpha > 0.01 {
                            Shadow {
                                color: Color::from_rgba(0.0, 0.0, 0.0, shadow_alpha.clamp(0.0, 0.42)),
                                offset: Vector::new(0.0, 3.0 + h * 3.0 + bloom * 2.0),
                                blur_radius: 10.0 + h * 8.0 + bloom * 8.0,
                            }
                        } else {
                            Shadow::default()
                        },
                        snap: false,
                    },
                    bg,
                );
            }

            // 2. Curved Apple Liquid Glass top specular reflection — strictly inset & radius-clamped
            // so circular/pill buttons NEVER sprout protruding corner ears.
            let lens_sheen = (glass_fx * (0.52 + h * 0.30 + bloom * 0.40)).clamp(0.0, 1.0);
            if !lite
                && lens_sheen > 0.06
                && bounds.height >= 24.0
                && bounds.width >= 24.0
                && base_fill.a > 0.05
                && !matches!(self.variant, ButtonVariant::Row { .. } | ButtonVariant::Nav { .. })
            {
                let v_inset = 2.5;
                let h_inset = (radius * 0.34).clamp(3.0, bounds.width * 0.24);
                let sheen_w = (bounds.width - h_inset * 2.0).max(4.0);
                let sheen_h = ((bounds.height - v_inset * 2.0) * 0.38).clamp(3.0, 18.0);
                let sheen_r = (radius - v_inset)
                    .min(sheen_h * 0.5)
                    .min(sheen_w * 0.5)
                    .max(1.0);
                let sheen_bounds = Rectangle {
                    x: bounds.x + h_inset,
                    y: bounds.y + v_inset,
                    width: sheen_w,
                    height: sheen_h,
                };
                let sheen_grad = Gradient::Linear(
                    Linear::new(Radians(std::f32::consts::PI))
                        .add_stop(0.0, Color::from_rgba(1.0, 1.0, 1.0, 0.22 * lens_sheen))
                        .add_stop(1.0, Color::from_rgba(1.0, 1.0, 1.0, 0.0)),
                );
                renderer.fill_quad(
                    Quad {
                        bounds: sheen_bounds,
                        border: Border {
                            color: Color::TRANSPARENT,
                            width: 0.0,
                            radius: sheen_r.into(),
                        },
                        shadow: Shadow::default(),
                        snap: false,
                    },
                    Background::Gradient(sheen_grad),
                );
            }

            // 3. Child content
            self.content.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                &renderer::Style {
                    text_color: to_iced(text_col),
                },
                content_layout,
                cursor,
                viewport,
            );
        };

        if xform == Transformation::IDENTITY {
            draw_inner(renderer);
        } else {
            renderer.with_transformation(xform, draw_inner);
        }
    }
}

impl<'a, Message> From<MotionButton<'a, Message>> for Element<'a, Message>
where
    Message: Clone + 'a,
{
    fn from(btn: MotionButton<'a, Message>) -> Self {
        Element::new(btn)
    }
}
