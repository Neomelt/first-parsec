import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::{globals, view};

struct VacuumPlumeUniforms {
    /// x = throttle (0..1), y = core_temp_norm (0..1), z = pulse_speed, w = unused
    params: vec4<f32>,
    /// xyz = core plasma color, w = intensity
    core_color: vec4<f32>,
    /// xyz = outer expansion halo color, w = unused
    outer_color: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0)
var<uniform> u_plume: VacuumPlumeUniforms;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let throttle = u_plume.params.x;
    if throttle <= 0.005 {
        discard;
    }

    // Cone UV.y runs from nozzle exit (0.0) to downstream vacuum expansion (1.0)
    let axial = clamp(in.uv.y, 0.0, 1.0);
    let n = normalize(in.world_normal);
    let v = normalize(view.world_position - in.world_position.xyz);
    let edge_soft = pow(abs(dot(n, v)), 1.35);

    // Rapid Mach expansion & rarefaction in vacuum + subtle high-frequency plasma shimmer
    let t = globals.time * u_plume.params.z;
    let wave = 0.88
        + 0.08 * sin(axial * 24.0 - t * 18.0)
        + 0.04 * cos(in.uv.x * 18.0 + t * 11.0);

    let nozzle_hot = exp(-axial * 5.2);
    let body_fade = pow(1.0 - axial, 1.85);
    let fade = smoothstep(0.0, 0.06, axial) * body_fade * edge_soft;

    let col = mix(u_plume.outer_color.rgb, u_plume.core_color.rgb, nozzle_hot);
    let hdr = (nozzle_hot * 2.4 + body_fade * 0.9) * throttle * u_plume.core_color.w * wave * fade;

    // Premultiplied additive blending in Bevy PBR: alpha = 0.0 -> pure volumetric light addition
    return vec4<f32>(col * hdr, 0.0);
}
