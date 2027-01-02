//! Shared Lumify visual primitives for Android (Phone & Tablet) rendered at 60–120 FPS:
//! - Exact Material / Sakura / Liquid Glass / Extra Dark OLED / Manga color mapping
//! - Embedded Fredoka + Outfit + M PLUS Rounded 1c fonts (full Turkish & Japanese/Korean glyphs)
//! - Spring-animated morphing buttons & One UI expanding seek bar
//! - Progressive blurred lower-edge album cover & 3-band audio-reactive ambient glow
//! - Smooth karaoke lyrics with bouncing word indicator & consistent `(ad-lib)` styling
//! - Frosted blur-morph transition veil for Now Playing, Fullscreen Lyrics & Rotation

use std::sync::Arc;

use egui::{
    Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Pos2, Rect,
    Response, Sense, Shape, Stroke, StrokeKind, TextureHandle, Ui, Vec2,
};
use lumify_core::SyncedLyricLine;
use lumify_theme::{MaterialScheme, Rgba, ThemeStyle};

use crate::icons::{VecIcon, draw_vec_icon};

const FONT_FREDOKA: &[u8] = include_bytes!("../../lumify-desktop/assets/fonts/Fredoka-SemiBold.ttf");
const FONT_OUTFIT: &[u8] = include_bytes!("../../lumify-desktop/assets/fonts/Outfit-Regular.ttf");
const FONT_OUTFIT_BOLD: &[u8] =
    include_bytes!("../../lumify-desktop/assets/fonts/Outfit-SemiBold.ttf");
const FONT_MPLUS: &[u8] =
    include_bytes!("../../lumify-desktop/assets/fonts/MPLUSRounded1c-Medium.ttf");
const GOOGLE_MONO_PNG: &[u8] =
    include_bytes!("../../lumify-desktop/assets/icons/google_mono.png");
const DISCORD_MONO_PNG: &[u8] =
    include_bytes!("../../lumify-desktop/assets/icons/discord_mono.png");

pub fn load_brand_icon_textures(ctx: &egui::Context) -> (Option<TextureHandle>, Option<TextureHandle>) {
    let decode = |bytes: &[u8], name: &str| -> Option<TextureHandle> {
        let img = image::load_from_memory(bytes).ok()?.to_rgba8();
        let ci = egui::ColorImage::from_rgba_unmultiplied(
            [img.width() as usize, img.height() as usize],
            img.as_raw(),
        );
        Some(ctx.load_texture(name, ci, egui::TextureOptions::LINEAR))
    };
    (
        decode(GOOGLE_MONO_PNG, "brand_google_mono"),
        decode(DISCORD_MONO_PNG, "brand_discord_mono"),
    )
}

/// Spring-animated pill button with a monochrome brand icon (pure white in Dark mode, pure black in Light mode).
pub fn liquid_brand_button(
    ui: &mut Ui,
    icon: Option<&TextureHandle>,
    label: &str,
    scheme: MaterialScheme,
    is_dark: bool,
    glass: f32,
) -> Response {
    let font = FontId::new(13.0, FontFamily::Name("Bold".into()));
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), Color32::WHITE);
    let icon_sz = 16.0;
    let gap = if icon.is_some() { 7.0 } else { 0.0 };
    let pad = Vec2::new(14.0, 9.0);
    let desired = Vec2::new(
        pad.x * 2.0 + if icon.is_some() { icon_sz + gap } else { 0.0 } + galley.size().x,
        (galley.size().y.max(icon_sz)) + pad.y * 2.0,
    );
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    let press_t = ui
        .ctx()
        .animate_bool_responsive(resp.id.with("bp"), resp.is_pointer_button_down_on());
    let scale = 1.0 - press_t * 0.055;
    let draw_rect = Rect::from_center_size(rect.center(), rect.size() * scale);
    let radius = (draw_rect.height() * 0.5) * (1.0 - press_t * 0.36);

    let bg = with_alpha(
        to_c32(scheme.surface_container_high),
        (0.92 - glass * 0.28).clamp(0.45, 0.98),
    );
    let icon_tint = if is_dark {
        Color32::WHITE
    } else {
        Color32::from_rgb(15, 15, 20)
    };
    let fg = to_c32(scheme.on_surface);
    let rim = with_alpha(to_c32(scheme.outline_variant), 0.35 + glass * 0.45);

    let p = ui.painter();
    p.rect_filled(draw_rect, CornerRadius::same(radius as u8), bg);
    p.rect_stroke(
        draw_rect,
        CornerRadius::same(radius as u8),
        Stroke::new(1.0 + glass * 0.4, rim),
        StrokeKind::Inside,
    );

    let mut text_left = draw_rect.left() + pad.x;
    if let Some(tex) = icon {
        let icon_rect = Rect::from_center_size(
            Pos2::new(draw_rect.left() + pad.x + icon_sz * 0.5, draw_rect.center().y),
            Vec2::splat(icon_sz),
        );
        p.image(
            tex.id(),
            icon_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            icon_tint,
        );
        text_left += icon_sz + gap;
    }
    p.text(
        Pos2::new(text_left, draw_rect.center().y),
        Align2::LEFT_CENTER,
        label,
        font,
        fg,
    );
    resp
}

