use std::f32::consts::FRAC_PI_2;

use bevy::{camera::visibility::NoFrustumCulling, math::DVec3, prelude::*};

use crate::{
    catalog::{kelvin_to_linear_rgb, StarData},
    materials::{
        CoronaMaterial, CoronaUniforms, ExoplanetMaterial, ExoplanetUniforms, PhotosphereMaterial,
        PhotosphereUniforms, PlanetRingMaterial, RingUniforms, TexturedPlanetMaterial,
        TexturedPlanetUniforms,
    },
    orbits::km_to_ly,
    systems_data::{blueprint_for_star, BodySpec},
};

use super::{
    CelestialBody, CoronaBillboard, LocalStarRig, PlanetRingLink, EARTH_RADIUS_KM, SOL_RADIUS_KM,
};

pub(crate) fn estimate_star_radius_ly(star: &StarData) -> f64 {
    if star.id == 0 {
        return km_to_ly(SOL_RADIUS_KM);
    }
    let lum = (star.lum as f64).max(1e-5);
    let temp = (star.temp_kelvin as f64).clamp(2000.0, 35000.0);
    let r_solar = lum.sqrt() * (5778.0 / temp).powi(2);
    let clamped_r_solar = r_solar.clamp(0.08, 80.0);
    km_to_ly(clamped_r_solar * SOL_RADIUS_KM)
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

pub(crate) fn spawn_always_alive_universe_bodies(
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
                star_radius_ly: km_to_ly(SOL_RADIUS_KM),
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
        let bodies = blueprint_for_star(&star.proper, &star.bf);
        if bodies.is_empty() {
            continue;
        }
        let host_pos_ly = star.world_pos.as_dvec3();
        let star_lin = kelvin_to_linear_rgb(star.temp_kelvin);

        for (idx, body) in bodies.iter().enumerate() {
            let phase = (idx as f64) * 1.87 + 0.55;
            let radius_ly = if body.is_companion_star {
                if body.name == "Sirius B" {
                    km_to_ly(5_850.0)
                } else {
                    km_to_ly(0.863 * SOL_RADIUS_KM)
                }
            } else {
                km_to_ly((body.radius_earth as f64) * EARTH_RADIUS_KM)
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
                        edge_color: Vec4::new(
                            c_edge.red,
                            c_edge.green * 0.85,
                            c_edge.blue * 0.75,
                            1.0,
                        ),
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
                        radius_ly: km_to_ly(1_737.4),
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
