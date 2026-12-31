// Lumify Animated Music-Reactive Backdrop & Blur Placement Shader
// Supports 8 animated spatial blur layouts in a single GPU pass with zero extra VRAM:
//   0 = FullCanvas     (full-screen flowing blur)
//   1 = CoverHalo      (animated halo around right cover art)
//   2 = DualDiagonal   (upper-left soft blur + right cover counter-orbiting blur)
//   3 = SplitStage     (calm left workspace, deep animated blur on right side)
//   4 = AmbientFrame   (cinematic glow flowing inward from all 4 borders)
//   5 = DockBloom      (light & blur rising from bottom player dock)
//   6 = DriftingOrbs   (organic drifting silk clouds moving to the music)
//   7 = CustomAnchor   (user-defined X/Y anchor + spread + speed + music reactivity)

struct Uniforms {
    resolution: vec2<f32>,
    image_size: vec2<f32>,
    anchor: vec2<f32>,
    time: f32,
    blur_intensity: f32,
    darkness: f32,
    glass_mix: f32,
    has_wallpaper: f32,
    audio_energy: f32,
    blur_layout: u32,
    blur_spread: f32,
    motion_speed: f32,
    music_reactivity: f32,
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

fn sample_blurred_wallpaper(uv: vec2<f32>, local_blur: f32) -> vec3<f32> {
    let base_uv = cover_uv(uv, u.resolution, u.image_size);
    if (local_blur < 0.01) {
        return textureSample(wallpaper_tex, wallpaper_sampler, clamp(base_uv, vec2<f32>(0.002), vec2<f32>(0.998))).rgb;
    }

    let golden_angle = 2.39996323;
    let radius_px = local_blur * local_blur * 44.0 + local_blur * 6.0;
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

// Returns vec4(primary_weight, secondary_weight, tertiary_weight, blur_mask)
fn evaluate_layout_field(uv: vec2<f32>) -> vec4<f32> {
    let t = u.time * (0.22 + u.motion_speed * 0.55);
    let beat = u.audio_energy * u.music_reactivity;
    let breath = 1.0 + beat * 0.38;
    let spread = (0.45 + u.blur_spread * 0.95) * breath;
    let aspect = vec2<f32>(u.resolution.x / max(u.resolution.y, 1.0), 1.0);

    if (u.blur_layout == 1u) {
        // CoverHalo: dynamically tracks the live album cover position (u.anchor) with bass-reactive
        // orbiting light lobes + expanding bass shockwave ring!
        let c1 = clamp(u.anchor + vec2<f32>(sin(t * 0.72) * 0.036, cos(t * 0.58) * 0.036), vec2<f32>(0.04), vec2<f32>(0.96));
        let c2 = clamp(u.anchor + vec2<f32>(cos(t * 0.54) * 0.052, sin(t * 0.64) * 0.052), vec2<f32>(0.04), vec2<f32>(0.96));
        let d_core = length((uv - u.anchor) * aspect);
        let d1 = length((uv - c1) * aspect);
        let d2 = length((uv - c2) * aspect);
        let w1 = exp(-d1 * d1 / (0.18 * spread)) * (1.0 + beat * 0.55);
        let w2 = exp(-d2 * d2 / (0.28 * spread)) * (0.90 + beat * 0.35);
        // Bass-expanding concentric halo ring around the exact album cover!
        let ring_r = 0.22 + beat * 0.14 + sin(t * 1.1) * 0.025;
        let bass_ring = exp(-pow(d_core - ring_r, 2.0) / (0.014 * spread)) * (0.35 + beat * 0.95);
        let w3 = exp(-d_core * d_core / (0.46 * spread)) * 0.45 + bass_ring;
        return vec4<f32>(w1 + bass_ring * 0.55, w2, w3, clamp(w1 + w2 * 0.65 + bass_ring * 0.5, 0.12, 1.0));
    }

    if (u.blur_layout == 2u) {
        // DualDiagonal: gentle upper-left blur + animated cover-side blur on right
        let tl = vec2<f32>(0.15 + sin(t * 0.55) * 0.05, 0.16 + cos(t * 0.48) * 0.045);
        let rc = vec2<f32>(0.77 + cos(t * 0.62) * 0.055, 0.48 + sin(t * 0.58) * 0.06);
        let br = vec2<f32>(0.62 + sin(t * 0.40) * 0.06, 0.78 + cos(t * 0.44) * 0.04);
        let d_tl = length((uv - tl) * aspect);
        let d_rc = length((uv - rc) * aspect);
        let d_br = length((uv - br) * aspect);
        let w1 = exp(-d_rc * d_rc / (0.26 * spread));
        let w2 = exp(-d_tl * d_tl / (0.22 * spread)) * 0.92;
        let w3 = exp(-d_br * d_br / (0.32 * spread)) * 0.55;
        return vec4<f32>(w1 + w2 * 0.35, w2 + w1 * 0.25, w3, clamp(w1 + w2, 0.18, 1.0));
    }

    if (u.blur_layout == 3u) {
        // SplitStage: clean calm left side, deep animated blur blooming on the right
        let side_mask = smoothstep(0.32, 0.84, uv.x);
        let p1 = vec2<f32>(0.78 + sin(t * 0.6) * 0.06, 0.38 + cos(t * 0.5) * 0.07);
        let p2 = vec2<f32>(0.72 + cos(t * 0.5) * 0.07, 0.66 + sin(t * 0.65) * 0.06);
        let d1 = length((uv - p1) * aspect);
        let d2 = length((uv - p2) * aspect);
        let w1 = exp(-d1 * d1 / (0.32 * spread)) * side_mask;
        let w2 = exp(-d2 * d2 / (0.38 * spread)) * side_mask;
        let w3 = side_mask * (0.24 + beat * 0.18);
        return vec4<f32>(w1, w2, w3, clamp(side_mask * 0.95, 0.06, 1.0));
    }

    if (u.blur_layout == 4u) {
        // AmbientFrame: soft cinematic border vignette glow
        let edge_x = abs(uv.x - 0.5) * 2.0;
        let edge_y = abs(uv.y - 0.5) * 2.0;
        let border = smoothstep(0.36 / spread, 1.05, max(edge_x, edge_y));
        let wave1 = 0.5 + 0.5 * sin(uv.x * 4.0 + t * 0.8);
        let wave2 = 0.5 + 0.5 * cos(uv.y * 4.0 - t * 0.7);
        let w1 = border * wave1 * (0.8 + beat * 0.35);
        let w2 = border * wave2 * 0.85;
        let w3 = border * (1.0 - wave1 * 0.5) * 0.6;
        return vec4<f32>(w1, w2, w3, clamp(border * 0.95 + 0.15, 0.15, 1.0));
    }

    if (u.blur_layout == 5u) {
        // DockBloom: rising warm blur from bottom player dock
        let rise = exp(-pow(1.0 - uv.y, 2.0) / (0.22 * spread));
        let sway = 0.5 + 0.5 * sin((uv.x - 0.5) * 3.8 + t * 0.75);
        let w1 = rise * (0.65 + sway * 0.35) * (0.85 + beat * 0.35);
        let w2 = rise * (1.0 - sway * 0.45) * 0.78;
        let w3 = exp(-pow(1.0 - uv.y, 2.0) / (0.48 * spread)) * 0.35;
        return vec4<f32>(w1, w2, w3, clamp(rise, 0.15, 1.0));
    }

    if (u.blur_layout == 6u) {
        // DriftingOrbs: four freely gliding silk clouds reacting to music
        let o1 = vec2<f32>(0.5 + sin(t * 0.55) * 0.32, 0.5 + cos(t * 0.42) * 0.28);
        let o2 = vec2<f32>(0.5 + cos(t * 0.47 + 1.4) * 0.34, 0.5 + sin(t * 0.61) * 0.26);
        let o3 = vec2<f32>(0.5 + sin(t * 0.39 + 2.8) * 0.30, 0.5 + cos(t * 0.53 + 1.1) * 0.30);
        let d1 = length((uv - o1) * aspect);
        let d2 = length((uv - o2) * aspect);
        let d3 = length((uv - o3) * aspect);
        let w1 = exp(-d1 * d1 / (0.22 * spread));
        let w2 = exp(-d2 * d2 / (0.25 * spread));
        let w3 = exp(-d3 * d3 / (0.28 * spread));
        return vec4<f32>(w1, w2, w3, clamp(w1 + w2 + w3, 0.18, 1.0));
    }

    if (u.blur_layout == 7u) {
        // CustomAnchor: user-controlled X/Y position + subtle orbital breathing
        let orbit = vec2<f32>(sin(t * 0.7) * 0.035, cos(t * 0.55) * 0.035) * u.motion_speed;
        let c = clamp(u.anchor + orbit, vec2<f32>(0.02), vec2<f32>(0.98));
        let c_sec = clamp(vec2<f32>(1.0 - c.x, 1.0 - c.y) * 0.45 + c * 0.55, vec2<f32>(0.05), vec2<f32>(0.95));
        let d1 = length((uv - c) * aspect);
        let d2 = length((uv - c_sec) * aspect);
        let w1 = exp(-d1 * d1 / (0.24 * spread));
        let w2 = exp(-d2 * d2 / (0.36 * spread)) * 0.72;
        let w3 = exp(-d1 * d1 / (0.55 * spread)) * 0.45;
        return vec4<f32>(w1, w2, w3, clamp(w1 + w2 * 0.5, 0.12, 1.0));
    }

    if (u.blur_layout == 8u) {
        // FullscreenLyricsSplit: Living cover halo centered directly behind the album cover (u.anchor)
        // with bass-reactive expanding aura ring, sweeping light beams, and organic spatial blur!
        let delta = (uv - u.anchor) * aspect;
        let d_cover = length(delta);
        let ang = atan2(delta.y, delta.x);
        let left_zone = 1.0 - smoothstep(0.30, 0.56, uv.x);

        let wave_a = 0.5 + 0.5 * sin(uv.x * 5.2 + uv.y * 3.1 + t * 0.95);
        let wave_b = 0.5 + 0.5 * cos(uv.x * 3.7 - uv.y * 4.8 - t * 0.78);
        let dynamic_blur = clamp(0.18 + 0.82 * (wave_a * 0.58 + wave_b * 0.42), 0.14, 1.0);

        // Orbiting cover halo + bass-pulsing concentric aura ring + sweeping light beams
        let halo_core = exp(-d_cover * d_cover / (0.16 * spread)) * (1.0 + beat * 0.65);
        let ring_r = 0.24 + beat * 0.15 + 0.02 * sin(t * 1.4);
        let bass_ring = exp(-pow(d_cover - ring_r, 2.0) / 0.012) * (0.30 + beat * 1.15);
        let beams = (0.5 + 0.5 * sin(ang * 3.0 - t * 0.85)) * exp(-d_cover * d_cover / (0.30 * spread)) * (0.35 + beat * 0.55);

        let w1 = (halo_core + bass_ring * 0.85) * (0.45 + left_zone * 0.55);
        let w2 = (beams + left_zone * wave_b * 0.35) * (0.75 + beat * 0.45);
        let w3 = bass_ring * 0.65 + (1.0 - left_zone) * 0.12;
        return vec4<f32>(w1, w2, w3, dynamic_blur);
    }

    // 0 = FullCanvas: balanced smooth full-window ambient field
    let p1 = vec2<f32>(0.24 + sin(t * 0.55) * 0.09, 0.24 + cos(t * 0.45) * 0.08);
    let p2 = vec2<f32>(0.78 + cos(t * 0.50) * 0.09, 0.34 + sin(t * 0.62) * 0.08);
    let p3 = vec2<f32>(0.50 + sin(t * 0.40) * 0.11, 0.80 + cos(t * 0.52) * 0.07);
    let d1 = length((uv - p1) * aspect);
    let d2 = length((uv - p2) * aspect);
    let d3 = length((uv - p3) * aspect);
    let w1 = exp(-d1 * d1 / (0.36 * spread));
    let w2 = exp(-d2 * d2 / (0.44 * spread));
    let w3 = exp(-d3 * d3 / (0.50 * spread));
    return vec4<f32>(w1, w2, w3, 1.0);
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let field = evaluate_layout_field(in.uv);
    let beat_boost = 1.0 + u.audio_energy * u.music_reactivity * 0.35;
    let glow_gain = mix(0.24, 0.54, u.glass_mix) * beat_boost;

    var color: vec3<f32>;

    if (u.has_wallpaper > 0.5) {
        if (u.blur_layout == 8u) {
            // Fullscreen Lyrics living split backdrop:
            // Left stage (uv.x < 0.44) = animated spatially-varying album cover blur,
            // strictly mode-balanced so Dark Mode is ALWAYS rich dark & Light Mode is ALWAYS airy pastel frosted!
            // Right lyrics stage (uv.x >= 0.44) = 100% pure Light/Dark surface for razor-sharp legibility!
            let left_mask = 1.0 - smoothstep(0.26, 0.44, in.uv.x);
            let local_blur = clamp(0.20 + field.w * 0.80, 0.16, 1.0);
            let wp = sample_blurred_wallpaper(in.uv, local_blur);
            let surf_luma = dot(u.surface_color.rgb, vec3<f32>(0.299, 0.587, 0.114));
            var left_tinted: vec3<f32>;
            if (surf_luma > 0.55) {
                // Light Mode: dreamy luminous pastel frosted wash — even pitch-black covers stay bright & readable!
                let lifted = mix(wp, vec3<f32>(1.0, 1.0, 1.0), 0.42);
                left_tinted = mix(lifted, u.surface_color.rgb, 0.46);
            } else {
                // Dark Mode: rich deep velvet cover wash — even bright B&W covers stay moody & crisp under white text!
                let moody = wp * 0.48;
                left_tinted = mix(moody, u.surface_color.rgb, 0.42);
            }
            color = mix(u.surface_color.rgb, left_tinted, left_mask);
            // Bass-reactive cover halo + sweeping light caustics centered on the album cover!
            let halo_gain = select(0.30, 0.18, surf_luma > 0.55);
            color = mix(color, u.primary_color.rgb, clamp(field.x * halo_gain * beat_boost, 0.0, 0.34));
            color = mix(color, u.secondary_color.rgb, clamp(field.y * halo_gain * 0.72, 0.0, 0.22));
            color = mix(color, u.tertiary_color.rgb, clamp(field.z * halo_gain * 0.65, 0.0, 0.18));
        } else {
            let spatial_blur = u.blur_intensity * mix(0.22, 1.0, field.w);
            let wp = sample_blurred_wallpaper(in.uv, spatial_blur);
            let scrim = clamp(u.darkness, 0.0, 0.94);
            color = mix(wp, u.surface_color.rgb * 0.72, scrim);
            // Subtle reactive color mist layered gently on top of wallpaper
            color = mix(color, u.primary_color.rgb, clamp(field.x * glow_gain * 0.32, 0.0, 0.30));
            color = mix(color, u.secondary_color.rgb, clamp(field.y * glow_gain * 0.24, 0.0, 0.24));
        }
    } else {
        if (u.blur_layout == 8u) {
            let left_mask = 1.0 - smoothstep(0.26, 0.44, in.uv.x);
            var left_col = u.surface_color.rgb;
            left_col = mix(left_col, u.primary_color.rgb, clamp(field.x * 0.56 * beat_boost, 0.0, 0.62));
            left_col = mix(left_col, u.secondary_color.rgb, clamp(field.y * 0.42, 0.0, 0.48));
            color = mix(u.surface_color.rgb, left_col, left_mask);
        } else {
            var col = u.surface_color.rgb;
            col = mix(col, u.primary_color.rgb, clamp(field.x * glow_gain, 0.0, 0.62));
            col = mix(col, u.secondary_color.rgb, clamp(field.y * glow_gain * 0.85, 0.0, 0.50));
            col = mix(col, u.tertiary_color.rgb, clamp(field.z * glow_gain * 0.72, 0.0, 0.42));
            let scrim = clamp(u.darkness * 0.40, 0.0, 0.56);
            color = mix(col, u.surface_color.rgb, scrim);
        }
    }

    let dither = (hash12(in.uv * u.resolution + vec2<f32>(u.time * 13.0, 0.0)) - 0.5) / 255.0;
    color = clamp(color + vec3<f32>(dither), vec3<f32>(0.0), vec3<f32>(1.0));

    return vec4<f32>(color, 1.0);
}
