import bevy_pbr::render::mesh_view_bindings::view;

struct StarfieldUniforms {
    brightness: f32,
    size_scale: f32,
    skybox_mode: f32,
    system_origin_x: f32,
    system_origin_y: f32,
    system_origin_z: f32,
    _pad0: f32,
    _pad1: f32,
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

@vertex
fn vertex(in: StarVertexInput) -> StarVertexOutput {
    var out: StarVertexOutput;

    var star_world = in.position;
    var dist_ly: f32;

    if params.skybox_mode > 0.5 {
        let origin = vec3<f32>(params.system_origin_x, params.system_origin_y, params.system_origin_z);
        let rel = in.position - origin;
        dist_ly = length(rel);
        if dist_ly < 0.0005 {
            out.clip_position = vec4<f32>(2.0, 2.0, 2.0, 1.0);
            out.uv = in.uv;
            out.color = vec3<f32>(0.0);
            out.hdr_gain = 0.0;
            out.spike_strength = 0.0;
            return out;
        }
        let dir = rel / dist_ly;
        star_world = view.world_position + dir * 4200.0;
    } else {
        dist_ly = length(in.position - view.world_position);
    }

    let clip_center = view.clip_from_world * vec4<f32>(star_world, 1.0);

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
        let dist_pc = max(dist_ly / LY_PER_PC, 0.015);
        apparent_mag = encoded_absmag + 5.0 * (log2(dist_pc) / log2(10.0) - 1.0);
    }

    // Broad cinematic photometric curve: shows rich diamond starfield + dazzling bright beacons
    let mag_norm = clamp((10.5 - apparent_mag) / 12.2, 0.0, 1.4);

    if mag_norm <= 0.015 {
        out.clip_position = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        out.uv = in.uv;
        out.color = vec3<f32>(0.0);
        out.hdr_gain = 0.0;
        out.spike_strength = 0.0;
        return out;
    }

    // Crisp pinpoint stars with lush optical halo on luminous giants & close stars
    let px_radius = (1.8 + 42.0 * pow(mag_norm, 2.7)) * params.size_scale;
    let ndc_offset = (in.uv * px_radius * 2.0) / max(view.viewport.zw, vec2<f32>(1.0, 1.0));

    out.clip_position = vec4<f32>(
        clip_center.x + ndc_offset.x * clip_center.w,
        clip_center.y + ndc_offset.y * clip_center.w,
        clip_center.z,
        clip_center.w,
    );
    out.uv = in.uv;
    out.color = in.color.rgb;
    out.hdr_gain = (0.28 + 11.5 * pow(mag_norm, 2.2)) * params.brightness;
    out.spike_strength = smoothstep(0.56, 0.98, mag_norm);
    return out;
}

@fragment
fn fragment(in: StarVertexOutput) -> @location(0) vec4<f32> {
    let r = length(in.uv);
    if r > 1.0 {
        discard;
    }

    let edge_fade = smoothstep(1.0, 0.18, r);
    // Blazing incandescent white-hot stellar core
    let core = exp(-r * r * 52.0);
    // Vivid spectral Airy halo
    let inner_glow = exp(-r * 5.2);
    // Silky atmospheric/optical wide scattering halo
    let outer_halo = 0.22 / (1.0 + pow(r * 5.2, 2.25)) * edge_fade;

    // Crisp 4-point telescope diffraction spikes on bright stars
    let ax = abs(in.uv.x);
    let ay = abs(in.uv.y);
    let spike_h = exp(-ay * 36.0) * exp(-ax * 3.0);
    let spike_v = exp(-ax * 36.0) * exp(-ay * 3.0);
    let spikes = (spike_h + spike_v) * 0.42 * in.spike_strength * edge_fade;

    let white_core = vec3<f32>(1.0, 0.99, 0.97);
    let spectral_halo = in.color * (inner_glow * 0.85 + outer_halo + spikes);
    let final_rgb = (spectral_halo + mix(in.color, white_core, 0.78) * core * 1.75) * in.hdr_gain;

    // Pure premultiplied additive blending (alpha = 0.0 -> out = src + dst)
    return vec4<f32>(final_rgb, 0.0);
}
