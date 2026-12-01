use std::f32::consts::FRAC_PI_2;
use std::f64::consts::TAU;

use bevy::{
    camera::visibility::NoFrustumCulling,
    math::DVec3,
    prelude::*,
    window::PrimaryWindow,
};

use crate::{
    camera::{OrbitCamera, UniverseStage, AU_IN_LY, KM_IN_LY, MIN_RADIUS_LY},
    catalog::{kelvin_to_linear_rgb, StarData},
    materials::{
        CoronaMaterial, CoronaUniforms, ExoplanetMaterial, ExoplanetUniforms, PhotosphereMaterial,
        PhotosphereUniforms, PlanetRingMaterial, RingUniforms, TexturedPlanetMaterial,
        TexturedPlanetUniforms,
    },
    starfield::{SelectedStar, StarMapSettings},
    systems_data::{blueprint_for_star, BodySpec},
};

const EARTH_RADIUS_KM: f64 = 6_371.0;
const SOL_RADIUS_KM: f64 = 696_340.0;

#[derive(Resource)]
pub struct UniverseTimeWarp {
    /// Simulated years elapsed per real second.
    pub years_per_sec: f64,
    pub paused: bool,
    pub elapsed_years: f64,
}

impl Default for UniverseTimeWarp {
    fn default() -> Self {
        Self {
            years_per_sec: 0.02,
            paused: false,
            elapsed_years: 0.0,
        }
    }
}

#[derive(Resource, Default)]
pub struct SelectedBody(pub Option<Entity>);

#[derive(Resource, Default)]
pub struct HoveredBody(pub Option<Entity>);

#[derive(Resource, Default)]
struct LastBodyClick(Option<(Entity, f64)>);

/// Unified always-existing celestial body (planet, moon, or binary companion star)
/// living continuously in the single `f64` universe at its true real-AU orbit & real physical radius!
#[derive(Component, Clone)]
pub struct CelestialBody {
    pub name: String,
    pub category: String,
    pub host_star_name: String,
    pub host_star_pos_ly: DVec3,
    pub parent_body: Option<Entity>,
    pub semi_major_au: f64,
    pub eccentricity: f64,
    pub inclination_rad: f64,
    pub period_years: f64,
    pub phase_offset: f64,
    pub radius_ly: f64,
    pub radius_earth: f32,
    pub is_companion_star: bool,
    pub marker_color: Color,
    pub notes: String,
    pub axial_tilt_rad: f32,
    pub spin_speed: f32,
    pub world_pos_ly: DVec3,
}

#[derive(Component)]
struct PlanetRingLink {
    parent_planet: Entity,
    material: Handle<PlanetRingMaterial>,
}

/// 3D boiling photosphere + corona rendered continuously for the closest real star (< 0.12 ly).
#[derive(Component)]
struct LocalStarRig {
    active_star: Option<Entity>,
    star_pos_ly: DVec3,
    star_radius_ly: f64,
    photosphere_mat: Handle<PhotosphereMaterial>,
    corona_mat: Handle<CoronaMaterial>,
}

#[derive(Component)]
struct CoronaBillboard;

pub struct StarSystemPlugin;

impl Plugin for StarSystemPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<UniverseTimeWarp>()
            .init_resource::<SelectedBody>()
            .init_resource::<HoveredBody>()
            .init_resource::<LastBodyClick>()
            .add_systems(PostStartup, spawn_always_alive_universe_bodies)
            .add_systems(
                Update,
                (time_warp_input_system, advance_celestial_orbits_system)
                    .chain()
                    .in_set(UniverseStage::AdvanceOrbits),
            )
            .add_systems(
                Update,
                (
                    update_local_star_rig_system,
                    sync_celestial_transforms_system,
                    sync_planet_lighting_and_rings_system,
                    billboard_coronas_system,
                    pick_celestial_body_system,
                    draw_orbits_and_markers_system,
                )
                    .chain()
                    .in_set(UniverseStage::SyncRender),
            );
    }
}

fn estimate_star_radius_ly(star: &StarData) -> f64 {
    if star.id == 0 {
        return SOL_RADIUS_KM * KM_IN_LY;
    }
    let lum = (star.lum as f64).max(1e-5);
    let temp = (star.temp_kelvin as f64).clamp(2000.0, 35000.0);
    let r_solar = lum.sqrt() * (5778.0 / temp).powi(2);
    let clamped_r_solar = r_solar.clamp(0.08, 80.0);
    clamped_r_solar * SOL_RADIUS_KM * KM_IN_LY
}

struct SolarTextureProfile {
    day_path: &'static str,
    night_path: Option<&'static str>,
    cloud_path: Option<&'static str>,
    atmo_rgb: [f32; 3],
    atmo_strength: f32,
    ocean_spec: f32,
    axial_tilt_deg: f32,
    spin_speed: f32,
}

