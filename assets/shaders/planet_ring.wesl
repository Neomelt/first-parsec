import bevy_pbr::render::forward_io::VertexOutput;

struct RingUniforms {
    /// xyz = unit vector from planet toward host star, w = inner radius ratio (e.g. 1.35)
    sun_dir: vec4<f32>,
    /// xyz = planet center in GPU world space, w = planet radius in GPU world space
    planet_sphere: vec4<f32>,
    /// xyz = tint color, w = opacity multiplier
    tint: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0)
var<uniform> u_ring: RingUniforms;
@group(constants::MATERIAL_BIND_GROUP) @binding(1)
var ring_tex: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2)
var ring_sampler: sampler;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    // Annulus UV maps [-outer, outer] to [0, 1]; compute exact radial distance in [0, 1]
    let p = in.uv * 2.0 - vec2<f32>(1.0, 1.0);
    let r = length(p);
    // Inner radius ratio relative to outer radius (outer_r = 2.40, inner_r = 1.35 -> 0.5625)
    let inner_norm = u_ring.sun_dir.w;
    if r < inner_norm || r > 1.0 {
        discard;
    }

    let radial_u = clamp((r - inner_norm) / (1.0 - inner_norm), 0.002, 0.998);
    let texel = textureSample(ring_tex, ring_sampler, vec2<f32>(radial_u, 0.5));

    // Real cylindrical planet shadow cast onto the night side of Saturn's rings!
    let rel = in.world_position.xyz - u_ring.planet_sphere.xyz;
    let sun_d = normalize(u_ring.sun_dir.xyz);
    let proj = dot(rel, sun_d);
    var shadow = 1.0;
    if proj < 0.0 {
        // Point is behind the planet relative to the Sun: check perpendicular distance to shadow axis
        let perp_sq = dot(rel, rel) - proj * proj;
        let pr = u_ring.planet_sphere.w;
        let perp = sqrt(max(perp_sq, 0.0));
        shadow = smoothstep(pr * 0.96, pr * 1.04, perp);
    }

    let lit = 0.06 + 0.94 * shadow;
    let rgb = texel.rgb * u_ring.tint.rgb * lit;
    let alpha = texel.a * u_ring.tint.w;
    if alpha < 0.01 {
        discard;
    }

    return vec4<f32>(rgb, alpha);
}
