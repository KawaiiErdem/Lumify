// Lumify Dedicated GPU Shaders for:
//   mode 0 = Right Panel Full-Bleed Top Cover + Progressive Bottom Gaussian Blur & Color Bleed
//   mode 1 = Lumiya Modal True Full-Screen Frosted Optical Backdrop Blur

struct CoverBleedUniforms {
    resolution: vec2<f32>,
    image_size: vec2<f32>,
    corner_radius: f32,
    has_image: f32,
    fade: f32,
    mode: u32,
    surface_color: vec4<f32>,
    primary_color: vec4<f32>,
    secondary_color: vec4<f32>,
};

@group(0) @binding(0)
var<uniform> u: CoverBleedUniforms;

@group(0) @binding(1)
var src_tex: texture_2d<f32>;

@group(0) @binding(2)
var src_sampler: sampler;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VertexOutput {
    var pos = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -3.0),
        vec2<f32>(-1.0, 1.0),
        vec2<f32>(3.0, 1.0),
    );
    let p = pos[idx];
    var out: VertexOutput;
    out.position = vec4<f32>(p, 0.0, 1.0);
    out.uv = vec2<f32>(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
    return out;
}

fn cover_uv(uv: vec2<f32>, view_res: vec2<f32>, tex_res: vec2<f32>) -> vec2<f32> {
    let view_aspect = view_res.x / max(view_res.y, 1.0);
    let tex_aspect = tex_res.x / max(tex_res.y, 1.0);
    var scale = vec2<f32>(1.0, 1.0);
    if (view_aspect > tex_aspect) {
        scale.y = tex_aspect / view_aspect;
    } else {
        scale.x = view_aspect / tex_aspect;
    }
    return (uv - vec2<f32>(0.5, 0.5)) * scale + vec2<f32>(0.5, 0.5);
}