fn solar_texture_profile(name: &str) -> Option<SolarTextureProfile> {
    Some(match name {
        "Mercury" => SolarTextureProfile {
            day_path: "textures/planets/mercury.png",
            night_path: None,
            cloud_path: None,
            atmo_rgb: [0.0, 0.0, 0.0],
            atmo_strength: 0.0,
            ocean_spec: 0.0,
            axial_tilt_deg: 0.03,
            spin_speed: 0.04,
        },
        "Venus" => SolarTextureProfile {
            day_path: "textures/planets/venus.png",
            night_path: None,
            cloud_path: None,
            atmo_rgb: [0.95, 0.78, 0.45],
            atmo_strength: 0.55,
            ocean_spec: 0.0,
            axial_tilt_deg: 177.4,
            spin_speed: -0.02,
        },
        "Earth" => SolarTextureProfile {
            day_path: "textures/planets/earth_day.png",
            night_path: Some("textures/planets/earth_night.png"),
            cloud_path: Some("textures/planets/earth_clouds.png"),
            atmo_rgb: [0.22, 0.56, 1.0],
            atmo_strength: 0.85,
            ocean_spec: 0.85,
            axial_tilt_deg: 23.44,
            spin_speed: 0.12,
        },
        "Mars" => SolarTextureProfile {
            day_path: "textures/planets/mars.png",
            night_path: None,
            cloud_path: None,
            atmo_rgb: [0.92, 0.48, 0.28],
            atmo_strength: 0.34,
            ocean_spec: 0.0,
            axial_tilt_deg: 25.19,
            spin_speed: 0.11,
        },
        "Jupiter" => SolarTextureProfile {
            day_path: "textures/planets/jupiter.png",
            night_path: None,
            cloud_path: None,
            atmo_rgb: [0.85, 0.74, 0.58],
            atmo_strength: 0.28,
            ocean_spec: 0.0,
            axial_tilt_deg: 3.13,
            spin_speed: 0.24,
        },
        "Saturn" => SolarTextureProfile {
            day_path: "textures/planets/saturn.png",
            night_path: None,
            cloud_path: None,
            atmo_rgb: [0.90, 0.80, 0.56],
            atmo_strength: 0.32,
            ocean_spec: 0.0,
            axial_tilt_deg: 26.73,
            spin_speed: 0.22,
        },
        "Uranus" => SolarTextureProfile {
            day_path: "textures/planets/uranus.png",
            night_path: None,
            cloud_path: None,
            atmo_rgb: [0.46, 0.84, 0.92],
            atmo_strength: 0.45,
            ocean_spec: 0.0,
            axial_tilt_deg: 97.77,
            spin_speed: 0.16,
        },
        "Neptune" => SolarTextureProfile {
            day_path: "textures/planets/neptune.png",
            night_path: None,
            cloud_path: None,
            atmo_rgb: [0.24, 0.48, 1.0],
            atmo_strength: 0.52,
            ocean_spec: 0.0,
            axial_tilt_deg: 28.32,
            spin_speed: 0.17,
        },
        _ => return None,
    })
}

fn exoplanet_material_for(body: &BodySpec, host_temp_k: f32, seed: f32) -> ExoplanetMaterial {
    let sun_lin = kelvin_to_linear_rgb(host_temp_k);
    let sun_rgb = Vec3::new(sun_lin.red, sun_lin.green, sun_lin.blue);

    // Pick realistic archetype: 0=oceanic HZ, 1=cratered/volcanic rocky, 2=gas giant, 3=frozen ice
    let (archetype, primary, secondary, atmo_rgb, atmo_str, cloud_or_lava) =
        if body.category.contains("Gas Giant") {
            (
                2.0,
                Vec3::new(0.42, 0.28, 0.18),
                Vec3::new(0.76, 0.64, 0.46),
                Vec3::new(0.84, 0.70, 0.50),
                0.34,
                0.0,
            )
        } else if body.category.contains("Frozen") || body.category.contains("Outer HZ") {
            (
                3.0,
                Vec3::new(0.45, 0.58, 0.72),
                Vec3::new(0.82, 0.88, 0.94),
                Vec3::new(0.55, 0.76, 0.96),
                0.42,
                0.0,
            )
        } else if body.category.contains("Habitable")
            || body.category.contains("Oceanic")
            || body.category.contains("Inner-HZ")
            || body.category.contains("Temperate")
        {
            (
                0.0,
                Vec3::new(0.08, 0.24, 0.52),
                Vec3::new(0.32, 0.36, 0.24),
                Vec3::new(0.28, 0.60, 0.98),
                0.72,
                0.85,
            )
        } else {
            let is_lava_hot = body.semi_major_au < 0.03;
            let base_lin = body.color.to_linear();
            (
                1.0,
                Vec3::new(base_lin.red * 0.55, base_lin.green * 0.50, base_lin.blue * 0.48),
                Vec3::new(base_lin.red * 1.05, base_lin.green * 0.95, base_lin.blue * 0.85),
                Vec3::new(0.85, 0.48, 0.26),
                if is_lava_hot { 0.22 } else { 0.10 },
                if is_lava_hot { 0.8 } else { 0.0 },
            )
        };

    ExoplanetMaterial {
        uniforms: ExoplanetUniforms {
            sun_dir: Vec4::new(1.0, 0.0, 0.0, 0.025),
            sun_color: Vec4::new(sun_rgb.x, sun_rgb.y, sun_rgb.z, archetype),
            primary_color: Vec4::new(primary.x, primary.y, primary.z, seed),
            secondary_color: Vec4::new(secondary.x, secondary.y, secondary.z, atmo_str),
            atmo_color: Vec4::new(atmo_rgb.x, atmo_rgb.y, atmo_rgb.z, cloud_or_lava),
        },
    }
}