pub fn to_c32(c: Rgba) -> Color32 {
    Color32::from_rgba_unmultiplied(
        (c.r.clamp(0.0, 1.0) * 255.0) as u8,
        (c.g.clamp(0.0, 1.0) * 255.0) as u8,
        (c.b.clamp(0.0, 1.0) * 255.0) as u8,
        (c.a.clamp(0.0, 1.0) * 255.0) as u8,
    )
}

pub fn with_alpha(c: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (a.clamp(0.0, 1.0) * 255.0) as u8)
}

pub fn install_lumify_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "outfit".to_owned(),
        Arc::new(FontData::from_static(FONT_OUTFIT)),
    );
    fonts.font_data.insert(
        "outfit_bold".to_owned(),
        Arc::new(FontData::from_static(FONT_OUTFIT_BOLD)),
    );
    fonts.font_data.insert(
        "fredoka".to_owned(),
        Arc::new(FontData::from_static(FONT_FREDOKA)),
    );
    fonts.font_data.insert(
        "mplus".to_owned(),
        Arc::new(FontData::from_static(FONT_MPLUS)),
    );

    if let Some(prop) = fonts.families.get_mut(&FontFamily::Proportional) {
        prop.insert(0, "mplus".to_owned());
        prop.insert(0, "outfit".to_owned());
    }
    fonts.families.insert(
        FontFamily::Name("Brand".into()),
        vec!["fredoka".to_owned(), "mplus".to_owned()],
    );
    fonts.families.insert(
        FontFamily::Name("Bold".into()),
        vec!["outfit_bold".to_owned(), "mplus".to_owned()],
    );
    ctx.set_fonts(fonts);
}

pub fn apply_egui_theme(ctx: &egui::Context, scheme: MaterialScheme, style: ThemeStyle) {
    let mut visuals = if scheme.background.r + scheme.background.g + scheme.background.b < 1.2 {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    let bg = if style == ThemeStyle::ExtraDark {
        Color32::BLACK
    } else {
        to_c32(scheme.background)
    };
    let surf = if style == ThemeStyle::ExtraDark {
        Color32::from_rgb(10, 10, 12)
    } else {
        to_c32(scheme.surface_container)
    };
    visuals.panel_fill = bg;
    visuals.window_fill = surf;
    visuals.extreme_bg_color = bg;
    visuals.override_text_color = Some(to_c32(scheme.on_surface));
    visuals.selection.bg_fill = to_c32(scheme.primary_container);
    visuals.selection.stroke = Stroke::new(1.2, to_c32(scheme.primary));
    visuals.widgets.inactive.bg_fill = to_c32(scheme.surface_container_high);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(16);
    visuals.widgets.hovered.bg_fill = to_c32(scheme.surface_container_highest);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(18);
    visuals.widgets.active.bg_fill = to_c32(scheme.primary_container);
    visuals.widgets.active.corner_radius = CornerRadius::same(14);
    ctx.set_visuals(visuals);
}

/// Spring-animated pill button that morphs corner radius & glass rim smoothly on press/hover.
pub fn liquid_pill_button(
    ui: &mut Ui,
    label: &str,
    scheme: MaterialScheme,
    primary: bool,
    selected: bool,
    glass: f32,
) -> Response {
    let font = FontId::new(13.0, FontFamily::Name("Bold".into()));
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, Color32::WHITE);
    let pad = Vec2::new(15.0, 9.0);
    let desired = galley.size() + pad * 2.0;
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());

    let press_t = ui.ctx().animate_bool_responsive(resp.id.with("p"), resp.is_pointer_button_down_on());
    let hover_t = ui.ctx().animate_bool_responsive(resp.id.with("h"), resp.hovered());

    let scale = 1.0 - press_t * 0.055 + hover_t * 0.02;
    let draw_rect = Rect::from_center_size(rect.center(), rect.size() * scale);
    let radius = (draw_rect.height() * 0.5) * (1.0 - press_t * 0.36);

    let bg = if primary {
        to_c32(scheme.primary)
    } else if selected {
        to_c32(scheme.primary_container)
    } else {
        with_alpha(
            to_c32(scheme.surface_container_high),
            (0.92 - glass * 0.28 + hover_t * 0.08).clamp(0.45, 0.98),
        )
    };
    let fg = if primary {
        to_c32(scheme.on_primary)
    } else if selected {
        to_c32(scheme.on_primary_container)
    } else {
        to_c32(scheme.on_surface)
    };
    let rim = if primary || selected {
        with_alpha(Color32::WHITE, 0.35 + glass * 0.25)
    } else {
        with_alpha(to_c32(scheme.outline_variant), 0.35 + glass * 0.45)
    };

    let p = ui.painter();
    p.rect_filled(draw_rect, CornerRadius::same(radius as u8), bg);
    p.rect_stroke(
        draw_rect,
        CornerRadius::same(radius as u8),
        Stroke::new(1.0 + glass * 0.4, rim),
        StrokeKind::Inside,
    );
    p.text(
        draw_rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::new(13.0, FontFamily::Name("Bold".into())),
        fg,
    );
    resp
}

