import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::{view, globals};

struct TexturedPlanetUniforms {
    /// xyz = unit vector from planet toward host star, w = ambient floor
    sun_dir: vec4<f32>,
    /// xyz = host star linear light color, w = specular ocean strength
    sun_color: vec4<f32>,
    /// xyz = Rayleigh atmosphere tint, w = atmosphere strength
    atmo_color: vec4<f32>,
    /// x = has_night_lights (0/1), y = has_clouds (0/1), z = cloud_speed, w = unused
    flags: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0)
var<uniform> u_planet: TexturedPlanetUniforms;
@group(constants::MATERIAL_BIND_GROUP) @binding(1)
var day_tex: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2)
var day_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3)
var night_tex: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4)
var night_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(5)
var cloud_tex: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(6)
var cloud_sampler: sampler;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let n = normalize(in.world_normal);
    let v = normalize(view.world_position - in.world_position.xyz);
    let l = normalize(u_planet.sun_dir.xyz);

    let ndotl = dot(n, l);
    let ndotv = clamp(dot(n, v), 0.0, 1.0);

    // Smooth physical terminator
    let diffuse = max(ndotl, 0.0);
    let terminator_wrap = smoothstep(-0.12, 0.16, ndotl);

    let day_col = textureSample(day_tex, day_sampler, in.uv).rgb;

    // Optional drifting clouds (Earth)
    var cloud_cov = 0.0;
    if u_planet.flags.y > 0.5 {
        let cloud_uv = vec2<f32>(fract(in.uv.x + globals.time * u_planet.flags.z), in.uv.y);
        cloud_cov = textureSample(cloud_tex, cloud_sampler, cloud_uv).r;
    }

    // Subtle ocean specular sun-glint on Earth (blue water mask, attenuated under clouds)
    var spec = vec3<f32>(0.0);
    if u_planet.sun_color.w > 0.01 && ndotl > 0.0 {
        let ocean_mask = smoothstep(0.02, 0.14, day_col.b - max(day_col.r, day_col.g * 0.92));
        let h = normalize(l + v);
        let ndoth = max(dot(n, h), 0.0);
        spec = u_planet.sun_color.rgb * pow(ndoth, 42.0) * ocean_mask * (1.0 - cloud_cov * 0.85) * u_planet.sun_color.w * 0.65;
    }

    // Blend surface albedo with crisp white cloud deck
    let surface_albedo = mix(day_col, vec3<f32>(0.92, 0.94, 0.98), cloud_cov * 0.88);
    let ambient = u_planet.sun_dir.w;
    var color = surface_albedo * (u_planet.sun_color.rgb * (diffuse * 1.15 + terminator_wrap * 0.06) + vec3<f32>(ambient)) + spec;

    // Golden city lights glowing on Earth's dark night hemisphere
    if u_planet.flags.x > 0.5 {
        let night_mask = smoothstep(0.06, -0.20, ndotl);
        let lights = textureSample(night_tex, night_sampler, in.uv).rgb;
        // Clouds softly diffuse/dim city lights below
        color += lights * vec3<f32>(1.15, 0.88, 0.55) * night_mask * (1.0 - cloud_cov * 0.55) * 1.35;
    }

    // Rayleigh atmospheric rim glow + subtle warm sunset scattering along terminator
    if u_planet.atmo_color.w > 0.01 {
        let fresnel = pow(1.0 - ndotv, 3.3);
        let sunlit_atmo = smoothstep(-0.22, 0.35, ndotl);
        let sunset_band = exp(-pow(ndotl * 7.5, 2.0)) * fresnel * 0.35;
        let sunset_col = vec3<f32>(0.95, 0.42, 0.18);
        color += u_planet.atmo_color.rgb * fresnel * sunlit_atmo * u_planet.atmo_color.w * 1.45;
        color += sunset_col * sunset_band * u_planet.atmo_color.w;
    }

    return vec4<f32>(color, 1.0);
}
