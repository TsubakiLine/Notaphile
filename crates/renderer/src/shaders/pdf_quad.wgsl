struct CameraUniform {
    camera_pos: vec2<f32>,
    viewport_px: vec2<f32>,
    zoom_density: f32,
    _pad0: f32,
    _pad1: vec2<f32>,
};

@group(0) @binding(0)
var<uniform> cam: CameraUniform;

@group(1) @binding(0)
var page_tex: texture_2d<f32>;

@group(1) @binding(1)
var page_samp: sampler;

struct PdfVertexIn {
    @location(0) pos_world: vec2<f32>,
    @location(1) uv: vec2<f32>,
};

struct VertexOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(v: PdfVertexIn) -> VertexOut {
    let screen_px = (v.pos_world - cam.camera_pos) * cam.zoom_density;
    let ndc_x = (screen_px.x / cam.viewport_px.x) * 2.0 - 1.0;
    let ndc_y = 1.0 - (screen_px.y / cam.viewport_px.y) * 2.0;

    var out: VertexOut;
    out.clip_pos = vec4<f32>(ndc_x, ndc_y, 0.0, 1.0);
    out.uv = v.uv;
    return out;
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    return textureSample(page_tex, page_samp, in.uv);
}
