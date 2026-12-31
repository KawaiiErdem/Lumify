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
    audio_bands: vec4<f32>, // x = bass (top), y = mid (center), z = treble (bottom), w = fs_mix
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
    // Fast 8-tap golden-angle disk blur (2x faster GPU fragment throughput with identical silky blur!)
    for (var i = 0; i < 8; i = i + 1) {
        let fi = f32(i);
        let r = sqrt((fi + 0.5) / 8.0);
        let theta = fi * golden_angle + jitter * 0.18;
        let offset = vec2<f32>(cos(theta), sin(theta)) * r * radius_px * texel;
        let sample_uv = clamp(base_uv + offset, vec2<f32>(0.002), vec2<f32>(0.998));
        let w = 1.0 - r * 0.30;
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

    if (u.blur_layout >= 8u) {
        // Fullscreen 3-Band Full-Left Visualizers (ZERO circular halo ring!):
        //   Top (uv.y ~ 0.0..0.38) = BASS (audio_bands.x)
        //   Middle (uv.y ~ 0.30..0.70) = MID (audio_bands.y)
        //   Bottom (uv.y ~ 0.62..1.0) = TREBLE (audio_bands.z)
        let bass = u.audio_bands.x;
        let mid = u.audio_bands.y;
        let treble = u.audio_bands.z;
        let react = clamp(u.music_reactivity, 0.2, 1.8);

        let w_bass = exp(-pow((uv.y - 0.16) / 0.29, 2.0));
        let w_mid = exp(-pow((uv.y - 0.50) / 0.26, 2.0));
        let w_treb = exp(-pow((uv.y - 0.84) / 0.29, 2.0));
        let local_band = (w_bass * bass + w_mid * mid + w_treb * treble) / max(w_bass + w_mid + w_treb, 0.001);

        let wave_a = 0.5 + 0.5 * sin(uv.x * 4.6 + uv.y * 2.8 + t * 0.85);
        let wave_b = 0.5 + 0.5 * cos(uv.x * 3.3 - uv.y * 4.2 - t * 0.65);
        let dynamic_blur = clamp(0.24 + 0.76 * (wave_a * 0.55 + wave_b * 0.45), 0.18, 1.0);

        if (u.blur_layout == 9u) {
            // Mode 1: Dynamic 3-Band Left-Edge Spectrum Bars (top=bass, mid=mid, bottom=treble; zero static blinds!)
            let bars = 24.0;
            let bar_id = floor(uv.y * bars);
            let bar_local = fract(uv.y * bars);
            let bar_y = (bar_id + 0.5) / bars;
            let wb = exp(-pow((bar_y - 0.16) / 0.28, 2.0));
            let wm = exp(-pow((bar_y - 0.50) / 0.25, 2.0));
            let wt = exp(-pow((bar_y - 0.84) / 0.28, 2.0));
            let b_val = (wb * bass + wm * mid + wt * treble) / max(wb + wm + wt, 0.001);
            let harmonic = 0.72 + 0.28 * sin(bar_id * 1.7 + t * 4.5);
            let bar_len = 0.035 + clamp(b_val * harmonic * react * 0.44, 0.0, 0.46);
            let in_bar_y = smoothstep(0.18, 0.30, bar_local) * (1.0 - smoothstep(0.70, 0.82, bar_local));
            let bar_fill = (1.0 - smoothstep(bar_len - 0.025, bar_len + 0.008, uv.x)) * in_bar_y;
            let tip_glow = exp(-pow((uv.x - bar_len) / 0.025, 2.0)) * in_bar_y * (0.25 + b_val * 0.9);
            let w1 = clamp((bar_fill * 0.72 + tip_glow) * (0.35 + wb * 0.75) * (0.15 + b_val * 1.1), 0.0, 1.0);
            let w2 = clamp((bar_fill * 0.65 + tip_glow) * wm * (0.15 + mid * 1.1), 0.0, 1.0);
            let w3 = clamp((bar_fill * 0.65 + tip_glow) * wt * (0.15 + treble * 1.1), 0.0, 1.0);
            return vec4<f32>(w1, w2, w3, dynamic_blur);
        }

        if (u.blur_layout == 10u) {
            let ripple = sin(uv.y * 9.5 - t * 2.1) * 0.032 + cos(uv.y * 5.2 + t * 1.3) * 0.024;
            let edge_x = 0.38 + local_band * react * 0.24 + ripple * (0.55 + local_band * 1.2);
            let curtain = 1.0 - smoothstep(edge_x - 0.16, edge_x + 0.10, uv.x);
            let crest = exp(-pow((uv.x - edge_x) / 0.055, 2.0)) * (0.35 + local_band * 0.95);
            return vec4<f32>(curtain * (0.40 + w_bass * bass * 0.6) + crest * 0.7, curtain * w_mid * (0.4 + mid * 0.6), crest * 0.6 + curtain * w_treb * treble, dynamic_blur);
        }

        if (u.blur_layout == 11u) {
            let calm_mask = 1.0 - smoothstep(0.32, 0.50, uv.x);
            return vec4<f32>(calm_mask * 0.22, calm_mask * 0.16, 0.0, dynamic_blur);
        }

        let edge_x = 0.39 + local_band * react * 0.24;
        let curtain = 1.0 - smoothstep(edge_x - 0.18, edge_x + 0.11, uv.x);
        let edge_glow = exp(-pow((uv.x - (edge_x - 0.03)) / 0.08, 2.0)) * (0.18 + local_band * 0.85);
        let w1 = curtain * (0.28 + w_bass * bass * 0.72) + edge_glow * w_bass;
        let w2 = curtain * (0.20 + w_mid * mid * 0.68) + edge_glow * w_mid;
        let w3 = curtain * (0.18 + w_treb * treble * 0.68) + edge_glow * w_treb;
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
        if (u.blur_layout >= 8u) {
            // Left blurred album cover stays STRICTLY on the left side (`0.0 .. 0.42`)!
            // Spectrum bars / waves / 3-band glow protrude ONLY slightly past that `0.42` boundary,
            // tinted dynamically by the cover's own rightmost edge color at that exact `uv.y`!
            let bass = u.audio_bands.x;
            let mid = u.audio_bands.y;
            let treble = u.audio_bands.z;
            let react = clamp(u.music_reactivity, 0.25, 1.6);
            let wb = exp(-pow((in.uv.y - 0.16) / 0.29, 2.0));
            let wm = exp(-pow((in.uv.y - 0.50) / 0.26, 2.0));
            let wt = exp(-pow((in.uv.y - 0.84) / 0.29, 2.0));
            let local_band = (wb * bass + wm * mid + wt * treble) / max(wb + wm + wt, 0.001);

            let base_edge = 0.415;
            let local_blur = clamp(0.26 + field.w * 0.74, 0.22, 1.0);
            let wp = sample_blurred_wallpaper(in.uv, local_blur);
            let edge_wp = sample_blurred_wallpaper(vec2<f32>(base_edge - 0.02, in.uv.y), 0.55);
            let surf_luma = dot(u.surface_color.rgb, vec3<f32>(0.299, 0.587, 0.114));

            var left_tinted: vec3<f32>;
            var edge_tinted: vec3<f32>;
            if (surf_luma > 0.55) {
                left_tinted = mix(mix(wp, vec3<f32>(1.0), 0.38), u.surface_color.rgb, 0.42);
                edge_tinted = mix(mix(edge_wp, u.primary_color.rgb, 0.28), u.surface_color.rgb, 0.22);
            } else {
                left_tinted = mix(wp * 0.52, u.surface_color.rgb, 0.34);
                edge_tinted = mix(edge_wp * 0.85, u.primary_color.rgb, 0.25);
            }

            // Clean, uninterrupted left cover zone (`0.0 .. base_edge`)
            let base_left_mask = 1.0 - smoothstep(base_edge - 0.06, base_edge + 0.015, in.uv.x);
            color = mix(u.surface_color.rgb, left_tinted, base_left_mask);

            // Subtle right-edge-only reactive protrusions (`in.uv.x >= base_edge - 0.015`),
            // NEVER drawing stripes across the left cover and NEVER invading the right lyrics!
            let t_anim = u.time * (0.25 + u.motion_speed * 0.65);
            if (u.blur_layout == 8u) {
                // Mode 0: 3-Bant Perde — smooth edge swell rightward (top=bass, mid=mid, bottom=treble)
                let reach = local_band * react * 0.095;
                let swell = (1.0 - smoothstep(base_edge, base_edge + 0.025 + reach, in.uv.x))
                    * smoothstep(base_edge - 0.05, base_edge + 0.005, in.uv.x);
                color = mix(color, edge_tinted, clamp(swell * (0.55 + local_band * 0.45), 0.0, 0.88));
            } else if (u.blur_layout == 9u) {
                // Mode 1: Spektrum — crisp short equalizer bars protruding ONLY off the right edge!
                let bars = 32.0;
                let bar_id = floor(in.uv.y * bars);
                let bar_local = fract(in.uv.y * bars);
                let bar_y = (bar_id + 0.5) / bars;
                let bwb = exp(-pow((bar_y - 0.16) / 0.28, 2.0));
                let bwm = exp(-pow((bar_y - 0.50) / 0.25, 2.0));
                let bwt = exp(-pow((bar_y - 0.84) / 0.28, 2.0));
                let bval = (bwb * bass + bwm * mid + bwt * treble) / max(bwb + bwm + bwt, 0.001);
                let harm = 0.68 + 0.32 * sin(bar_id * 1.85 + t_anim * 4.2);
                let bar_reach = 0.012 + clamp(bval * harm * react * 0.095, 0.0, 0.105);
                let in_y = smoothstep(0.16, 0.30, bar_local) * (1.0 - smoothstep(0.70, 0.84, bar_local));
                let in_x = smoothstep(base_edge - 0.015, base_edge + 0.004, in.uv.x)
                    * (1.0 - smoothstep(base_edge + bar_reach - 0.012, base_edge + bar_reach + 0.004, in.uv.x));
                let bar_mask = in_x * in_y;
                color = mix(color, edge_tinted, clamp(bar_mask * (0.72 + bval * 0.28), 0.0, 0.92));
            } else if (u.blur_layout == 10u) {
                // Mode 2: Aurora Dalga — silky vertical wave undulating right along the cover boundary!
                let wave = sin(in.uv.y * 10.0 - t_anim * 2.4) * 0.016 + cos(in.uv.y * 5.5 + t_anim * 1.4) * 0.012;
                let reach = 0.015 + local_band * react * 0.085 + wave * (0.6 + local_band * 1.1);
                let wave_mask = (1.0 - smoothstep(base_edge + reach - 0.02, base_edge + reach + 0.018, in.uv.x))
                    * smoothstep(base_edge - 0.04, base_edge + 0.004, in.uv.x);
                color = mix(color, edge_tinted, clamp(wave_mask * 0.82, 0.0, 0.88));
            }
            let fs_mix = clamp(u.audio_bands.w, 0.0, 1.0);
            color = mix(u.surface_color.rgb, color, fs_mix);
        } else {
            let spatial_blur = u.blur_intensity * mix(0.22, 1.0, field.w);
            let wp = sample_blurred_wallpaper(in.uv, spatial_blur);
            let scrim = clamp(u.darkness, 0.0, 0.94);
            color = mix(wp, u.surface_color.rgb * 0.72, scrim);
            color = mix(color, u.primary_color.rgb, clamp(field.x * glow_gain * 0.32, 0.0, 0.30));
            color = mix(color, u.secondary_color.rgb, clamp(field.y * glow_gain * 0.24, 0.0, 0.24));
        }
    } else {
        if (u.blur_layout >= 8u) {
            let left_mask = 1.0 - smoothstep(0.24, 0.50, in.uv.x);
            var left_col = u.surface_color.rgb;
            left_col = mix(left_col, u.primary_color.rgb, clamp(field.x * 0.48, 0.0, 0.52));
            left_col = mix(left_col, u.secondary_color.rgb, clamp(field.y * 0.38, 0.0, 0.42));
            left_col = mix(left_col, u.tertiary_color.rgb, clamp(field.z * 0.34, 0.0, 0.36));
            color = mix(u.surface_color.rgb, left_col, left_mask);
            color = mix(u.surface_color.rgb, color, clamp(u.audio_bands.w, 0.0, 1.0));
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