fn spawn_always_alive_universe_bodies(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    stars: Query<(Entity, &StarData)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut photo_mats: ResMut<Assets<PhotosphereMaterial>>,
    mut corona_mats: ResMut<Assets<CoronaMaterial>>,
    mut textured_mats: ResMut<Assets<TexturedPlanetMaterial>>,
    mut exo_mats: ResMut<Assets<ExoplanetMaterial>>,
    mut ring_mats: ResMut<Assets<PlanetRingMaterial>>,
) {
    // 1. Dynamic boiling 3D photosphere + corona rig for whichever real star you approach
    let star_sphere = meshes.add(Sphere::new(1.0).mesh().ico(5).unwrap());
    let corona_quad = meshes.add(Rectangle::new(7.5, 7.5));

    let sol_lin = kelvin_to_linear_rgb(5778.0);
    let sol_edge = kelvin_to_linear_rgb(4150.0);
    let photo_mat = photo_mats.add(PhotosphereMaterial {
        uniforms: PhotosphereUniforms {
            core_color: Vec4::new(sol_lin.red, sol_lin.green, sol_lin.blue, 1.0),
            edge_color: Vec4::new(sol_edge.red, sol_edge.green * 0.85, sol_edge.blue * 0.75, 1.0),
            params: Vec4::new(2.8, 0.35, 5.5, 0.0),
        },
    });
    let corona_mat = corona_mats.add(CoronaMaterial {
        uniforms: CoronaUniforms {
            color: Vec4::new(sol_lin.red, sol_lin.green, sol_lin.blue, 1.0),
            params: Vec4::new(2.2, 0.45, 0.0, 0.0),
        },
    });

    commands
        .spawn((
            Mesh3d(star_sphere.clone()),
            MeshMaterial3d(photo_mat.clone()),
            Transform::IDENTITY,
            Visibility::Hidden,
            NoFrustumCulling,
            LocalStarRig {
                active_star: None,
                star_pos_ly: DVec3::ZERO,
                star_radius_ly: SOL_RADIUS_KM * KM_IN_LY,
                photosphere_mat: photo_mat,
                corona_mat: corona_mat.clone(),
            },
        ))
        .with_children(|parent| {
            parent.spawn((
                Mesh3d(corona_quad.clone()),
                MeshMaterial3d(corona_mat),
                Transform::IDENTITY,
                NoFrustumCulling,
                CoronaBillboard,
            ));
        });

    // 2. Crisp equirectangular UV sphere for all planets & moons (zero UV distortion!)
    let planet_sphere = meshes.add(Sphere::new(1.0).mesh().uv(64, 32));
    let black_tex: Handle<Image> = asset_server.load("textures/planets/black.png");
    let saturn_ring_tex: Handle<Image> = asset_server.load("textures/planets/saturn_ring.png");

    let mut exo_seed = 1.0_f32;
    for (_, star) in &stars {
        let bp = blueprint_for_star(&star.proper, &star.bf, &star.spect, star.lum);
        if bp.bodies.is_empty() {
            continue;
        }
        let host_pos_ly = star.world_pos.as_dvec3();
        let star_lin = kelvin_to_linear_rgb(star.temp_kelvin);

        for (idx, body) in bp.bodies.iter().enumerate() {
            let phase = (idx as f64) * 1.87 + 0.55;
            let radius_ly = if body.is_companion_star {
                if body.name == "Sirius B" {
                    5_850.0 * KM_IN_LY
                } else {
                    0.863 * SOL_RADIUS_KM * KM_IN_LY
                }
            } else {
                (body.radius_earth as f64) * EARTH_RADIUS_KM * KM_IN_LY
            };

            let (axial_tilt_rad, spin_speed) = if let Some(prof) = solar_texture_profile(body.name) {
                (prof.axial_tilt_deg.to_radians(), prof.spin_speed)
            } else {
                (0.22, 0.08)
            };

            let comp = CelestialBody {
                name: body.name.to_string(),
                category: body.category.to_string(),
                host_star_name: star.name.clone(),
                host_star_pos_ly: host_pos_ly,
                parent_body: None,
                semi_major_au: body.semi_major_au as f64,
                eccentricity: body.eccentricity as f64,
                inclination_rad: (body.inclination_deg as f64).to_radians(),
                period_years: body.period_years as f64,
                phase_offset: phase,
                radius_ly,
                radius_earth: body.radius_earth,
                is_companion_star: body.is_companion_star,
                marker_color: body.color,
                notes: body.notes.to_string(),
                axial_tilt_rad,
                spin_speed,
                world_pos_ly: host_pos_ly,
            };

            if body.is_companion_star {
                let c_lin = kelvin_to_linear_rgb(body.companion_temp_k);
                let c_edge = kelvin_to_linear_rgb((body.companion_temp_k * 0.72).max(1900.0));
                let c_photo = photo_mats.add(PhotosphereMaterial {
                    uniforms: PhotosphereUniforms {
                        core_color: Vec4::new(c_lin.red, c_lin.green, c_lin.blue, 1.0),
                        edge_color: Vec4::new(c_edge.red, c_edge.green * 0.85, c_edge.blue * 0.75, 1.0),
                        params: Vec4::new(2.7, 0.35, 5.5, 0.0),
                    },
                });
                let c_corona = corona_mats.add(CoronaMaterial {
                    uniforms: CoronaUniforms {
                        color: Vec4::new(c_lin.red, c_lin.green, c_lin.blue, 1.0),
                        params: Vec4::new(2.0, 0.45, 0.0, 0.0),
                    },
                });

                commands
                    .spawn((
                        Mesh3d(star_sphere.clone()),
                        MeshMaterial3d(c_photo),
                        Transform::IDENTITY,
                        Visibility::Hidden,
                        NoFrustumCulling,
                        comp,
                    ))
                    .with_children(|parent| {
                        parent.spawn((
                            Mesh3d(corona_quad.clone()),
                            MeshMaterial3d(c_corona),
                            Transform::IDENTITY,
                            NoFrustumCulling,
                            CoronaBillboard,
                        ));
                    });
                continue;
            }

            let planet_entity = if let Some(prof) = solar_texture_profile(body.name) {
                let day_tex: Handle<Image> = asset_server.load(prof.day_path);
                let night_tex = prof
                    .night_path
                    .map(|p| asset_server.load(p))
                    .unwrap_or_else(|| black_tex.clone());
                let cloud_tex = prof
                    .cloud_path
                    .map(|p| asset_server.load(p))
                    .unwrap_or_else(|| black_tex.clone());

                let mat = textured_mats.add(TexturedPlanetMaterial {
                    uniforms: TexturedPlanetUniforms {
                        sun_dir: Vec4::new(1.0, 0.0, 0.0, 0.022),
                        sun_color: Vec4::new(
                            star_lin.red,
                            star_lin.green,
                            star_lin.blue,
                            prof.ocean_spec,
                        ),
                        atmo_color: Vec4::new(
                            prof.atmo_rgb[0],
                            prof.atmo_rgb[1],
                            prof.atmo_rgb[2],
                            prof.atmo_strength,
                        ),
                        flags: Vec4::new(
                            if prof.night_path.is_some() { 1.0 } else { 0.0 },
                            if prof.cloud_path.is_some() { 1.0 } else { 0.0 },
                            0.0016,
                            0.0,
                        ),
                    },
                    day_texture: day_tex,
                    night_texture: night_tex,
                    cloud_texture: cloud_tex,
                });

                commands
                    .spawn((
                        Mesh3d(planet_sphere.clone()),
                        MeshMaterial3d(mat),
                        Transform::IDENTITY,
                        Visibility::Hidden,
                        NoFrustumCulling,
                        comp,
                    ))
                    .id()
            } else {
                let mat = exo_mats.add(exoplanet_material_for(body, star.temp_kelvin, exo_seed));
                exo_seed += 3.7;
                commands
                    .spawn((
                        Mesh3d(planet_sphere.clone()),
                        MeshMaterial3d(mat),
                        Transform::IDENTITY,
                        Visibility::Hidden,
                        NoFrustumCulling,
                        comp,
                    ))
                    .id()
            };

            if body.has_rings {
                spawn_planet_ring(
                    &mut commands,
                    &mut meshes,
                    &mut ring_mats,
                    planet_entity,
                    body,
                    saturn_ring_tex.clone(),
                );
            }

            // Earth's real Moon with NASA LRO 2K cratered surface!
            if body.name == "Earth" {
                let moon_day: Handle<Image> = asset_server.load("textures/planets/moon.png");
                let moon_mat = textured_mats.add(TexturedPlanetMaterial {
                    uniforms: TexturedPlanetUniforms {
                        sun_dir: Vec4::new(1.0, 0.0, 0.0, 0.018),
                        sun_color: Vec4::new(star_lin.red, star_lin.green, star_lin.blue, 0.0),
                        atmo_color: Vec4::ZERO,
                        flags: Vec4::ZERO,
                    },
                    day_texture: moon_day,
                    night_texture: black_tex.clone(),
                    cloud_texture: black_tex.clone(),
                });

                commands.spawn((
                    Mesh3d(planet_sphere.clone()),
                    MeshMaterial3d(moon_mat),
                    Transform::IDENTITY,
                    Visibility::Hidden,
                    NoFrustumCulling,
                    CelestialBody {
                        name: "Moon".to_string(),
                        category: "Natural Satellite".to_string(),
                        host_star_name: "Sol".to_string(),
                        host_star_pos_ly: host_pos_ly,
                        parent_body: Some(planet_entity),
                        semi_major_au: 0.002_569_555,
                        eccentricity: 0.0549,
                        inclination_rad: 5.145_f64.to_radians(),
                        period_years: 0.0748,
                        phase_offset: 0.4,
                        radius_ly: 1_737.4 * KM_IN_LY,
                        radius_earth: 0.273,
                        is_companion_star: false,
                        marker_color: Color::srgb(0.75, 0.75, 0.73),
                        notes: "True 384,400 km orbit | NASA LRO cratered lunar surface".into(),
                        axial_tilt_rad: 0.11,
                        spin_speed: 0.03,
                        world_pos_ly: host_pos_ly,
                    },
                ));
            }
        }
    }
}

