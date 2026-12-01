import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::view;

struct MilkyWayUniforms {
    intensity: f32,
    dust_contrast: f32,
    _pad0: f32,
    _pad1: f32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0)
var<uniform> params: MilkyWayUniforms;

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

    let nx00 = mix(n000, n100, u.x);
    let nx10 = mix(n010, n110, u.x);
    let nx01 = mix(n001, n101, u.x);
    let nx11 = mix(n011, n111, u.x);

    let nxy0 = mix(nx00, nx10, u.y);
    let nxy1 = mix(nx01, nx11, u.y);
    return mix(nxy0, nxy1, u.z);
}

fn fbm(p_in: vec3<f32>) -> f32 {
    var p = p_in;
    var val = 0.0;
    var amp = 0.5;
    for (var i = 0; i < 6; i++) {
        val += amp * noise3(p);
        p = p * 2.04 + vec3<f32>(17.1, 31.7, 11.3);
        amp *= 0.5;
    }
    return val;
}

/// Converts Bevy Y-up direction -> J2000 Equatorial -> IAU Galactic coordinates:
/// gal.x = Galactic Center (Sagittarius), gal.y = Cygnus/rotation, gal.z = North Galactic Pole.
fn bevy_dir_to_galactic(dir_bevy: vec3<f32>) -> vec3<f32> {
    let eq = vec3<f32>(dir_bevy.x, -dir_bevy.z, dir_bevy.y);
    let gx = dot(eq, vec3<f32>(-0.05487556, -0.87343709, -0.48383502));
    let gy = dot(eq, vec3<f32>( 0.49410943, -0.44482963,  0.74698224));
    let gz = dot(eq, vec3<f32>(-0.86766615, -0.19807637,  0.45598378));
    return normalize(vec3<f32>(gx, gy, gz));
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let dir_bevy = normalize(in.world_position.xyz - view.world_position);
    let g = bevy_dir_to_galactic(dir_bevy);

    let lat = asin(clamp(g.z, -1.0, 1.0));
    let abs_lat = abs(lat);

    // Multi-scale turbulent domain warping for rich star-cloud filaments
    let warp = vec3<f32>(
        fbm(g * 2.6 + vec3<f32>(2.1, -1.4, 0.7)),
        fbm(g * 2.6 + vec3<f32>(-3.3, 4.2, 1.9)),
        fbm(g * 2.6 + vec3<f32>(0.8, 2.7, -4.1)),
    );
    let clouds = fbm(g * 5.0 + warp * 1.75);
    let fine_clouds = fbm(g * 13.5 + warp * 2.4);
    let wisps = fbm(g * 24.0 - warp * 1.8);

    // Rich luminous Milky Way band with strong contrast against deep obsidian space
    let tight_band = exp(-pow(abs_lat * 6.8, 1.55));
    let mid_band = exp(-abs_lat * 3.8);

    let toward_core = clamp(g.x * 0.5 + 0.5, 0.0, 1.0);
    let core_angle = acos(clamp(g.x, -1.0, 1.0));
    let core_bulge = exp(-core_angle * core_angle * 4.2) * exp(-abs_lat * 3.6);
    let inner_core = exp(-core_angle * core_angle * 16.0) * exp(-abs_lat * 8.0);

    // Dramatic dark Great Rift dust lanes slicing across the glowing Milky Way midplane
    let dust_noise = fbm(g * 6.5 + warp * 2.2 + vec3<f32>(9.3, -2.1, 5.4));
    let dust_filament = smoothstep(0.37, 0.65, dust_noise);
    let rift_mask = exp(-pow((lat + (warp.z - 0.5) * 0.075) * 14.0, 2.0));
    let dust_absorption = 1.0 - params.dust_contrast * dust_filament * rift_mask * (0.48 + 0.52 * toward_core);

    // Deep space background (pure dark ink-blue-black so luminous regions really pop!)
    let void_col = vec3<f32>(0.0003, 0.0005, 0.0014);
    let arm_blue = vec3<f32>(0.16, 0.24, 0.42);
    let core_gold = vec3<f32>(0.78, 0.54, 0.30);
    let core_white = vec3<f32>(1.0, 0.88, 0.72);
    let h_alpha_rose = vec3<f32>(0.52, 0.14, 0.24);
    let reflection_cyan = vec3<f32>(0.14, 0.36, 0.62);

    let clumps = pow(clamp(clouds * 0.68 + fine_clouds * 0.38 + wisps * 0.14, 0.0, 1.25), 1.45);
    let disk_density = (tight_band * (0.45 + 1.65 * clumps) + mid_band * 0.24 * clumps)
        * (0.35 + 0.85 * toward_core);

    var sky = void_col;
    // Main luminous Milky Way star clouds
    sky += mix(arm_blue, reflection_cyan, fine_clouds * 0.45) * disk_density * 0.52 * dust_absorption;
    // Warm golden Galactic Center bulge (Sagittarius)
    sky += core_gold * core_bulge * (0.60 + 0.80 * clumps) * 0.88 * dust_absorption;
    sky += core_white * inner_core * (0.65 + 0.5 * clouds) * 0.65 * dust_absorption;

    // Subtle H-II emission nebulae pockets (Carina / Cygnus / Lagoon / Orion regions)
    let nebula_mask = smoothstep(0.62, 0.82, clouds * 0.6 + fine_clouds * 0.4) * tight_band * dust_absorption;
    sky += h_alpha_rose * nebula_mask * 0.42;

    // Orion Nebula region (real direction: l=209 deg, b=-19.4 deg)
    let orion_dir = normalize(vec3<f32>(-0.824, -0.457, -0.332));
    let orion_d = acos(clamp(dot(g, orion_dir), -1.0, 1.0));
    let orion_glow = exp(-orion_d * orion_d * 240.0) * (0.45 + 0.9 * fine_clouds);
    sky += vec3<f32>(0.55, 0.22, 0.45) * orion_glow * 0.55;

    // Large & Small Magellanic Clouds (true southern galactic directions)
    let lmc_dir = normalize(vec3<f32>(0.153, -0.826, -0.543));
    let smc_dir = normalize(vec3<f32>(0.388, -0.601, -0.698));
    let lmc_d = acos(clamp(dot(g, lmc_dir), -1.0, 1.0));
    let smc_d = acos(clamp(dot(g, smc_dir), -1.0, 1.0));
    let lmc = exp(-lmc_d * lmc_d * 180.0) * (0.5 + 0.95 * fine_clouds);
    let smc = exp(-smc_d * smc_d * 420.0) * (0.5 + 0.95 * fine_clouds);
    sky += vec3<f32>(0.24, 0.30, 0.45) * (lmc * 0.45 + smc * 0.32);

    return vec4<f32>(sky * params.intensity, 1.0);
}
