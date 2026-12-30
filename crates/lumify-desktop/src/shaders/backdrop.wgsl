// Lumify Full-Window Backdrop Shader
// Supports:
//  1) Custom user wallpaper (aspect-fill) with 16-tap Golden-Angle Poisson blur
//  2) Editorial Material 3 / Liquid Glass organic mesh light-field when no wallpaper is set
//  3) Configurable darkness (scrim dimming) & subtle dithering to eliminate 8-bit banding

struct Uniforms {
    resolution: vec2<f32>,
    image_size: vec2<f32>,
    time: f32,
    blur_intensity: f32,
    darkness: f32,
    glass_mix: f32,
    has_wallpaper: f32,
    audio_energy: f32,
    _pad0: f32,
    _pad1: f32,
    primary_color: vec4<f32>,
    secondary_color: vec4<f32>,
    tertiary_color: vec4<f32>,
    surface_color: vec4<f32>,
};

@group(0) @binding(0)
var<uniform> u: Uniforms;

@group(0) @binding(1)
var wallpaper_tex: texture_2d<f32>;

@group(0) @binding(2)
var wallpaper_sampler: sampler;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VertexOutput {
    // Fullscreen triangle (3 vertices, zero vertex buffers needed)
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

fn sample_blurred_wallpaper(uv: vec2<f32>) -> vec3<f32> {
    let base_uv = cover_uv(uv, u.resolution, u.image_size);
    if (u.blur_intensity < 0.01) {
        return textureSample(wallpaper_tex, wallpaper_sampler, clamp(base_uv, vec2<f32>(0.002), vec2<f32>(0.998))).rgb;
    }

    // 16-tap Golden-Angle Vogel disk blur (smooth isotropic blur at minimal texture bandwidth)
    let golden_angle = 2.39996323;
    let radius_px = u.blur_intensity * u.blur_intensity * 42.0 + u.blur_intensity * 6.0;
    let texel = vec2<f32>(1.0 / max(u.resolution.x, 1.0), 1.0 / max(u.resolution.y, 1.0));
    let jitter = hash12(uv * u.resolution) * 6.2831853;

    var acc = vec3<f32>(0.0);
    var weight_sum = 0.0;
    for (var i = 0; i < 16; i = i + 1) {
        let fi = f32(i);
        let r = sqrt((fi + 0.5) / 16.0);
        let theta = fi * golden_angle + jitter * 0.12;
        let offset = vec2<f32>(cos(theta), sin(theta)) * r * radius_px * texel;
        let sample_uv = clamp(base_uv + offset, vec2<f32>(0.002), vec2<f32>(0.998));
        let w = 1.0 - r * 0.35;
        acc += textureSample(wallpaper_tex, wallpaper_sampler, sample_uv).rgb * w;
        weight_sum += w;
    }
    return acc / max(weight_sum, 0.001);
}

fn editorial_ambient_field(uv: vec2<f32>) -> vec3<f32> {
    let t = u.time * 0.18;
    let breath = 1.0 + u.audio_energy * 0.14;

    // Three organic softly drifting light lobes tuned to the Material 3 tonal palette
    let p1 = vec2<f32>(0.22 + sin(t * 0.7) * 0.08, 0.24 + cos(t * 0.5) * 0.07);
    let p2 = vec2<f32>(0.78 + cos(t * 0.6) * 0.09, 0.32 + sin(t * 0.8) * 0.08);
    let p3 = vec2<f32>(0.50 + sin(t * 0.45) * 0.11, 0.82 + cos(t * 0.65) * 0.06);

    let aspect = vec2<f32>(u.resolution.x / max(u.resolution.y, 1.0), 1.0);
    let d1 = length((uv - p1) * aspect);
    let d2 = length((uv - p2) * aspect);
    let d3 = length((uv - p3) * aspect);

    let spread = mix(0.65, 1.05, u.blur_intensity);
    let w1 = exp(-d1 * d1 / (0.38 * spread * breath));
    let w2 = exp(-d2 * d2 / (0.46 * spread));
    let w3 = exp(-d3 * d3 / (0.52 * spread * breath));

    // Material 3 stays restrained and tonal; Liquid Glass elevates atmospheric light depth
    let intensity = mix(0.16, 0.44, u.glass_mix);

    var col = u.surface_color.rgb;
    col = mix(col, u.primary_color.rgb, clamp(w1 * intensity, 0.0, 0.58));
    col = mix(col, u.secondary_color.rgb, clamp(w2 * intensity * 0.82, 0.0, 0.48));
    col = mix(col, u.tertiary_color.rgb, clamp(w3 * intensity * 0.68, 0.0, 0.40));
    return col;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    var color: vec3<f32>;

    if (u.has_wallpaper > 0.5) {
        let wp = sample_blurred_wallpaper(in.uv);
        // Apply configurable darkness/scrim toward tonal surface so typography stays crisp
        let scrim = clamp(u.darkness, 0.0, 0.94);
        color = mix(wp, u.surface_color.rgb * 0.65, scrim);
        // Soft ambient vignette around edges for depth
        let edge_dist = length(in.uv - vec2<f32>(0.5, 0.5));
        color *= 1.0 - smoothstep(0.45, 0.95, edge_dist) * 0.16;
    } else {
        let field = editorial_ambient_field(in.uv);
        let scrim = clamp(u.darkness * 0.42, 0.0, 0.55);
        color = mix(field, u.surface_color.rgb, scrim);
    }

    // Fine dithering to prevent 8-bit gradient banding
    let dither = (hash12(in.uv * u.resolution + vec2<f32>(u.time * 13.0, 0.0)) - 0.5) / 255.0;
    color = clamp(color + vec3<f32>(dither), vec3<f32>(0.0), vec3<f32>(1.0));

    return vec4<f32>(color, 1.0);
}