fn spawn_planet_ring(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    ring_mats: &mut Assets<PlanetRingMaterial>,
    parent: Entity,
    body: &BodySpec,
    ring_tex: Handle<Image>,
) {
    let outer_r = 2.40;
    let inner_r = 1.32;
    let ring_mesh = meshes.add(Rectangle::new(outer_r * 2.0, outer_r * 2.0));
    let (tint_rgb, opacity) = match body.name {
        "Saturn" => ([1.0, 0.96, 0.88], 0.95),
        "Uranus" => ([0.62, 0.82, 0.92], 0.32),
        _ => ([0.78, 0.68, 0.56], 0.42),
    };

    let ring_mat = ring_mats.add(PlanetRingMaterial {
        uniforms: RingUniforms {
            sun_dir: Vec4::new(1.0, 0.0, 0.0, inner_r / outer_r),
            planet_sphere: Vec4::new(0.0, 0.0, 0.0, 1.0),
            tint: Vec4::new(tint_rgb[0], tint_rgb[1], tint_rgb[2], opacity),
        },
        ring_texture: ring_tex,
    });

    // Ring lies in the planet's equatorial plane (inherits the planet's real axial tilt!)
    commands.entity(parent).with_children(|p| {
        p.spawn((
            Mesh3d(ring_mesh),
            MeshMaterial3d(ring_mat.clone()),
            Transform::from_rotation(Quat::from_rotation_x(FRAC_PI_2)),
            NoFrustumCulling,
            PlanetRingLink {
                parent_planet: parent,
                material: ring_mat,
            },
        ));
    });
}

