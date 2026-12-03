import bevy_pbr::render::mesh_view_bindings::view;

struct StarfieldUniforms {
    brightness: f32,
    size_scale: f32,
    /// Dynamic conversion factor: `10.0 / camera_radius_ly` (maps true ly -> GPU units)
    ly_to_gpu: f32,
    /// Camera focus position in light-years (subtracted in world space for floating origin)
    focus_ly_x: f32,
    focus_ly_y: f32,
    focus_ly_z: f32,
    /// Camera position in light-years (for accurate inverse-square apparent magnitude)
    cam_ly_x: f32,
    cam_ly_y: f32,
    cam_ly_z: f32,
    _pad0: f32,
    _pad1: f32,
    _pad2: f32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0)
var<uniform> params: StarfieldUniforms;

struct StarVertexInput {
    @location(0) position: vec3<f32>,
    @location(1) star_info: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec4<f32>,
}

struct StarVertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec3<f32>,
    @location(2) hdr_gain: f32,
    @location(3) spike_strength: f32,
}

const LY_PER_PC: f32 = 3.2615637;
const MAX_STAR_GPU_DIST: f32 = 4200.0;

@vertex
fn vertex(in: StarVertexInput) -> StarVertexOutput {
    var out: StarVertexOutput;

    let focus_ly = vec3<f32>(params.focus_ly_x, params.focus_ly_y, params.focus_ly_z);
    let cam_ly = vec3<f32>(params.cam_ly_x, params.cam_ly_y, params.cam_ly_z);

    let rel_focus_ly = in.position - focus_ly;
    let rel_cam_ly = in.position - cam_ly;
    let dist_ly = length(rel_cam_ly);

    // Smoothly fade out the 2D optical billboard right as the true 3D boiling photosphere takes over (< 0.004 ly)
    let billboard_fade = smoothstep(0.00035, 0.0045, dist_ly);
    if billboard_fade <= 0.001 {
        out.clip_position = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        out.uv = in.uv;
        out.color = vec3<f32>(0.0);
        out.hdr_gain = 0.0;
        out.spike_strength = 0.0;
        return out;
    }

    // Continuous floating-origin GPU placement: exact 3D parallax at ly scale,
    // smoothly clamps far stars onto the 4200-unit celestial shell when zoomed to AU/km scale!
    let focus_dist_ly = length(rel_focus_ly);
    var star_gpu: vec3<f32>;
    if focus_dist_ly > 1e-7 {
        let gpu_dist = min(focus_dist_ly * params.ly_to_gpu, MAX_STAR_GPU_DIST);
        star_gpu = (rel_focus_ly / focus_dist_ly) * gpu_dist;
    } else {
        star_gpu = vec3<f32>(0.0);
    }

    let clip_center = view.clip_from_world * vec4<f32>(star_gpu, 1.0);
    if clip_center.w <= 0.001 {
        out.clip_position = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        out.uv = in.uv;
        out.color = vec3<f32>(0.0);
        out.hdr_gain = 0.0;
        out.spike_strength = 0.0;
        return out;
    }

    let encoded_absmag = in.star_info.x;
    var apparent_mag: f32;
    if encoded_absmag > 50.0 {
        apparent_mag = encoded_absmag - 100.0;
    } else {
        let dist_pc = max(dist_ly / LY_PER_PC, 0.002);
        apparent_mag = encoded_absmag + 5.0 * (log2(dist_pc) / log2(10.0) - 1.0);
    }

    let raw_mag_norm = max((10.2 - apparent_mag) / 12.2, 0.0);
    if raw_mag_norm <= 0.015 {
        out.clip_position = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        out.uv = in.uv;
        out.color = vec3<f32>(0.0);
        out.hdr_gain = 0.0;
        out.spike_strength = 0.0;
        return out;
    }

    // Soft shoulder above 0.95: keeps normal stars identical while preventing ultra-close
    // stars (< 0.2 ly) from inflating into an oversized disc before the 3D star rig takes over.
    let mag_norm = select(
        raw_mag_norm,
        0.95 + 0.16 * tanh((raw_mag_norm - 0.95) * 1.4),
        raw_mag_norm > 0.95
    );

    let px_radius = (1.7 + 36.0 * pow(mag_norm, 2.6)) * params.size_scale;
    let ndc_offset = (in.uv * px_radius * 2.0) / max(view.viewport.zw, vec2<f32>(1.0, 1.0));

    out.clip_position = vec4<f32>(
        clip_center.x + ndc_offset.x * clip_center.w,
        clip_center.y + ndc_offset.y * clip_center.w,
        clip_center.z,
        clip_center.w,
    );
    out.uv = in.uv;
    out.color = in.color.rgb;
    out.hdr_gain = (0.24 + 9.2 * pow(mag_norm, 2.2)) * params.brightness * billboard_fade;
    out.spike_strength = smoothstep(0.58, 0.98, mag_norm);
    return out;
}

@fragment
fn fragment(in: StarVertexOutput) -> @location(0) vec4<f32> {
    let r = length(in.uv);
    if r > 1.0 {
        discard;
    }

    // Quadratic smooth window guarantees zero hard circular edge even at high HDR gain
    let edge = smoothstep(1.0, 0.10, r);
    let edge_fade = edge * edge;
    let core = exp(-r * r * 54.0);
    let inner_glow = exp(-r * 6.2) * edge_fade;
    let outer_halo = 0.18 / (1.0 + pow(r * 5.8, 2.35)) * edge_fade;

    let ax = abs(in.uv.x);
    let ay = abs(in.uv.y);
    let spike_h = exp(-ay * 38.0) * exp(-ax * 3.4);
    let spike_v = exp(-ax * 38.0) * exp(-ay * 3.4);
    let spikes = (spike_h + spike_v) * 0.36 * in.spike_strength * edge_fade;

    let white_core = vec3<f32>(1.0, 0.99, 0.97);
    let spectral_halo = in.color * (inner_glow * 0.80 + outer_halo + spikes);
    let final_rgb = (spectral_halo + mix(in.color, white_core, 0.80) * core * 1.65) * in.hdr_gain;

    // Premultiplied additive blending in Bevy PBR: alpha = 0.0 -> pure light addition
    return vec4<f32>(final_rgb, 0.0);
}