/// Circular spring-animated vector icon button (exact Desktop Lumify look — zero emojis!).
pub fn liquid_vec_button(
    ui: &mut Ui,
    icon: VecIcon,
    diameter: f32,
    icon_size: f32,
    scheme: MaterialScheme,
    primary: bool,
    active: bool,
    glass: f32,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(diameter), Sense::click());
    let press_t = ui
        .ctx()
        .animate_bool_responsive(resp.id.with("vp"), resp.is_pointer_button_down_on());
    let hover_t = ui
        .ctx()
        .animate_bool_responsive(resp.id.with("vh"), resp.hovered());
    let scale = 1.0 - press_t * 0.08 + hover_t * 0.025;
    let draw_rect = Rect::from_center_size(rect.center(), rect.size() * scale);
    let rad = (draw_rect.width() * 0.5) * (1.0 - press_t * 0.34);

    let bg = if primary {
        to_c32(scheme.primary)
    } else if active {
        to_c32(scheme.primary_container)
    } else {
        with_alpha(
            to_c32(scheme.surface_container_high),
            (0.86 - glass * 0.28 + hover_t * 0.08).clamp(0.35, 0.96),
        )
    };
    let fg = if primary {
        to_c32(scheme.on_primary)
    } else if active {
        to_c32(scheme.primary)
    } else {
        to_c32(scheme.on_surface)
    };

    let p = ui.painter();
    p.rect_filled(draw_rect, CornerRadius::same(rad as u8), bg);
    p.rect_stroke(
        draw_rect,
        CornerRadius::same(rad as u8),
        Stroke::new(
            1.0 + glass * 0.35,
            with_alpha(Color32::WHITE, if primary || active { 0.30 } else { 0.14 + glass * 0.2 }),
        ),
        StrokeKind::Inside,
    );
    draw_vec_icon(p, draw_rect.center(), icon_size, icon, fg);
    resp
}

/// Ghost (borderless until hover/active) vector icon button for desktop-style toolbars & rails.
pub fn ghost_vec_button(
    ui: &mut Ui,
    icon: VecIcon,
    diameter: f32,
    icon_size: f32,
    scheme: MaterialScheme,
    active: bool,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(diameter), Sense::click());
    let press_t = ui
        .ctx()
        .animate_bool_responsive(resp.id.with("gp"), resp.is_pointer_button_down_on());
    let hover_t = ui
        .ctx()
        .animate_bool_responsive(resp.id.with("gh"), resp.hovered());
    let scale = 1.0 - press_t * 0.08 + hover_t * 0.03;
    let draw_rect = Rect::from_center_size(rect.center(), rect.size() * scale);

    let p = ui.painter();
    if hover_t > 0.02 || active {
        let a = if active { 0.22 } else { hover_t * 0.14 };
        p.rect_filled(
            draw_rect,
            CornerRadius::same((draw_rect.width() * 0.5) as u8),
            with_alpha(to_c32(scheme.primary), a),
        );
    }
    let fg = if active {
        to_c32(scheme.primary)
    } else {
        to_c32(scheme.on_surface_variant)
    };
    draw_vec_icon(p, draw_rect.center(), icon_size, icon, fg);
    resp
}

