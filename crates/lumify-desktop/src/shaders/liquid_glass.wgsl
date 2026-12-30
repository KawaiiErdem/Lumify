// Lumify Liquid Glass Optical Surface Shader
// Renders a tactile SDF rounded slab that smoothly morphs between:
//  - Material 3 tonal surface (glass_mix = 0.0)
//  - Optical Liquid Glass with edge refraction, chromatic rim dispersion,
//    Fresnel specular highlight, and spring-driven hover/press glow (glass_mix = 1.0)

struct GlassUniforms {
    size: vec2<f32>,
    pointer_uv: vec2<f32>,
    corner_radius: f32,
    glass_mix: f32,
    refraction: f32,
    opacity: f32,
    press_spring: f32,
    hover_spring: f32,
    time: f32,
    _pad: f32,
    surface_color: vec4<f32>,
    primary_color: vec4<f32>,
    rim_color: vec4<f32>,
};

@group(0) @binding(0)
var<uniform> g: GlassUniforms;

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

fn sd_rounded_box(p: vec2<f32>, half_extents: vec2<f32>, radius: f32) -> f32 {
    let q = abs(p) - half_extents + vec2<f32>(radius);
    return min(max(q.x, q.y), 0.0) + length(max(q, vec2<f32>(0.0))) - radius;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let half_size = g.size * 0.5;
    let local_px = (in.uv - vec2<f32>(0.5)) * g.size;
    let radius = min(g.corner_radius, min(half_size.x, half_size.y));

    let dist = sd_rounded_box(local_px, half_size - vec2<f32>(1.0), radius);
    let aa = 1.2;
    let mask = 1.0 - smoothstep(-aa, aa, dist);
    if (mask <= 0.001) {
        discard;
    }

    // Distance inward from border (in logical pixels)
    let edge_depth = max(-dist, 0.0);
    let rim_band = exp(-edge_depth * 0.42);
    let inner_bevel = exp(-edge_depth * 0.14);

    // Directional top-left studio light + pointer specular sweep
    let n_uv = in.uv - vec2<f32>(0.5);
    let top_sheen = clamp(1.0 - in.uv.y * 1.45, 0.0, 1.0);
    let pointer_dist = length((in.uv - g.pointer_uv) * vec2<f32>(g.size.x / max(g.size.y, 1.0), 1.0));
    let pointer_glow = exp(-pointer_dist * pointer_dist * 4.5) * (0.28 + g.hover_spring * 0.55);

    // Chromatic rim dispersion for Liquid Glass refraction
    let refr = g.refraction * g.glass_mix;
    let caustic_phase = atan2(n_uv.y, n_uv.x) * 2.0 + g.time * 0.55;
    let chromatic = vec3<f32>(
        0.5 + 0.5 * cos(caustic_phase),
        0.5 + 0.5 * cos(caustic_phase + 2.094),
        0.5 + 0.5 * cos(caustic_phase + 4.188),
    );
    let chromatic_rim = mix(vec3<f32>(1.0), chromatic, 0.35 * refr) * rim_band * (0.38 + 0.45 * refr);

    // Base fill blends smoothly between Material 3 tonal surface and translucent Liquid Glass
    var base = g.surface_color.rgb;
    base = mix(base, base + g.primary_color.rgb * 0.12, inner_bevel * g.glass_mix * 0.65);
    base += g.rim_color.rgb * top_sheen * (0.04 + 0.14 * g.glass_mix);
    base += mix(g.primary_color.rgb, g.rim_color.rgb, 0.55) * pointer_glow * (0.14 + 0.32 * g.glass_mix);
    base += chromatic_rim * g.glass_mix;

    // Tactile press compression brightens inner caustic flash
    let press_flash = g.press_spring * (0.10 + 0.16 * g.glass_mix);
    base += g.primary_color.rgb * press_flash;

    // Crisp hairline border (subtler in M3, luminous Fresnel glass rim in Liquid Glass)
    let border_line = 1.0 - smoothstep(0.0, 1.8, edge_depth);
    let border_strength = mix(0.16, 0.62, g.glass_mix) + g.hover_spring * 0.16;
    base = mix(base, g.rim_color.rgb, clamp(border_line * border_strength, 0.0, 0.85));

    let alpha = mix(0.95, clamp(g.opacity + rim_band * 0.22 + pointer_glow * 0.08, 0.12, 0.92), g.glass_mix);
    return vec4<f32>(clamp(base, vec3<f32>(0.0), vec3<f32>(1.0)), alpha * mask);
}
