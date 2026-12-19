struct CameraUniform {
    camera_pos: vec2<f32>,
    viewport_px: vec2<f32>,
    zoom_density: f32,
    _pad0: f32,
    _pad1: vec2<f32>,
};

@group(0) @binding(0)
var<uniform> cam: CameraUniform;

struct VertexIn {
    @location(0) pos_world: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) edge_dist: f32,
    @location(3) brush_kind: f32,
};

struct VertexOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) edge_dist: f32,
    @location(2) world_pos: vec2<f32>,
    @location(3) @interpolate(flat) brush_kind: f32,
};

@vertex
fn vs_main(in: VertexIn) -> VertexOut {
    let screen_px = (in.pos_world - cam.camera_pos) * cam.zoom_density;
    let ndc_x = (screen_px.x / cam.viewport_px.x) * 2.0 - 1.0;
    let ndc_y = 1.0 - (screen_px.y / cam.viewport_px.y) * 2.0;

    var out: VertexOut;
    out.clip_pos = vec4<f32>(ndc_x, ndc_y, 0.0, 1.0);
    out.color = in.color;
    out.edge_dist = in.edge_dist;
    out.world_pos = in.pos_world;
    out.brush_kind = in.brush_kind;
    return out;
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    // 2.0 = flat translucent shape interior fill
    if (in.brush_kind > 1.5 && in.brush_kind < 2.5) {
        return in.color;
    }

    // 4.0 = soft radial feathered airbrush spray
    if (in.brush_kind > 3.5) {
        let d = clamp(abs(in.edge_dist), 0.0, 1.0);
        let soft = pow(1.0 - d, 2.15);
        let cell = floor(in.world_pos * 3.8);
        let speck = fract(sin(dot(cell, vec2<f32>(37.1, 91.7))) * 29431.41);
        let mist = mix(0.82, 1.0, speck);
        let alpha = in.color.a * soft * mist;
        if (alpha <= 0.002) {
            discard;
        }
        return vec4<f32>(in.color.rgb, alpha);
    }

    let aa = clamp(fwidth(in.edge_dist) * 1.15, 0.025, 0.42);
    let coverage = 1.0 - smoothstep(1.0 - aa, 1.0, abs(in.edge_dist));
    var alpha = in.color.a * coverage;

    // 3.0 = coarse charcoal / sumi bristle edge texture
    if (in.brush_kind > 2.5) {
        let cell = floor(in.world_pos * 1.45);
        let noise = fract(sin(dot(cell, vec2<f32>(17.13, 63.71))) * 31942.81);
        let edge = abs(in.edge_dist);
        let grain = mix(0.28, 1.0, smoothstep(0.18 + 0.35 * edge, 0.92, noise));
        alpha *= grain * (1.0 - 0.25 * edge);
    } else if (in.brush_kind > 0.5) {
        // 1.0 = graphite pencil paper-tooth texture
        let cell = floor(in.world_pos * 2.6);
        let noise = fract(sin(dot(cell, vec2<f32>(12.9898, 78.233))) * 43758.5453);
        let tooth = mix(0.42, 1.0, smoothstep(0.12, 0.88, noise));
        let core_fade = 1.0 - 0.30 * abs(in.edge_dist);
        alpha *= tooth * core_fade;
    }

    if (alpha <= 0.002) {
        discard;
    }
    return vec4<f32>(in.color.rgb, alpha);
}
