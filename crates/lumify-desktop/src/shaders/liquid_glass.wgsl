// Lumify Optical Surface & Liquid Glass Shader
// Supports full customization of refraction, chromatic rim dispersion, Fresnel highlight,
// opacity, border thickness, and spring-driven hover/press illumination.

struct GlassUniforms {
    size: vec2<f32>,
    pointer_uv: vec2<f32>,
    corner_radius: f32,
    glass_mix: f32,
    refraction: f32,
    dispersion: f32,
    rim_glow: f32,
    opacity: f32,
    border_width: f32,
    press_spring: f32,
    hover_spring: f32,
    time: f32,
    _pad0: f32,
    _pad1: f32,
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
    if (g.glass_mix < 0.005) {
        discard;
    }
    let half_size = g.size * 0.5;
    let local_px = (in.uv - vec2<f32>(0.5)) * g.size;
    let radius = min(g.corner_radius, min(half_size.x, half_size.y));

    let dist = sd_rounded_box(local_px, half_size - vec2<f32>(1.0), radius);
    let aa = 1.2;
    let mask = 1.0 - smoothstep(-aa, aa, dist);
    if (mask <= 0.001) {
        discard;
    }

    let edge_depth = max(-dist, 0.0);
    let rim_band = exp(-edge_depth * 0.38);
    let inner_bevel = exp(-edge_depth * 0.13);

    let n_uv = in.uv - vec2<f32>(0.5);
    let top_sheen = clamp(1.0 - in.uv.y * 1.45, 0.0, 1.0);
    let pointer_dist = length((in.uv - g.pointer_uv) * vec2<f32>(g.size.x / max(g.size.y, 1.0), 1.0));
    // Pointer spotlight strictly reserved for Liquid Glass; 0.0 on Material/Manga/Sakura/other themes!
    let glass_pointer_gate = smoothstep(0.35, 0.85, g.glass_mix);
    let pointer_glow = exp(-pointer_dist * pointer_dist * 4.2) * (0.24 + g.hover_spring * 0.58) * glass_pointer_gate;

    // Pure crystal specular glass highlight by default; chromatic prism ONLY if dispersion > 0.01
    let refr = g.refraction * g.glass_mix;
    let disp = g.dispersion * g.glass_mix;
    // Directional top-left & opposite bottom-right optical glass bevel (Apple-style curved glass)
    let bevel_angle = dot(normalize(n_uv + vec2<f32>(0.0001)), normalize(vec2<f32>(-0.75, -0.66)));
    let opposite_bevel = dot(normalize(n_uv + vec2<f32>(0.0001)), normalize(vec2<f32>(0.72, 0.69)));
    let directional_specular = pow(max(bevel_angle, 0.0), 2.2) * 0.85 + pow(max(opposite_bevel, 0.0), 3.0) * 0.35;

    var specular_color = g.rim_color.rgb;
    if (disp > 0.01) {
        let caustic_phase = atan2(n_uv.y, n_uv.x) * 2.0 + g.time * 0.55;
        let chromatic = vec3<f32>(
            0.5 + 0.5 * cos(caustic_phase),
            0.5 + 0.5 * cos(caustic_phase + 2.094),
            0.5 + 0.5 * cos(caustic_phase + 4.188),
        );
        specular_color = mix(g.rim_color.rgb, chromatic, 0.65 * disp);
    }

    let optical_rim = specular_color * rim_band * (0.18 + 0.55 * refr * (0.45 + directional_specular));

    var base = g.surface_color.rgb;
    // Inner frosted glass body sheen
    base = mix(base, g.rim_color.rgb, inner_bevel * g.glass_mix * (0.06 + 0.16 * refr));
    base += g.rim_color.rgb * top_sheen * (0.03 + 0.18 * g.rim_glow * g.glass_mix);
    base += g.rim_color.rgb * pointer_glow * (0.10 + 0.28 * g.rim_glow * g.glass_mix);
    base += optical_rim * g.rim_glow * g.glass_mix;

    let press_flash = g.press_spring * (0.08 + 0.18 * g.glass_mix);
    base += g.rim_color.rgb * press_flash;

    let bw = max(g.border_width, 0.4) * 1.45;
    let border_line = 1.0 - smoothstep(0.0, bw, edge_depth);
    let border_strength = mix(0.12, (0.32 + 0.48 * directional_specular) * g.rim_glow, g.glass_mix) + g.hover_spring * 0.16;
    base = mix(base, specular_color, clamp(border_line * border_strength, 0.0, 0.90));

    let alpha = mix(0.95, clamp(g.opacity + rim_band * 0.20 * g.rim_glow + pointer_glow * 0.08, 0.10, 0.94), g.glass_mix);
    return vec4<f32>(clamp(base, vec3<f32>(0.0), vec3<f32>(1.0)), alpha * mask);
}
