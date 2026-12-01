import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::{view, globals};

struct ExoplanetUniforms {
    /// xyz = unit vector from planet toward host star, w = ambient floor
    sun_dir: vec4<f32>,
    /// xyz = host star linear light color, w = archetype (0=oceanic, 1=rocky, 2=gas, 3=ice)
    sun_color: vec4<f32>,
    /// xyz = primary surface hue, w = unique planet seed
    primary_color: vec4<f32>,
    /// xyz = secondary / continent / band hue, w = atmosphere strength
    secondary_color: vec4<f32>,
    /// xyz = Rayleigh atmosphere tint, w = cloud density
    atmo_color: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0)
var<uniform> u_exo: ExoplanetUniforms;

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
    for (var i = 0; i < 6; i++) {
        val += amp * noise3(p);
        p = p * 2.05 + vec3<f32>(19.1, -7.3, 11.7);
        amp *= 0.5;
    }
    return val;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let n = normalize(in.world_normal);
    let v = normalize(view.world_position - in.world_position.xyz);
    let l = normalize(u_exo.sun_dir.xyz);

    let ndotl = dot(n, l);
    let ndotv = clamp(dot(n, v), 0.0, 1.0);
    let diffuse = max(ndotl, 0.0);
    let wrap = smoothstep(-0.12, 0.16, ndotl);

    // Derive deterministic spherical sample point from UV so surface rotates cleanly with planet spin!
    let phi = in.uv.x * 6.2831853;
    let theta = in.uv.y * 3.14159265;
    let sp = vec3<f32>(sin(theta) * cos(phi), cos(theta), sin(theta) * sin(phi));
    let seed_off = vec3<f32>(u_exo.primary_color.w * 7.3, u_exo.primary_color.w * -4.1, u_exo.primary_color.w * 11.9);

    let archetype = u_exo.sun_color.w;
    var albedo = u_exo.primary_color.rgb;
    var spec_mask = 0.0;
    var cloud_cov = 0.0;
    var emissive = vec3<f32>(0.0);

    if archetype < 0.5 {
        // 0: Oceanic / Habitable-Zone Exoplanet (oceans, continents, ice caps, swirling clouds)
        let h = fbm(sp * 2.8 + seed_off);
        let detail = fbm(sp * 9.5 + seed_off * 1.7);
        let coast = smoothstep(0.47, 0.53, h);
        let ocean = mix(u_exo.primary_color.rgb * 0.45, u_exo.primary_color.rgb * 1.05, smoothstep(0.32, 0.48, h));
        let land = mix(u_exo.secondary_color.rgb * 0.75, u_exo.secondary_color.rgb * 1.25, detail);
        let mountain = smoothstep(0.66, 0.78, h);
        var surf = mix(ocean, mix(land, vec3<f32>(0.62, 0.60, 0.58), mountain * 0.65), coast);

        // Polar ice caps
        let ice = smoothstep(0.72, 0.86, abs(sp.y) + (detail - 0.5) * 0.16);
        surf = mix(surf, vec3<f32>(0.88, 0.92, 0.97), ice);
        albedo = surf;
        spec_mask = (1.0 - coast) * (1.0 - ice);

        // Drifting procedural clouds
        let c_p = sp * 3.6 + vec3<f32>(globals.time * 0.015, 0.0, -globals.time * 0.01) + seed_off * 0.5;
        let c_warp = fbm(c_p * 1.4);
        cloud_cov = smoothstep(0.50, 0.76, fbm(c_p + vec3<f32>(c_warp * 1.4))) * u_exo.atmo_color.w;
    } else if archetype < 1.5 {
        // 1: Cratered Rocky / Basalt Terrestrial (maria, highlands, craters)
        let h = fbm(sp * 3.5 + seed_off);
        let ridges = abs(fbm(sp * 8.2 - seed_off) * 2.0 - 1.0);
        let craters = smoothstep(0.28, 0.42, noise3(sp * 18.0 + seed_off));
        albedo = mix(u_exo.primary_color.rgb * 0.55, u_exo.secondary_color.rgb, clamp(h * 0.75 + ridges * 0.35, 0.0, 1.0));
        albedo *= 0.82 + 0.18 * craters;
        // Faint magma fissures on ultra-hot inner worlds (when cloud_density slot > 0.5)
        if u_exo.atmo_color.w > 0.5 {
            let cracks = smoothstep(0.08, 0.0, ridges) * smoothstep(0.45, 0.65, h);
            emissive = vec3<f32>(1.4, 0.32, 0.06) * cracks * 0.85;
        }
    } else if archetype < 2.5 {
        // 2: Turbulent Banded Gas Giant (Jovian latitude belts + swirling eddies)
        let turb = fbm(sp * 4.2 + seed_off);
        let eddy = fbm(sp * 9.5 + vec3<f32>(turb * 2.2) - seed_off);
        let lat_band = sin(sp.y * 18.0 + turb * 4.5) * 0.5 + 0.5;
        let fine_band = sin(sp.y * 42.0 - eddy * 3.2) * 0.5 + 0.5;
        let band = clamp(lat_band * 0.7 + fine_band * 0.3, 0.0, 1.0);
        albedo = mix(u_exo.primary_color.rgb, u_exo.secondary_color.rgb, band);
        albedo = mix(albedo, vec3<f32>(0.92, 0.86, 0.76), smoothstep(0.65, 0.86, eddy) * 0.32);
    } else {
        // 3: Fractured Frozen Ice World (Europa / cryo-tectonic ridges)
        let base_ice = fbm(sp * 3.2 + seed_off);
        let cracks = 1.0 - smoothstep(0.0, 0.11, abs(fbm(sp * 9.0 + seed_off) * 2.0 - 1.0));
        albedo = mix(u_exo.primary_color.rgb, u_exo.secondary_color.rgb, base_ice);
        albedo = mix(albedo, u_exo.primary_color.rgb * 0.38, cracks * 0.68);
        spec_mask = 0.25 * (1.0 - cracks);
    }

    let final_albedo = mix(albedo, vec3<f32>(0.90, 0.92, 0.96), cloud_cov * 0.85);
    let ambient = u_exo.sun_dir.w;

    var spec = vec3<f32>(0.0);
    if spec_mask > 0.01 && ndotl > 0.0 {
        let h = normalize(l + v);
        spec = u_exo.sun_color.rgb * pow(max(dot(n, h), 0.0), 36.0) * spec_mask * (1.0 - cloud_cov * 0.8) * 0.55;
    }

    var color = final_albedo * (u_exo.sun_color.rgb * (diffuse * 1.15 + wrap * 0.06) + vec3<f32>(ambient))
        + spec
        + emissive;

    // Rayleigh atmospheric rim glow
    let atmo_strength = u_exo.secondary_color.w;
    if atmo_strength > 0.01 {
        let fresnel = pow(1.0 - ndotv, 3.2);
        let sunlit_atmo = smoothstep(-0.22, 0.35, ndotl);
        color += u_exo.atmo_color.rgb * fresnel * sunlit_atmo * atmo_strength * 1.4;
    }

    return vec4<f32>(color, 1.0);
}
