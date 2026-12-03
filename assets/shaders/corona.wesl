import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::globals;

struct CoronaUniforms {
    color: vec4<f32>,
    params: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0)
var<uniform> u_corona: CoronaUniforms;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.uv * 2.0 - vec2<f32>(1.0, 1.0);
    let r = length(p);
    if r > 1.0 {
        discard;
    }

    let angle = atan2(p.y, p.x);
    let t = globals.time * u_corona.params.y;

    let rays = 0.82
        + 0.12 * sin(angle * 7.0 + t * 0.4)
        + 0.08 * sin(angle * 13.0 - t * 0.65)
        + 0.06 * cos(angle * 19.0 + t * 0.25);

    let edge = smoothstep(1.0, 0.12, r);
    let edge_fade = edge * edge;
    let inner = exp(-max(r - 0.16, 0.0) * 5.8) * edge_fade;
    let outer = 0.26 / (1.0 + pow(r * 4.0, 2.3)) * edge_fade;

    let rgb = u_corona.color.rgb * (inner * 1.05 + outer * rays) * u_corona.params.x;
    // Alpha = 0.0 for pure premultiplied additive blending in Bevy PBR
    return vec4<f32>(rgb, 0.0);
}