/// Circular spring-animated transport button (Play/Pause/Prev/Next/Shuffle/Repeat).
pub fn liquid_circle_button(
    ui: &mut Ui,
    symbol: &str,
    diameter: f32,
    scheme: MaterialScheme,
    primary: bool,
    active: bool,
    glass: f32,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(diameter), Sense::click());
    let press_t = ui
        .ctx()
        .animate_bool_responsive(resp.id.with("cp"), resp.is_pointer_button_down_on());
    let scale = 1.0 - press_t * 0.09;
    let draw_rect = Rect::from_center_size(rect.center(), rect.size() * scale);
    // Morphs smoothly from circle to rounded squircle while pressed!
    let rad = (draw_rect.width() * 0.5) * (1.0 - press_t * 0.32);

    let bg = if primary {
        to_c32(scheme.primary)
    } else if active {
        to_c32(scheme.primary_container)
    } else {
        with_alpha(to_c32(scheme.surface_container_high), 0.85 - glass * 0.25)
    };
    let fg = if primary {
        to_c32(scheme.on_primary)
    } else if active {
        to_c32(scheme.primary)
    } else {
        to_c32(scheme.on_surface)
    };

    let p = ui.painter();
    p.rect_filled(draw_rect, CornerRadius::same(rad as u8), bg);
    p.rect_stroke(
        draw_rect,
        CornerRadius::same(rad as u8),
        Stroke::new(1.1, with_alpha(Color32::WHITE, 0.24 + glass * 0.22)),
        StrokeKind::Inside,
    );
    p.text(
        draw_rect.center(),
        Align2::CENTER_CENTER,
        symbol,
        FontId::new(diameter * 0.42, FontFamily::Name("Bold".into())),
        fg,
    );
    resp
}

/// One UI / Lumify expanding seek slider (thickens smoothly on touch/drag!).
pub fn expanding_seek_slider(
    ui: &mut Ui,
    ratio: f32,
    scheme: MaterialScheme,
) -> Option<f32> {
    let width = ui.available_width().max(80.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 28.0), Sense::click_and_drag());
    let active = resp.dragged() || resp.is_pointer_button_down_on() || resp.hovered();
    let expand = ui.ctx().animate_bool_responsive(resp.id.with("exp"), active);

    let mut new_ratio = None;
    if (resp.clicked() || resp.dragged())
        && let Some(pos) = resp.interact_pointer_pos()
    {
        new_ratio = Some(((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0));
    }

    let r = new_ratio.unwrap_or(ratio).clamp(0.0, 1.0);
    let track_h = 4.5 + expand * 5.0;
    let cy = rect.center().y;
    let track = Rect::from_min_max(
        Pos2::new(rect.left(), cy - track_h * 0.5),
        Pos2::new(rect.right(), cy + track_h * 0.5),
    );
    let filled = Rect::from_min_max(
        track.min,
        Pos2::new(track.left() + track.width() * r, track.max.y),
    );

    let p = ui.painter();
    p.rect_filled(
        track,
        CornerRadius::same(12),
        with_alpha(to_c32(scheme.on_surface), 0.18),
    );
    p.rect_filled(filled, CornerRadius::same(12), to_c32(scheme.primary));
    let thumb_r = 4.5 + expand * 4.5;
    p.circle_filled(
        Pos2::new(filled.max.x, cy),
        thumb_r,
        to_c32(scheme.on_surface),
    );
    new_ratio
}

/// Renders an audio-reactive pulsing ambient glow & 3-band edge visual (Now Playing & Fullscreen Lyrics).
pub fn draw_reactive_ambient_glow(
    painter: &egui::Painter,
    rect: Rect,
    scheme: MaterialScheme,
    bass: f32,
    mid: f32,
    treble: f32,
    strength: f32,
    time: f32,
    viz_mode: u32,
) {
    let s = strength.clamp(0.5, 2.6);
    let b = (bass * s).clamp(0.0, 1.6);
    let m = (mid * s).clamp(0.0, 1.6);
    let t = (treble * s).clamp(0.0, 1.6);

    let cx = rect.center().x + (time * 0.6).sin() * 18.0;
    let cy = rect.top() + rect.height() * 0.34 + (time * 0.45).cos() * 12.0;
    let base_r = rect.width().min(rect.height()) * (0.48 + b * 0.18);

    // Soft concentric radial glow layers
    for i in (1..=6).rev() {
        let frac = i as f32 / 6.0;
        let alpha = (0.045 + b * 0.045) * (1.15 - frac * 0.85);
        let col = if i % 2 == 0 {
            with_alpha(to_c32(scheme.primary), alpha)
        } else {
            with_alpha(to_c32(scheme.secondary), alpha * 0.9)
        };
        painter.circle_filled(Pos2::new(cx, cy), base_r * (0.4 + frac * 0.95), col);
    }

    // Optional edge reactive bars/wave when viz_mode != 3 (Calm)
    if viz_mode == 1 {
        // 3-Band Spectrum vertical bars on left edge (Bass top -> Mid middle -> Treble bottom)
        let bars = 18;
        let step = rect.height() / bars as f32;
        for i in 0..bars {
            let nf = i as f32 / bars as f32;
            let band_e = if nf < 0.33 {
                b
            } else if nf < 0.66 {
                m
            } else {
                t
            };
            let wobble = (time * 4.2 + i as f32 * 0.7).sin().abs() * 0.35 + 0.65;
            let len = (10.0 + band_e * wobble * 52.0).min(rect.width() * 0.25);
            let y = rect.top() + i as f32 * step + step * 0.2;
            let bar_r = Rect::from_min_size(Pos2::new(rect.left() + 4.0, y), Vec2::new(len, step * 0.55));
            painter.rect_filled(
                bar_r,
                CornerRadius::same(6),
                with_alpha(to_c32(scheme.primary), 0.24 + band_e * 0.22),
            );
        }
    } else if viz_mode == 0 {
        // Aurora Wave ribbon pulsing with bass + mid
        let mut pts = Vec::with_capacity(28);
        for i in 0..28 {
            let u = i as f32 / 27.0;
            let x = rect.left() + rect.width() * u;
            let wave = (u * 5.2 + time * 1.9).sin() * (14.0 + b * 24.0)
                + (u * 9.0 - time * 1.3).cos() * (8.0 + m * 14.0);
            pts.push(Pos2::new(x, rect.center().y + wave));
        }
        painter.add(Shape::line(
            pts,
            Stroke::new(3.0 + b * 3.0, with_alpha(to_c32(scheme.primary), 0.28 + t * 0.16)),
        ));
    }
}