pub fn kepler_offset_ly(body: &CelestialBody, elapsed_years: f64) -> DVec3 {
    let mean_anomaly = (elapsed_years / body.period_years.max(1e-5)) * TAU + body.phase_offset;
    let e = body.eccentricity.clamp(0.0, 0.92);

    let mut ea = mean_anomaly;
    for _ in 0..5 {
        let f = ea - e * ea.sin() - mean_anomaly;
        let df = 1.0 - e * ea.cos();
        ea -= f / df.max(1e-6);
    }

    let a_ly = body.semi_major_au * AU_IN_LY;
    let b_ly = a_ly * (1.0 - e * e).sqrt();
    let x = a_ly * (ea.cos() - e);
    let z = b_ly * ea.sin();

    let inc = body.inclination_rad;
    DVec3::new(x, z * inc.sin(), z * inc.cos())
}

fn time_warp_input_system(
    keys: Res<ButtonInput<KeyCode>>,
    mut time_warp: ResMut<UniverseTimeWarp>,
) {
    if keys.just_pressed(KeyCode::Space) {
        time_warp.paused = !time_warp.paused;
    }
    if keys.just_pressed(KeyCode::BracketRight) || keys.just_pressed(KeyCode::Equal) {
        time_warp.years_per_sec = (time_warp.years_per_sec * 2.0).min(256.0);
    }
    if keys.just_pressed(KeyCode::BracketLeft) || keys.just_pressed(KeyCode::Minus) {
        time_warp.years_per_sec = (time_warp.years_per_sec * 0.5).max(0.00025);
    }
}

