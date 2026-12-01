import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::{view, globals};

struct PhotosphereUniforms {
    core_color: vec4<f32>,
    edge_color: vec4<f32>,
    params: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0)
var<uniform> u_photo: PhotosphereUniforms;

fn hash31(p: vec3<f32>) -> f32 {
    var q = fract(p * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn noise3(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);

    let n000 = hash31(i + vec3<f32>(0.0, 0.0, 0.0));
    let n100 = hash31(i + vec3<f32>(1.0, 0.0, 0.0));
    let n010 = hash31(i + vec3<f32>(0.0, 1.0, 0.0));
    let n110 = hash31(i + vec3<f32>(1.0, 1.0, 0.0));
    let n001 = hash31(i + vec3<f32>(0.0, 0.0, 1.0));
    let n101 = hash31(i + vec3<f32>(1.0, 0.0, 1.0));
    let n011 = hash31(i + vec3<f32>(0.0, 1.0, 1.0));
    let n111 = hash31(i + vec3<f32>(1.0, 1.0, 1.0));

    return mix(
        mix(mix(n000, n100, u.x), mix(n010, n110, u.x), u.y),
        mix(mix(n001, n101, u.x), mix(n011, n111, u.x), u.y),
        u.z,
    );
}

fn fbm(p_in: vec3<f32>) -> f32 {
    var p = p_in;
    var val = 0.0;
    var amp = 0.5;
    for (var i = 0; i < 5; i++) {
        val += amp * noise3(p);
        p = p * 2.08 + vec3<f32>(13.7, -9.2, 5.4);
        amp *= 0.5;
    }
    return val;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let n = normalize(in.world_normal);
    let v = normalize(view.world_position - in.world_position.xyz);
    let mu = clamp(dot(n, v), 0.0, 1.0);

    let hdr_intensity = u_photo.params.x;
    let speed = u_photo.params.y;
    let scale = u_photo.params.z;
    let t = globals.time * speed;

    let flow = vec3<f32>(t * 0.25, -t * 0.18, t * 0.21);
    let warp = vec3<f32>(
        fbm(n * scale * 0.55 + flow),
        fbm(n * scale * 0.55 - flow * 0.8 + vec3<f32>(4.1, 1.9, -2.7)),
        fbm(n * scale * 0.55 + flow * 0.6 + vec3<f32>(-2.4, 5.3, 1.2)),
    );

    let granules = fbm(n * scale + warp * 1.7 + flow * 0.5);
    let fine_cells = fbm(n * scale * 2.6 - warp * 1.2 - flow * 0.9);

    let spot_field = fbm(n * (scale * 0.35) + vec3<f32>(t * 0.04, 2.5, -1.7));
    let sunspot = smoothstep(0.24, 0.34, spot_field);
    let faculae = smoothstep(0.62, 0.82, granules) * 0.35;

    let limb_darkening = mix(0.28, 1.0, pow(mu, 0.55));
    let chromosphere_rim = pow(1.0 - mu, 4.2) * 0.85;

    let temp_pattern = clamp(granules * 0.65 + fine_cells * 0.35 + faculae, 0.0, 1.2) * sunspot;
    let base_surface = mix(u_photo.edge_color.rgb, u_photo.core_color.rgb, clamp(temp_pattern * limb_darkening, 0.0, 1.0));
    let hot_highlights = vec3<f32>(1.0, 0.98, 0.95) * smoothstep(0.75, 1.12, temp_pattern * limb_darkening) * 0.65;

    let color = (base_surface * (0.65 + 0.55 * limb_darkening) + hot_highlights + u_photo.edge_color.rgb * chromosphere_rim)
        * hdr_intensity;

    return vec4<f32>(color, 1.0);
}