/// Exact Desktop Fullscreen Lyrics split-stage backdrop: blurred album cover on the left half
/// melting smoothly horizontally into the clean dark/light surface behind the lyrics on the right!
pub fn draw_fullscreen_split_backdrop(
    painter: &egui::Painter,
    rect: Rect,
    blurred_tex: Option<&TextureHandle>,
    bg: Color32,
    bass: f32,
    strength: f32,
) {
    let Some(btex) = blurred_tex else {
        return;
    };
    let s = strength.clamp(0.6, 2.4);
    let bleed_frac = (0.50 + bass * s * 0.045).clamp(0.46, 0.62);
    let bleed_w = rect.width() * bleed_frac;
    let bleed_rect = Rect::from_min_size(rect.min, Vec2::new(bleed_w, rect.height()));
    painter.image(
        btex.id(),
        bleed_rect,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        with_alpha(Color32::WHITE, 0.68),
    );
    // Horizontal progressive fade melting the blurred cover seamlessly into `bg`
    let strips = 20;
    let fade_start = rect.left() + bleed_w * 0.34;
    let fade_w = (rect.left() + bleed_w - fade_start).max(1.0);
    let step = fade_w / strips as f32;
    for i in 0..strips {
        let t = (i as f32 + 1.0) / strips as f32;
        let smooth = t * t * (3.0 - 2.0 * t);
        let x0 = fade_start + i as f32 * step;
        let r = Rect::from_min_max(
            Pos2::new(x0, rect.top()),
            Pos2::new((x0 + step + 1.5).min(rect.right()), rect.bottom()),
        );
        painter.rect_filled(r, CornerRadius::ZERO, with_alpha(bg, smooth));
    }
    // Subtle top/bottom vignette polish for readable top controls
    painter.rect_filled(
        Rect::from_min_size(rect.min, Vec2::new(bleed_w, 58.0)),
        CornerRadius::ZERO,
        with_alpha(bg, 0.24),
    );
}