fn advance_celestial_orbits_system(
    time: Res<Time>,
    mut time_warp: ResMut<UniverseTimeWarp>,
    mut bodies: Query<(Entity, &mut CelestialBody)>,
) {
    if !time_warp.paused {
        time_warp.elapsed_years += (time.delta_secs() as f64) * time_warp.years_per_sec;
    }

    let mut parent_positions: Vec<(Entity, DVec3)> = Vec::new();
    for (entity, mut body) in &mut bodies {
        if body.parent_body.is_some() {
            continue;
        }
        let pos_ly = body.host_star_pos_ly + kepler_offset_ly(&body, time_warp.elapsed_years);
        body.world_pos_ly = pos_ly;
        parent_positions.push((entity, pos_ly));
    }

    for (_, mut body) in &mut bodies {
        let Some(parent_e) = body.parent_body else {
            continue;
        };
        if let Some(&(_, parent_pos_ly)) = parent_positions.iter().find(|(e, _)| *e == parent_e) {
            body.world_pos_ly = parent_pos_ly + kepler_offset_ly(&body, time_warp.elapsed_years);
        }
    }
}

fn update_local_star_rig_system(
    cam_query: Query<&OrbitCamera>,
    stars: Query<(Entity, &StarData)>,
    mut rig_q: Query<(&mut LocalStarRig, &mut Transform, &mut Visibility)>,
    mut photo_mats: ResMut<Assets<PhotosphereMaterial>>,
    mut corona_mats: ResMut<Assets<CoronaMaterial>>,
) {
    let Ok(orbit) = cam_query.single() else {
        return;
    };
    let Ok((mut rig, mut tf, mut vis)) = rig_q.single_mut() else {
        return;
    };

    let cam_ly = orbit.camera_pos_ly();
    let mut nearest: Option<(Entity, &StarData, f64)> = None;
    for (e, s) in &stars {
        let d = cam_ly.distance(s.world_pos.as_dvec3());
        if d < 0.12 && nearest.is_none_or(|(_, _, bd)| d < bd) {
            nearest = Some((e, s, d));
        }
    }

    let Some((star_e, star, dist_ly)) = nearest else {
        *vis = Visibility::Hidden;
        return;
    };

    if rig.active_star != Some(star_e) {
        rig.active_star = Some(star_e);
        rig.star_pos_ly = star.world_pos.as_dvec3();
        rig.star_radius_ly = estimate_star_radius_ly(star);

        let base_lin = kelvin_to_linear_rgb(star.temp_kelvin);
        let edge_lin = kelvin_to_linear_rgb((star.temp_kelvin * 0.72).max(1900.0));
        if let Some(mut pm) = photo_mats.get_mut(&rig.photosphere_mat) {
            pm.uniforms.core_color = Vec4::new(
                (base_lin.red * 1.15).min(1.0),
                (base_lin.green * 1.12).min(1.0),
                (base_lin.blue * 1.10).min(1.0),
                1.0,
            );
            pm.uniforms.edge_color =
                Vec4::new(edge_lin.red, edge_lin.green * 0.85, edge_lin.blue * 0.75, 1.0);
        }
        if let Some(mut cm) = corona_mats.get_mut(&rig.corona_mat) {
            cm.uniforms.color = Vec4::new(base_lin.red, base_lin.green, base_lin.blue, 1.0);
        }
    }

    let fade = (1.0 - ((dist_ly - 0.00035) / (0.0045 - 0.00035)).clamp(0.0, 1.0)) as f32;
    if let Some(mut cm) = corona_mats.get_mut(&rig.corona_mat) {
        cm.uniforms.params.x = 2.4 * fade.max(0.15);
    }

    let gpu_pos = orbit.world_ly_to_gpu(rig.star_pos_ly);
    let true_r = (rig.star_radius_ly * orbit.ly_to_gpu()) as f32;
    let optical_floor = if dist_ly < 0.005 { 0.085 * fade } else { 0.0 };
    let gpu_r = true_r.max(optical_floor);

    if gpu_pos.length() > 16000.0 || gpu_r < 0.001 {
        *vis = Visibility::Hidden;
        return;
    }

    tf.translation = gpu_pos;
    tf.scale = Vec3::splat(gpu_r);
    *vis = Visibility::Visible;
}

fn sync_celestial_transforms_system(
    time: Res<Time>,
    cam_query: Query<&OrbitCamera>,
    mut bodies: Query<(&CelestialBody, &mut Transform, &mut Visibility)>,
) {
    let Ok(orbit) = cam_query.single() else {
        return;
    };
    let ly_to_gpu = orbit.ly_to_gpu();
    let elapsed = time.elapsed_secs();

    for (body, mut tf, mut vis) in &mut bodies {
        let gpu_pos = orbit.world_ly_to_gpu(body.world_pos_ly);
        let gpu_r = (body.radius_ly * ly_to_gpu) as f32;

        if gpu_pos.length() < 15000.0 && gpu_r > 0.004 {
            tf.translation = gpu_pos;
            tf.scale = Vec3::splat(gpu_r);
            // Apply real axial tilt + smooth axial rotation!
            let tilt = Quat::from_rotation_z(body.axial_tilt_rad);
            let spin = Quat::from_rotation_y(elapsed * body.spin_speed);
            tf.rotation = tilt * spin;
            *vis = Visibility::Visible;
        } else {
            *vis = Visibility::Hidden;
        }
    }
}

