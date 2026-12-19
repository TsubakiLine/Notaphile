struct CameraUniform {
    camera_pos: vec2<f32>,
    viewport_px: vec2<f32>,
    zoom_density: f32,
    _pad0: f32,
    _pad1: vec2<f32>,
};

@group(0) @binding(0)
var<uniform> cam: CameraUniform;

struct PageInstance {
    @location(0) page_min: vec2<f32>,
    @location(1) page_size: vec2<f32>,
    @location(2) fill_color: vec4<f32>,
    @location(3) rule_color: vec4<f32>,
    @location(4) margin_color: vec4<f32>,
    @location(5) template_kind: u32,
    @location(6) spacing_pt: f32,
};

struct VertexOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) local_pt: vec2<f32>,
    @location(1) page_size: vec2<f32>,
    @location(2) fill_color: vec4<f32>,
    @location(3) rule_color: vec4<f32>,
    @location(4) margin_color: vec4<f32>,
    @location(5) @interpolate(flat) template_kind: u32,
    @location(6) spacing_pt: f32,
};

@vertex
fn vs_main(
    @builtin(vertex_index) vid: u32,
    inst: PageInstance,
) -> VertexOut {
    // Expand quad by 14pt on all sides for soft analytical drop shadow.
    let pad = 14.0;
    var uv = vec2<f32>(0.0, 0.0);
    switch vid {
        case 0u: { uv = vec2<f32>(0.0, 0.0); }
        case 1u: { uv = vec2<f32>(1.0, 0.0); }
        case 2u: { uv = vec2<f32>(0.0, 1.0); }
        case 3u: { uv = vec2<f32>(0.0, 1.0); }
        case 4u: { uv = vec2<f32>(1.0, 0.0); }
        default: { uv = vec2<f32>(1.0, 1.0); }
    }

    let local_pt = mix(vec2<f32>(-pad, -pad), inst.page_size + vec2<f32>(pad, pad), uv);
    let world_pt = inst.page_min + local_pt;
    let screen_px = (world_pt - cam.camera_pos) * cam.zoom_density;

    let ndc_x = (screen_px.x / cam.viewport_px.x) * 2.0 - 1.0;
    let ndc_y = 1.0 - (screen_px.y / cam.viewport_px.y) * 2.0;

    var out: VertexOut;
    out.clip_pos = vec4<f32>(ndc_x, ndc_y, 0.0, 1.0);
    out.local_pt = local_pt;
    out.page_size = inst.page_size;
    out.fill_color = inst.fill_color;
    out.rule_color = inst.rule_color;
    out.margin_color = inst.margin_color;
    out.template_kind = inst.template_kind;
    out.spacing_pt = inst.spacing_pt;
    return out;
}

fn line_coverage(dist: f32, half_width: f32, aa: f32) -> f32 {
    return 1.0 - smoothstep(half_width - aa, half_width + aa, dist);
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let p = in.local_pt;
    let sz = in.page_size;
    let px_per_pt = max(cam.zoom_density, 0.05);
    let pt_per_px = 1.0 / px_per_pt;

    // Outside page bounds -> analytical soft drop shadow.
    if (p.x < 0.0 || p.y < 0.0 || p.x > sz.x || p.y > sz.y) {
        let clamped = clamp(p - vec2<f32>(0.0, 2.5), vec2<f32>(0.0, 0.0), sz);
        let d = length(p - vec2<f32>(0.0, 2.5) - clamped);
        let shadow_alpha = 0.16 * exp(-d * 0.24);
        if (shadow_alpha < 0.002) {
            discard;
        }
        return vec4<f32>(0.0, 0.0, 0.0, shadow_alpha);
    }

    var color = in.fill_color.rgb;
    let aa = pt_per_px * 0.85;
    let line_hw = max(0.38, pt_per_px * 0.52);

    // Subtle 1px outer page border.
    let edge_dist = min(min(p.x, sz.x - p.x), min(p.y, sz.y - p.y));
    let border_cov = line_coverage(edge_dist, pt_per_px * 0.65, aa);

    let sp = max(in.spacing_pt, 6.0);

    // 1 = Lined
    if (in.template_kind == 1u) {
        let top_header = 60.0;
        if (p.y >= top_header - sp * 0.1) {
            let phase = abs(fract((p.y - top_header) / sp + 0.5) - 0.5) * sp;
            let cov = line_coverage(phase, line_hw, aa);
            color = mix(color, in.rule_color.rgb, cov);
        }
        let margin_x = 64.0;
        let m_cov = line_coverage(abs(p.x - margin_x), line_hw * 1.15, aa);
        color = mix(color, in.margin_color.rgb, m_cov * 0.85);
    }
    // 2 = Grid
    else if (in.template_kind == 2u) {
        let gx = abs(fract(p.x / sp + 0.5) - 0.5) * sp;
        let gy = abs(fract(p.y / sp + 0.5) - 0.5) * sp;
        let cov = max(line_coverage(gx, line_hw * 0.9, aa), line_coverage(gy, line_hw * 0.9, aa));
        color = mix(color, in.rule_color.rgb, cov * 0.9);
    }
    // 3 = Dotted
    else if (in.template_kind == 3u) {
        let gx = (fract(p.x / sp + 0.5) - 0.5) * sp;
        let gy = (fract(p.y / sp + 0.5) - 0.5) * sp;
        let dist = length(vec2<f32>(gx, gy));
        let dot_r = max(0.85, pt_per_px * 0.85);
        let cov = 1.0 - smoothstep(dot_r - aa, dot_r + aa, dist);
        if (p.x > sp * 0.4 && p.x < sz.x - sp * 0.4 && p.y > sp * 0.4 && p.y < sz.y - sp * 0.4) {
            color = mix(color, in.rule_color.rgb, cov);
        }
    }
    // 4 = Cornell
    else if (in.template_kind == 4u) {
        let header_y = 72.0;
        let summary_y = sz.y - 110.0;
        let cue_x = 165.0;

        if (p.y >= header_y && p.y <= summary_y) {
            let phase = abs(fract((p.y - header_y) / sp + 0.5) - 0.5) * sp;
            let cov = line_coverage(phase, line_hw, aa);
            color = mix(color, in.rule_color.rgb, cov);
        }

        let h_cov = line_coverage(abs(p.y - header_y), line_hw * 1.3, aa);
        let s_cov = line_coverage(abs(p.y - summary_y), line_hw * 1.3, aa);
        var v_cov = 0.0;
        if (p.y >= header_y && p.y <= summary_y) {
            v_cov = line_coverage(abs(p.x - cue_x), line_hw * 1.3, aa);
        }
        let cornell_cov = max(max(h_cov, s_cov), v_cov);
        color = mix(color, in.margin_color.rgb, cornell_cov * 0.9);
    }

    color = mix(color, in.rule_color.rgb * 0.88, border_cov * 0.65);
    return vec4<f32>(color, 1.0);
}