/// Draws the album cover with true GPU-rounded corners and a progressive **blurred lower edge**
/// melting smoothly into `melt_bg`!
pub fn draw_melted_cover(
    ui: &mut Ui,
    rect: Rect,
    cover_tex: Option<&TextureHandle>,
    blurred_tex: Option<&TextureHandle>,
    scheme: MaterialScheme,
    melt_bg: Color32,
    corner_radius: f32,
) {
    let cr = CornerRadius::same(corner_radius as u8);
    if let Some(tex) = cover_tex {
        egui::Image::new(egui::load::SizedTexture::from_handle(tex))
            .corner_radius(cr)
            .paint_at(ui, rect);
        let p = ui.painter();
        // Overlay progressively blended blurred cover strips along the lower 36% of the cover
        // followed by a smooth melt into the background surface!
        let strips = 14;
        let start_y = rect.top() + rect.height() * 0.62;
        let strip_h = (rect.bottom() - start_y) / strips as f32;
        for i in 0..strips {
            let t = (i as f32 + 1.0) / strips as f32;
            let y0 = start_y + i as f32 * strip_h;
            let r = Rect::from_min_max(
                Pos2::new(rect.left(), y0),
                Pos2::new(rect.right(), (y0 + strip_h + 1.0).min(rect.bottom())),
            );
            if let Some(btex) = blurred_tex {
                let v0 = (y0 - rect.top()) / rect.height();
                let v1 = ((y0 + strip_h) - rect.top()) / rect.height();
                p.image(
                    btex.id(),
                    r,
                    Rect::from_min_max(Pos2::new(0.0, v0), Pos2::new(1.0, v1)),
                    with_alpha(Color32::WHITE, (t * 1.15).clamp(0.0, 0.92)),
                );
            }
            let strip_cr = if i == strips - 1 {
                CornerRadius {
                    nw: 0,
                    ne: 0,
                    sw: corner_radius as u8,
                    se: corner_radius as u8,
                }
            } else {
                CornerRadius::ZERO
            };
            p.rect_filled(r, strip_cr, with_alpha(melt_bg, t * t * 0.96));
        }
        p.rect_stroke(
            rect,
            cr,
            Stroke::new(1.1, with_alpha(Color32::WHITE, 0.16)),
            StrokeKind::Inside,
        );
    } else {
        let p = ui.painter();
        p.rect_filled(rect, cr, to_c32(scheme.primary_container));
        p.text(
            rect.center(),
            Align2::CENTER_CENTER,
            "L",
            FontId::new(rect.height() * 0.42, FontFamily::Name("Brand".into())),
            to_c32(scheme.on_primary_container),
        );
    }
}

/// Drifting Sakura blossom petals overlay for Sakura theme.
pub fn draw_sakura_petals(painter: &egui::Painter, rect: Rect, time: f32, primary: Rgba) {
    let col = with_alpha(to_c32(primary), 0.36);
    for i in 0..16 {
        let fi = i as f32;
        let x = rect.left() + ((fi * 97.3 + time * (16.0 + (i % 5) as f32 * 4.0) + (time + fi).sin() * 24.0) % rect.width().max(1.0));
        let y = rect.top() + ((fi * 71.1 + time * (26.0 + (i % 4) as f32 * 7.0)) % rect.height().max(1.0));
        painter.circle_filled(Pos2::new(x, y), 3.2 + (i % 3) as f32, col);
    }
}

/// Full-screen frosted blur-morph transition veil (0.0 = hidden, peaks smoothly at 0.5!).
pub fn draw_blur_morph_veil(
    painter: &egui::Painter,
    rect: Rect,
    progress: f32,
    blurred_tex: Option<&TextureHandle>,
    scheme: MaterialScheme,
) {
    let p = progress.clamp(0.0, 1.0);
    if p <= 0.01 || p >= 0.99 {
        return;
    }
    let bell = (p * std::f32::consts::PI).sin().clamp(0.0, 1.0).powf(0.8);
    if let Some(tex) = blurred_tex {
        painter.image(
            tex.id(),
            rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            with_alpha(Color32::WHITE, bell * 0.72),
        );
    }
    painter.rect_filled(
        rect,
        CornerRadius::ZERO,
        with_alpha(to_c32(scheme.background), bell * 0.62),
    );
}

/// Strictly-clipped Waterfall ("Şelale") wrapper replicating Desktop `WaterfallItem`:
/// glides horizontally by `offset_x` and fades smoothly with a surface veil without EVER
/// bleeding outside the center stage bounds!
pub fn waterfall_row(
    ui: &mut Ui,
    motion: (f32, f32),
    veil_bg: Color32,
    clip_rect: Rect,
    add_contents: impl FnOnce(&mut Ui),
) {
    let (offset_x, opacity) = motion;
    if offset_x.abs() < 0.5 && opacity > 0.985 {
        add_contents(ui);
        return;
    }

    let avail = ui.available_rect_before_wrap();
    let shifted_max = Rect::from_min_size(
        Pos2::new(avail.left() + offset_x, avail.top()),
        Vec2::new(avail.width(), avail.height().max(400.0)),
    );
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(shifted_max)
            .layout(*ui.layout()),
    );
    child.set_clip_rect(clip_rect);
    add_contents(&mut child);
    let used = child.min_rect();
    let veil_a = (1.0 - opacity).clamp(0.0, 1.0);
    if veil_a > 0.02 {
        child.painter().rect_filled(
            used.expand(3.0),
            CornerRadius::same(14),
            with_alpha(veil_bg, veil_a),
        );
    }
    // Advance parent cursor vertically by exact consumed height (zero layout jump & zero click steal!)
    ui.advance_cursor_after_rect(Rect::from_min_size(
        avail.min,
        Vec2::new(avail.width().max(1.0), used.height().max(1.0)),
    ));
}