/// Keeps every planet's & ring's real-time sunlight direction vector locked to its host star!
fn sync_planet_lighting_and_rings_system(
    cam_query: Query<&OrbitCamera>,
    textured_bodies: Query<(&CelestialBody, &MeshMaterial3d<TexturedPlanetMaterial>)>,
    exo_bodies: Query<(&CelestialBody, &MeshMaterial3d<ExoplanetMaterial>)>,
    all_bodies: Query<&CelestialBody>,
    rings: Query<&PlanetRingLink>,
    mut textured_mats: ResMut<Assets<TexturedPlanetMaterial>>,
    mut exo_mats: ResMut<Assets<ExoplanetMaterial>>,
    mut ring_mats: ResMut<Assets<PlanetRingMaterial>>,
) {
    let Ok(orbit) = cam_query.single() else {
        return;
    };
    let ly_to_gpu = orbit.ly_to_gpu();

    for (body, mat_handle) in &textured_bodies {
        let to_star = (body.host_star_pos_ly - body.world_pos_ly).as_vec3();
        let dir = if to_star.length_squared() > 1e-18 {
            to_star.normalize()
        } else {
            Vec3::X
        };
        if let Some(mut mat) = textured_mats.get_mut(&mat_handle.0) {
            mat.uniforms.sun_dir.x = dir.x;
            mat.uniforms.sun_dir.y = dir.y;
            mat.uniforms.sun_dir.z = dir.z;
        }
    }

    for (body, mat_handle) in &exo_bodies {
        let to_star = (body.host_star_pos_ly - body.world_pos_ly).as_vec3();
        let dir = if to_star.length_squared() > 1e-18 {
            to_star.normalize()
        } else {
            Vec3::X
        };
        if let Some(mut mat) = exo_mats.get_mut(&mat_handle.0) {
            mat.uniforms.sun_dir.x = dir.x;
            mat.uniforms.sun_dir.y = dir.y;
            mat.uniforms.sun_dir.z = dir.z;
        }
    }

    for ring in &rings {
        if let Ok(planet) = all_bodies.get(ring.parent_planet) {
            let to_star = (planet.host_star_pos_ly - planet.world_pos_ly).as_vec3();
            let dir = if to_star.length_squared() > 1e-18 {
                to_star.normalize()
            } else {
                Vec3::X
            };
            let planet_gpu = orbit.world_ly_to_gpu(planet.world_pos_ly);
            let planet_r_gpu = (planet.radius_ly * ly_to_gpu) as f32;
            if let Some(mut mat) = ring_mats.get_mut(&ring.material) {
                mat.uniforms.sun_dir.x = dir.x;
                mat.uniforms.sun_dir.y = dir.y;
                mat.uniforms.sun_dir.z = dir.z;
                mat.uniforms.planet_sphere =
                    Vec4::new(planet_gpu.x, planet_gpu.y, planet_gpu.z, planet_r_gpu);
            }
        }
    }
}

fn billboard_coronas_system(
    cam_query: Query<&GlobalTransform, With<OrbitCamera>>,
    mut coronas: Query<(&mut Transform, &GlobalTransform), With<CoronaBillboard>>,
) {
    let Ok(cam_gt) = cam_query.single() else {
        return;
    };
    let cam_pos = cam_gt.translation();
    for (mut tf, gt) in &mut coronas {
        let to_cam = (cam_pos - gt.translation()).normalize_or_zero();
        if to_cam != Vec3::ZERO {
            tf.look_to(-to_cam, cam_gt.up().as_vec3());
        }
    }
}

fn pick_celestial_body_system(
    time: Res<Time>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    mut cam_query: Query<(&Camera, &GlobalTransform, &mut OrbitCamera)>,
    bodies: Query<(Entity, &CelestialBody)>,
    mut selected_star: ResMut<SelectedStar>,
    mut hovered_body: ResMut<HoveredBody>,
    mut selected_body: ResMut<SelectedBody>,
    mut last_click: ResMut<LastBodyClick>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    let Some(cursor_pos) = window.cursor_position() else {
        hovered_body.0 = None;
        return;
    };
    let Ok((camera, cam_gt, mut orbit)) = cam_query.single_mut() else {
        return;
    };

    let ly_to_gpu = orbit.ly_to_gpu();
    let mut best: Option<(Entity, f32)> = None;

    for (entity, body) in &bodies {
        let orbit_gpu = (body.semi_major_au * AU_IN_LY * ly_to_gpu) as f32;
        if orbit_gpu < 0.08 {
            continue;
        }
        let gpu_pos = orbit.world_ly_to_gpu(body.world_pos_ly);
        if gpu_pos.length() > 8000.0 {
            continue;
        }
        if let Ok(screen_pos) = camera.world_to_viewport(cam_gt, gpu_pos) {
            let d = screen_pos.distance(cursor_pos);
            if d <= 20.0 && best.is_none_or(|(_, bd)| d < bd) {
                best = Some((entity, d));
            }
        }
    }

    hovered_body.0 = best.map(|(e, _)| e);

    if mouse_buttons.just_released(MouseButton::Left) && orbit.drag_distance < 6.0 {
        if let Some(hit) = hovered_body.0 {
            let now = time.elapsed_secs_f64();
            let is_double = last_click
                .0
                .is_some_and(|(prev, t)| prev == hit && (now - t) < 0.42);
            selected_body.0 = Some(hit);
            selected_star.0 = None;
            if let Ok((_, body)) = bodies.get(hit) {
                orbit.track_offset_ly = orbit.focus_ly - body.world_pos_ly;
                orbit.tracking_body = Some(hit);
                orbit.target_focus_ly = body.world_pos_ly;
                if is_double {
                    orbit.target_radius_ly = (body.radius_ly * 4.5).clamp(MIN_RADIUS_LY, 0.5);
                    last_click.0 = None;
                } else {
                    last_click.0 = Some((hit, now));
                }
            }
        }
    }
}

