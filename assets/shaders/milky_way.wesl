import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::view;

struct MilkyWayUniforms {
    intensity: f32,
    contrast: f32,
    _pad0: f32,
    _pad1: f32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0)
var<uniform> params: MilkyWayUniforms;
@group(constants::MATERIAL_BIND_GROUP) @binding(1)
var sky_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2)
var sky_sampler: sampler;

const PI: f32 = 3.14159265359;
const TAU: f32 = 6.28318530718;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let dir_bevy = normalize(in.world_position.xyz - view.world_position);

    // Convert Bevy right-handed Y-up back to J2000 Equatorial (X=0h, Y=6h, Z=North Pole)
    let eq = normalize(vec3<f32>(dir_bevy.x, -dir_bevy.z, dir_bevy.y));

    // Verified exact pixel-aligned UV mapping for NASA SVS 4851 Deep Star Maps 2020 (Gaia DR2):
    // u = fract(0.5 - RA / 2*PI), v = 0.5 - Dec / PI
    let ra = atan2(eq.y, eq.x);
    let dec = asin(clamp(eq.z, -1.0, 1.0));
    let u = fract(0.5 - ra / TAU);
    let v = clamp(0.5 - dec / PI, 0.0005, 0.9995);

    // Sample mip 0 directly to avoid any atan2 seam derivative artifact at RA = 12h
    let sampled = textureSampleLevel(sky_texture, sky_sampler, vec2<f32>(u, v), 0.0).rgb;

    // Preserve deep velvet cosmic contrast while keeping Milky Way core & dust lanes luminous
    let graded = pow(max(sampled, vec3<f32>(0.0)), vec3<f32>(params.contrast)) * params.intensity;

    return vec4<f32>(graded, 1.0);
}