/// Exact Desktop frosted blurred full-screen modal backdrop + centered glass card (`ModalBlurProgram`).
/// Returns `true` if the user clicked/tapped the blurred backdrop outside the card to close!
pub fn frosted_modal_shell(
    ctx: &egui::Context,
    id_salt: &str,
    fade: f32,
    blurred_tex: Option<&TextureHandle>,
    scheme: MaterialScheme,
    card_width: f32,
    add_contents: impl FnOnce(&mut Ui),
) -> bool {
    let f = fade.clamp(0.0, 1.0);
    if f <= 0.015 {
        return false;
    }
    let screen = ctx.content_rect();
    let mut close_requested = false;

    egui::Area::new(egui::Id::unique(id_salt))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .interactable(true)
        .show(ctx, |ui| {
            ui.set_min_size(screen.size());
            let bg_resp = ui.allocate_rect(screen, Sense::click());
            let p = ui.painter();
            if let Some(tex) = blurred_tex {
                p.image(
                    tex.id(),
                    screen,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    with_alpha(Color32::WHITE, f * 0.45),
                );
            }
            p.rect_filled(
                screen,
                CornerRadius::ZERO,
                with_alpha(to_c32(scheme.background), f * 0.80),
            );
            // Soft radial primary aura matching Desktop ModalBlurProgram
            p.circle_filled(
                Pos2::new(screen.center().x, screen.top() + screen.height() * 0.38),
                screen.width().min(screen.height()) * 0.45,
                with_alpha(to_c32(scheme.primary), f * 0.11),
            );

            let w = card_width.min(screen.width() - 32.0).max(260.0);
            let card_bg = with_alpha(to_c32(scheme.surface_container_high), 0.96 * f);
            let card_rim = with_alpha(Color32::WHITE, 0.34 * f);
            let shadow = egui::Shadow {
                offset: [0, 16],
                blur: 38,
                spread: 0,
                color: with_alpha(Color32::BLACK, 0.46 * f),
            };

            let card_area = egui::Area::new(egui::Id::unique(format!("{id_salt}_card")))
                .order(egui::Order::Tooltip)
                .interactable(true)
                .anchor(Align2::CENTER_CENTER, Vec2::new(0.0, (1.0 - f) * 18.0))
                .show(ctx, |ui| {
                    egui::Frame::new()
                        .fill(card_bg)
                        .corner_radius(CornerRadius::same(26))
                        .stroke(Stroke::new(1.3, card_rim))
                        .shadow(shadow)
                        .inner_margin(egui::Margin::symmetric(26, 22))
                        .show(ui, |ui| {
                            ui.set_width(w);
                            add_contents(ui);
                        });
                });

            if bg_resp.clicked()
                && bg_resp
                    .interact_pointer_pos()
                    .is_some_and(|pos| !card_area.response.rect.contains(pos))
            {
                close_requested = true;
            }
        });

    close_requested
}

/// Exact Desktop rounded-pill input field (used in Profile, Jam & Blend, and Create Playlist modals).
pub fn styled_text_input(
    ui: &mut Ui,
    value: &mut String,
    hint: &str,
    scheme: MaterialScheme,
    glass: f32,
    width: f32,
) -> Response {
    let mut out = None;
    egui::Frame::new()
        .fill(with_alpha(
            to_c32(scheme.surface_container),
            (0.92 - glass * 0.16).clamp(0.65, 0.98),
        ))
        .corner_radius(CornerRadius::same(14))
        .stroke(Stroke::new(
            1.0,
            with_alpha(to_c32(scheme.outline_variant), 0.45),
        ))
        .inner_margin(egui::Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width((width - 24.0).max(120.0));
            let resp = ui.add(
                egui::TextEdit::singleline(value)
                    .frame(egui::Frame::NONE)
                    .hint_text(hint)
                    .desired_width(ui.available_width()),
            );
            out = Some(resp);
        });
    out.expect("styled_text_input frame always executes")
}