fn draw_orbits_and_markers_system(
    mut gizmos: Gizmos,
    time_warp: Res<UniverseTimeWarp>,
    settings: Res<StarMapSettings>,
    selected_body: Res<SelectedBody>,
    hovered_body: Res<HoveredBody>,
    cam_query: Query<&OrbitCamera>,
    bodies: Query<(Entity, &CelestialBody)>,
) {
    let Ok(orbit) = cam_query.single() else {
        return;
    };
    let ly_to_gpu = orbit.ly_to_gpu();
    let plane_rot = Quat::from_rotation_x(FRAC_PI_2);

    let parent_positions: Vec<(Entity, DVec3)> = bodies
        .iter()
        .filter(|(_, b)| b.parent_body.is_none())
        .map(|(e, b)| (e, b.world_pos_ly))
        .collect();

    const HALF_SEGMENTS: i32 = 64;
    for (entity, body) in &bodies {
        let orbit_gpu = (body.semi_major_au * AU_IN_LY * ly_to_gpu) as f32;
        let fade_in = ((orbit_gpu - 0.10) / 0.55).clamp(0.0, 1.0);
        let fade_out = (1.0 - ((orbit_gpu - 240.0) / 600.0).clamp(0.0, 1.0)).clamp(0.0, 1.0);
        let orbit_fade = fade_in * fade_out;
        if orbit_fade <= 0.001 {
            continue;
        }

        let origin_ly = if let Some(parent_e) = body.parent_body {
            parent_positions
                .iter()
                .find(|(e, _)| *e == parent_e)
                .map(|(_, p)| *p)
                .unwrap_or(body.host_star_pos_ly)
        } else {
            body.host_star_pos_ly
        };

        let is_selected = selected_body.0 == Some(entity);
        let is_hovered = hovered_body.0 == Some(entity);

        if settings.show_orbits {
            let color = if is_selected {
                Color::srgba(0.45, 0.88, 1.0, 0.52 * orbit_fade)
            } else if is_hovered {
                Color::srgba(0.75, 0.92, 1.0, 0.36 * orbit_fade)
            } else if body.is_companion_star {
                Color::srgba(0.95, 0.72, 0.42, 0.28 * orbit_fade)
            } else {
                Color::srgba(0.42, 0.58, 0.76, 0.20 * orbit_fade)
            };

            let sample_pt = |i: i32| -> Vec3 {
                let u = (i as f64) / (HALF_SEGMENTS as f64);
                let dt = u.signum() * u.abs().powf(2.4) * (body.period_years * 0.5);
                let pos_ly = origin_ly + kepler_offset_ly(body, time_warp.elapsed_years + dt);
                orbit.world_ly_to_gpu(pos_ly)
            };

            let mut prev = sample_pt(-HALF_SEGMENTS);
            for i in (-HALF_SEGMENTS + 1)..=HALF_SEGMENTS {
                let next = sample_pt(i);
                if prev.length() < 12000.0 && next.length() < 12000.0 {
                    gizmos.line(prev, next, color);
                }
                prev = next;
            }
        }

        let pos_gpu = orbit.world_ly_to_gpu(body.world_pos_ly);
        let true_r_gpu = (body.radius_ly * ly_to_gpu) as f32;
        let marker_fade = (1.0 - ((true_r_gpu - 0.04) / 0.12).clamp(0.0, 1.0)) * fade_in;

        if marker_fade > 0.01 && pos_gpu.length() < 6000.0 {
            let dot_r = if is_selected { 0.13 } else { 0.085 };
            let mut srgba = body.marker_color.to_srgba();
            srgba.alpha = (if is_selected { 0.92 } else { 0.72 }) * marker_fade;
            gizmos
                .circle(Isometry3d::new(pos_gpu, plane_rot), dot_r, Color::from(srgba))
                .resolution(20);
        }
    }
}