fn hash12(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

fn sample_gaussian(base_uv: vec2<f32>, radius_px: f32, pixel_pos: vec2<f32>, taps: i32) -> vec3<f32> {
    if (radius_px < 0.35) {
        return textureSample(src_tex, src_sampler, clamp(base_uv, vec2<f32>(0.002), vec2<f32>(0.998))).rgb;
    }
    let golden_angle = 2.39996323;
    let texel = vec2<f32>(1.0 / max(u.resolution.x, 1.0), 1.0 / max(u.resolution.y, 1.0));
    let jitter = hash12(pixel_pos) * 6.2831853;

    var acc = vec3<f32>(0.0);
    var w_sum = 0.0;
    let ftaps = f32(taps);
    for (var i = 0; i < taps; i = i + 1) {
        let fi = f32(i);
        let r = sqrt((fi + 0.5) / ftaps);
        let theta = fi * golden_angle + jitter * 0.18;
        let offset = vec2<f32>(cos(theta), sin(theta)) * r * radius_px * texel;
        let suv = clamp(base_uv + offset, vec2<f32>(0.002), vec2<f32>(0.998));
        let w = 1.0 - r * 0.32;
        acc += textureSample(src_tex, src_sampler, suv).rgb * w;
        w_sum += w;
    }
    return acc / max(w_sum, 0.001);
}

fn top_rounded_mask(px: vec2<f32>, size: vec2<f32>, radius: f32) -> f32 {
    let r = min(radius, min(size.x * 0.5, size.y * 0.5));
    if (r < 0.5) {
        return 1.0;
    }
    // Round ONLY the top-left and top-right corners to sit flush inside the right panel's top frame!
    if (px.y < r) {
        if (px.x < r) {
            let d = length(px - vec2<f32>(r, r)) - r;
            return 1.0 - smoothstep(-1.0, 1.0, d);
        }
        if (px.x > size.x - r) {
            let d = length(px - vec2<f32>(size.x - r, r)) - r;
            return 1.0 - smoothstep(-1.0, 1.0, d);
        }
    }
    return 1.0;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let px = in.uv * u.resolution;

    if (u.mode == 1u) {
        // Mode 1: Lumiya Easter Egg TRUE Full-Screen Optical Gaussian Blur!
        let fade = clamp(u.fade, 0.0, 1.0);
        if (fade < 0.01) {
            discard;
        }
        var col: vec3<f32>;
        if (u.has_image > 0.5) {
            let blurred = sample_gaussian(in.uv, 26.0 * fade + 4.0, px, 24);
            let surf_luma = dot(u.surface_color.rgb, vec3<f32>(0.299, 0.587, 0.114));
            let frosted_veil = select(0.28, 0.34, surf_luma > 0.55);
            col = mix(blurred, u.surface_color.rgb, frosted_veil);
            // Subtle centered radial aura in primary theme color
            let d = length((in.uv - vec2<f32>(0.5, 0.42)) * vec2<f32>(1.4, 1.0));
            let glow = exp(-d * d * 2.2) * 0.14;
            col = mix(col, u.primary_color.rgb, glow);
        } else {
            let d = length((in.uv - vec2<f32>(0.5, 0.42)) * vec2<f32>(1.4, 1.0));
            let glow = exp(-d * d * 1.8) * 0.35;
            col = mix(u.surface_color.rgb, u.primary_color.rgb, glow);
        }
        return vec4<f32>(clamp(col, vec3<f32>(0.0), vec3<f32>(1.0)), fade);
    }

    // Mode 0: Right Panel Full-Bleed Top Cover + Progressive Bottom Gaussian Blur & Color Bleed!
    let mask = top_rounded_mask(px, u.resolution, u.corner_radius);
    if (mask <= 0.002) {
        discard;
    }

    let surf = u.surface_color.rgb;
    var color: vec3<f32>;

    if (u.has_image > 0.5) {
        // Fit the square cover art cleanly across the upper portion so top 55% is crisp & full-bleed
        let img_uv = cover_uv(vec2<f32>(in.uv.x, in.uv.y * 0.88), u.resolution, u.image_size);

        // Progressive optical Gaussian blur ramping smoothly from y = 0.44 down to y = 1.0!
        let blur_t = smoothstep(0.44, 0.90, in.uv.y);
        let radius_px = blur_t * blur_t * 36.0;
        let sampled = sample_gaussian(img_uv, radius_px, px, 16);

        // Rich color bleed from the blurred lower edge melting seamlessly into panel surface_color!
        let bleed_sample = sample_gaussian(vec2<f32>(in.uv.x, 0.68), 32.0, px, 12);
        let surf_luma = dot(surf, vec3<f32>(0.299, 0.587, 0.114));

        // Gentle top scrim (top 22%) so floating `Şarkı Sözleri | Sıra` pills remain legible over bright covers
        let top_scrim = (1.0 - smoothstep(0.0, 0.24, in.uv.y)) * 0.24;
        var base = mix(sampled, surf, top_scrim);

        // Lower half color bleed: blend blurred cover into rich tinted haze, then 100% into panel surface at bottom!
        let color_mist = mix(bleed_sample, u.primary_color.rgb, 0.16);
        let mid_melt = smoothstep(0.48, 0.80, in.uv.y);
        let bot_melt = smoothstep(0.68, 0.99, in.uv.y);
        let bleed_tint = select(color_mist * 0.62, mix(color_mist, vec3<f32>(1.0), 0.32), surf_luma > 0.55);

        base = mix(base, bleed_tint, mid_melt * 0.58);
        color = mix(base, surf, bot_melt);
    } else {
        // Fallback when no cover is cached yet: lush Lumify Sakura gradient melting into panel surface
        let grad_t = smoothstep(0.0, 0.95, in.uv.y);
        let hero_col = mix(u.primary_color.rgb, u.secondary_color.rgb, in.uv.x * 0.65);
        color = mix(mix(surf, hero_col, 0.42), surf, grad_t);
    }

    // Smoothly feather alpha at bottom 12% so panel surface underneath shows seamlessly even in Liquid Glass!
    let bottom_alpha = 1.0 - smoothstep(0.86, 1.0, in.uv.y) * (1.0 - clamp(u.surface_color.a, 0.0, 1.0));
    return vec4<f32>(clamp(color, vec3<f32>(0.0), vec3<f32>(1.0)), mask * bottom_alpha);
}