/// Renders smooth, zero-snap Karaoke lyrics with active word glow, bouncing indicator dot,
/// consistent `(ad-lib)` styling, optional translation, and tap-to-seek!
pub fn draw_karaoke_lyrics_list(
    ui: &mut Ui,
    lines: &[SyncedLyricLine],
    translated: &[String],
    translate_on: bool,
    active_idx: Option<usize>,
    eff_ms: u64,
    scheme: MaterialScheme,
    centered: bool,
    font_size: f32,
) -> Option<u64> {
    let mut seek_to_ms = None;
    if lines.is_empty() {
        ui.add_space(36.0);
        ui.centered_and_justified(|ui| {
            ui.label(
                egui::RichText::new("● ● ●")
                    .size(24.0)
                    .color(with_alpha(to_c32(scheme.primary), 0.75)),
            );
        });
        return None;
    }

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(28.0);
            for (idx, line) in lines.iter().enumerate() {
                let is_active = active_idx == Some(idx);
                let dist = active_idx.map(|a| a.abs_diff(idx)).unwrap_or(idx);
                let alpha = if is_active {
                    1.0
                } else if dist == 1 {
                    0.56
                } else if dist == 2 {
                    0.36
                } else {
                    0.20
                };
                let is_paren = line.text.trim().starts_with('(') && line.text.trim().ends_with(')');
                let sz = if is_paren { font_size * 0.82 } else { font_size };

                let text_col = if is_active {
                    to_c32(scheme.on_surface)
                } else {
                    with_alpha(to_c32(scheme.on_surface), alpha)
                };

                let mut job = egui::text::LayoutJob::default();
                if is_active {
                    // Word-level progressive highlight with real `WordTiming` if present, else smooth proportional!
                    let next_ms = lines
                        .get(idx + 1)
                        .map(|n| n.timestamp_ms)
                        .unwrap_or(line.timestamp_ms + 4_000);
                    let line_dur = next_ms.saturating_sub(line.timestamp_ms).max(600);
                    let line_prog = (eff_ms.saturating_sub(line.timestamp_ms) as f32
                        / line_dur as f32)
                        .clamp(0.0, 1.0);

                    if !line.words.is_empty() {
                        for (wi, w) in line.words.iter().enumerate() {
                            if wi > 0 {
                                job.append(
                                    " ",
                                    0.0,
                                    egui::TextFormat::simple(
                                        FontId::new(sz, FontFamily::Name("Bold".into())),
                                        text_col,
                                    ),
                                );
                            }
                            let sung = eff_ms >= w.start_ms;
                            let col = if sung {
                                to_c32(scheme.on_surface)
                            } else {
                                with_alpha(to_c32(scheme.on_surface), 0.42)
                            };
                            job.append(
                                &w.text,
                                0.0,
                                egui::TextFormat::simple(
                                    FontId::new(sz, FontFamily::Name("Bold".into())),
                                    col,
                                ),
                            );
                        }
                    } else {
                        let words: Vec<&str> = line.text.split_whitespace().collect();
                        let w_count = words.len().max(1);
                        let active_w = ((line_prog * w_count as f32).floor() as usize).min(w_count);
                        for (wi, w) in words.iter().enumerate() {
                            if wi > 0 {
                                job.append(
                                    " ",
                                    0.0,
                                    egui::TextFormat::simple(
                                        FontId::new(sz, FontFamily::Name("Bold".into())),
                                        text_col,
                                    ),
                                );
                            }
                            let col = if wi <= active_w {
                                to_c32(scheme.on_surface)
                            } else {
                                with_alpha(to_c32(scheme.on_surface), 0.42)
                            };
                            job.append(
                                w,
                                0.0,
                                egui::TextFormat::simple(
                                    FontId::new(sz, FontFamily::Name("Bold".into())),
                                    col,
                                ),
                            );
                        }
                    }
                } else {
                    job.append(
                        &line.text,
                        0.0,
                        egui::TextFormat::simple(
                            FontId::new(sz, FontFamily::Name("Bold".into())),
                            text_col,
                        ),
                    );
                }
                if centered {
                    job.halign = egui::Align::Center;
                }

                let resp = ui.add(
                    egui::Label::new(job)
                        .wrap()
                        .selectable(false)
                        .sense(Sense::click()),
                );
                if is_active {
                    // Subtle bouncing indicator dot above active lyric line
                    let bounce = ((eff_ms as f32 / 240.0).sin().abs()) * 4.5;
                    ui.painter().circle_filled(
                        Pos2::new(resp.rect.left() + 6.0, resp.rect.top() - 4.0 - bounce),
                        3.5,
                        to_c32(scheme.primary),
                    );
                    resp.scroll_to_me(Some(egui::Align::Center));
                }
                if resp.clicked() {
                    seek_to_ms = Some(line.timestamp_ms);
                }

                if translate_on
                    && let Some(tr_line) = translated.get(idx)
                    && !tr_line.is_empty()
                {
                    let mut tr_job = egui::text::LayoutJob::default();
                    tr_job.append(
                        tr_line,
                        0.0,
                        egui::TextFormat::simple(
                            FontId::new(sz * 0.68, FontFamily::Proportional),
                            with_alpha(to_c32(scheme.secondary), alpha * 0.9),
                        ),
                    );
                    if centered {
                        tr_job.halign = egui::Align::Center;
                    }
                    ui.add(egui::Label::new(tr_job).wrap().selectable(false));
                }
                ui.add_space(10.0);
            }
            ui.add_space(60.0);
        });
    seek_to_ms
}
