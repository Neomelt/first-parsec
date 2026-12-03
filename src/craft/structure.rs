use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::{camera::visibility::NoFrustumCulling, prelude::*};

use crate::{
    camera::{OrbitCamera, M_IN_LY},
    materials::{VacuumPlumeMaterial, VacuumPlumeUniforms},
    orbits::{apply_maneuver_dv, state_to_kepler_elements, G0_KM_S2},
    system_view::UniverseTimeWarp,
};

use super::Spacecraft;

/// Real-time thermal & propulsion subsystem telemetry for the NTR (Nuclear Thermal Rocket) stage.
#[derive(Debug, Clone)]
pub struct EngineTelemetry {
    pub throttle: f32,
    pub core_temp_k: f32,
    pub chamber_pressure_mpa: f32,
    pub mass_flow_kg_s: f32,
    pub thrust_kn: f32,
    pub radiator_mw: f32,
    /// Visual burn playback timer (seconds) triggered when an orbital maneuver executes.
    pub burn_visual_timer: f32,
    /// When true (`X` key), outer MLI shrouds and reactor pressure vessel hide to reveal internals.
    pub cutaway_mode: bool,
}

impl Default for EngineTelemetry {
    fn default() -> Self {
        Self {
            throttle: 0.0,
            core_temp_k: 420.0,
            chamber_pressure_mpa: 0.0,
            mass_flow_kg_s: 0.0,
            thrust_kn: 0.0,
            radiator_mw: 0.08,
            burn_visual_timer: 0.0,
            cutaway_mode: false,
        }
    }
}

/// Marker for removable outer skin/shroud & pressure vessel pieces hidden in `X` cutaway mode.
#[derive(Component)]
pub(crate) struct CraftOuterShell;

/// Marker for the internal liquid hydrogen column scaled dynamically by remaining propellant fraction.
#[derive(Component)]
pub(crate) struct PropellantLiquidVisual {
    pub full_height_m: f32,
    pub bottom_y_m: f32,
}

/// Shared handles for dynamic thermal/emissive updates on the NTR internals.
#[derive(Component)]
pub(crate) struct NtrDynamicMaterials {
    pub reactor_core_mat: Handle<StandardMaterial>,
    pub radiator_mat: Handle<StandardMaterial>,
    pub feedline_mat: Handle<StandardMaterial>,
    pub nozzle_throat_mat: Handle<StandardMaterial>,
    pub plume_mat: Handle<VacuumPlumeMaterial>,
}

/// Dedicated local directional sunlight tracking the Sun->Craft vector so PBR craft parts
/// have crisp space lighting at meter-scale close-ups.
#[derive(Component)]
pub(crate) struct CraftSunLight;

pub(crate) fn spawn_craft_sunlight_system(mut commands: Commands) {
    commands.insert_resource(GlobalAmbientLight {
        color: Color::srgb(0.55, 0.68, 0.85),
        brightness: 45.0,
        affects_lightmapped_meshes: false,
    });
    commands.spawn((
        DirectionalLight {
            illuminance: 28_000.0,
            color: Color::srgb(1.0, 0.97, 0.92),
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_xyz(10.0, 4.0, 10.0).looking_at(Vec3::ZERO, Vec3::Y),
        CraftSunLight,
    ));
}

/// Spawns a physically proportioned 18-meter Nuclear Thermal Rocket (NTR) deep-space probe
/// with full internal architecture: HGA dish, avionics bus, structural truss, cutaway MLI shell,
/// transparent LH2 cryo tank with live liquid level, radiation shadow shield, carbon-carbon
/// thermal radiators, 7-rod uranium-graphite fission core, turbopump, De Laval nozzle & vacuum plume.
pub(crate) fn spawn_ntr_probe_assembly(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    plume_mats: &mut Assets<VacuumPlumeMaterial>,
    craft: Spacecraft,
) -> Entity {
    // Shared engineering materials
    let titanium_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.42, 0.46, 0.52),
        metallic: 0.82,
        perceptual_roughness: 0.34,
        ..default()
    });
    let dark_truss_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.18, 0.21, 0.26),
        metallic: 0.72,
        perceptual_roughness: 0.48,
        ..default()
    });
    let gold_mli_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.88, 0.68, 0.22),
        metallic: 0.92,
        perceptual_roughness: 0.26,
        ..default()
    });
    let dish_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.88, 0.91, 0.95),
        metallic: 0.75,
        perceptual_roughness: 0.22,
        ..default()
    });
    let shadow_shield_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.24, 0.24, 0.27),
        metallic: 0.90,
        perceptual_roughness: 0.42,
        ..default()
    });
    let tank_liner_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.62, 0.84, 0.96, 0.22),
        metallic: 0.2,
        perceptual_roughness: 0.12,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        ..default()
    });
    let lh2_liquid_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.20, 0.78, 0.98, 0.82),
        emissive: LinearRgba::rgb(0.05, 0.24, 0.38),
        metallic: 0.05,
        perceptual_roughness: 0.15,
        alpha_mode: AlphaMode::Blend,
        ..default()
    });
    let optics_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.14, 0.32, 0.76),
        emissive: LinearRgba::rgb(0.04, 0.14, 0.42),
        metallic: 0.9,
        perceptual_roughness: 0.08,
        ..default()
    });
    let nozzle_outer_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.30, 0.28, 0.31),
        metallic: 0.88,
        perceptual_roughness: 0.38,
        cull_mode: None,
        ..default()
    });

    // Dynamic thermal/engine materials updated every frame
    let reactor_core_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.25, 0.35, 0.45),
        emissive: LinearRgba::rgb(0.04, 0.12, 0.24),
        metallic: 0.6,
        perceptual_roughness: 0.3,
        ..default()
    });
    let radiator_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.16, 0.17, 0.20),
        emissive: LinearRgba::rgb(0.02, 0.005, 0.0),
        metallic: 0.45,
        perceptual_roughness: 0.62,
        ..default()
    });
    let feedline_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.50, 0.74, 0.88),
        emissive: LinearRgba::rgb(0.02, 0.06, 0.12),
        metallic: 0.7,
        perceptual_roughness: 0.25,
        ..default()
    });
    let nozzle_throat_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.32, 0.26, 0.24),
        emissive: LinearRgba::rgb(0.05, 0.01, 0.0),
        metallic: 0.75,
        perceptual_roughness: 0.4,
        ..default()
    });
    let plume_mat = plume_mats.add(VacuumPlumeMaterial {
        uniforms: VacuumPlumeUniforms {
            params: Vec4::new(0.0, 0.0, 1.0, 0.0),
            core_color: Vec4::new(0.85, 0.94, 1.0, 3.2),
            outer_color: Vec4::new(0.38, 0.62, 1.0, 1.0),
        },
    });

    let dyn_mats = NtrDynamicMaterials {
        reactor_core_mat: reactor_core_mat.clone(),
        radiator_mat: radiator_mat.clone(),
        feedline_mat: feedline_mat.clone(),
        nozzle_throat_mat: nozzle_throat_mat.clone(),
        plume_mat: plume_mat.clone(),
    };

    // Meshes in physical meters (+Y = nose/prograde, -Y = nozzle aft)
    let dish_mesh = meshes.add(Cylinder::new(1.85, 0.16));
    let feed_horn_mesh = meshes.add(Cone::new(0.24, 0.65));
    let bus_mesh = meshes.add(Cylinder::new(1.15, 1.8));
    let optic_mesh = meshes.add(Cylinder::new(0.28, 0.72));
    let truss_rod_mesh = meshes.add(Cylinder::new(0.075, 7.6));
    let ring_frame_mesh = meshes.add(Torus::new(1.58, 0.075));
    let shroud_panel_mesh = meshes.add(Cuboid::new(1.65, 5.4, 0.07));
    let tank_liner_mesh = meshes.add(Cylinder::new(1.36, 5.4));
    let tank_cap_mesh = meshes.add(Sphere::new(1.36).mesh().uv(24, 14));
    let lh2_col_mesh = meshes.add(Cylinder::new(1.28, 1.0));
    let feedline_mesh = meshes.add(Cylinder::new(0.11, 5.6));
    let shadow_shield_mesh = meshes.add(ConicalFrustum {
        radius_top: 1.48,
        radius_bottom: 0.95,
        height: 0.85,
    });
    let radiator_wing_mesh = meshes.add(Cuboid::new(6.2, 2.5, 0.06));
    let radiator_spar_mesh = meshes.add(Cuboid::new(6.4, 0.14, 0.14));
    let reactor_vessel_mesh = meshes.add(Cylinder::new(0.96, 2.0));
    let fuel_rod_mesh = meshes.add(Cylinder::new(0.14, 1.65));
    let turbopump_mesh = meshes.add(Cylinder::new(0.32, 0.68));
    let nozzle_bell_mesh = meshes.add(ConicalFrustum {
        radius_top: 0.38,
        radius_bottom: 1.28,
        height: 2.35,
    });
    let throat_ring_mesh = meshes.add(Torus::new(0.42, 0.13));
    let rcs_pod_mesh = meshes.add(Cuboid::new(0.26, 0.34, 0.26));
    let plume_mesh = meshes.add(ConicalFrustum {
        radius_top: 1.15,
        radius_bottom: 4.8,
        height: 14.0,
    });

    commands
        .spawn((
            Transform::IDENTITY,
            Visibility::Hidden,
            NoFrustumCulling,
            craft,
            dyn_mats,
        ))
        .with_children(|root| {
            // === 1. FORWARD PAYLOAD & DEEP-SPACE COMMS (y = +5.2 .. +8.6 m) ===
            // High-Gain Parabolic Dish + Feed Horn
            root.spawn((
                Mesh3d(dish_mesh),
                MeshMaterial3d(dish_mat.clone()),
                Transform::from_xyz(0.0, 7.85, 0.0),
                NoFrustumCulling,
            ));
            root.spawn((
                Mesh3d(feed_horn_mesh),
                MeshMaterial3d(titanium_mat.clone()),
                Transform::from_xyz(0.0, 8.55, 0.0)
                    .with_rotation(Quat::from_rotation_x(PI)),
                NoFrustumCulling,
            ));
            // Avionics & Science Bus wrapped in gold MLI
            root.spawn((
                Mesh3d(bus_mesh),
                MeshMaterial3d(gold_mli_mat.clone()),
                Transform::from_xyz(0.0, 6.2, 0.0),
                NoFrustumCulling,
            ));
            // Optical Star Tracker / Survey Telescope
            root.spawn((
                Mesh3d(optic_mesh),
                MeshMaterial3d(optics_mat),
                Transform::from_xyz(1.18, 6.3, 0.0)
                    .with_rotation(Quat::from_rotation_z(FRAC_PI_2)),
                NoFrustumCulling,
            ));
            // 4x Forward RCS attitude thruster quads
            for k in 0..4 {
                let a = (k as f32) * FRAC_PI_2 + PI * 0.25;
                root.spawn((
                    Mesh3d(rcs_pod_mesh.clone()),
                    MeshMaterial3d(titanium_mat.clone()),
                    Transform::from_xyz(a.cos() * 1.22, 6.8, a.sin() * 1.22),
                    NoFrustumCulling,
                ));
            }

            // === 2. MIDSHIP TRUSS & CRYOGENIC LH2 PROPELLANT TANK (y = -2.2 .. +5.2 m) ===
            for k in 0..4 {
                let a = (k as f32) * FRAC_PI_2;
                root.spawn((
                    Mesh3d(truss_rod_mesh.clone()),
                    MeshMaterial3d(dark_truss_mat.clone()),
                    Transform::from_xyz(a.cos() * 1.56, 1.5, a.sin() * 1.56),
                    NoFrustumCulling,
                ));
            }
            for &y_ring in &[4.8_f32, 1.5, -1.8] {
                root.spawn((
                    Mesh3d(ring_frame_mesh.clone()),
                    MeshMaterial3d(titanium_mat.clone()),
                    Transform::from_xyz(0.0, y_ring, 0.0),
                    NoFrustumCulling,
                ));
            }

            // Removable Outer MLI Thermal Shroud panels (hidden in `X` Cutaway Mode)
            for k in 0..6 {
                let a = (k as f32) * (TAU / 6.0);
                root.spawn((
                    Mesh3d(shroud_panel_mesh.clone()),
                    MeshMaterial3d(gold_mli_mat.clone()),
                    Transform::from_xyz(a.cos() * 1.62, 1.5, a.sin() * 1.62)
                        .with_rotation(Quat::from_rotation_y(-a + FRAC_PI_2)),
                    NoFrustumCulling,
                    CraftOuterShell,
                ));
            }

            // Translucent Composite LH2 Cryo Tank Liner + End Domes
            root.spawn((
                Mesh3d(tank_liner_mesh),
                MeshMaterial3d(tank_liner_mat.clone()),
                Transform::from_xyz(0.0, 1.5, 0.0),
                NoFrustumCulling,
            ));
            root.spawn((
                Mesh3d(tank_cap_mesh.clone()),
                MeshMaterial3d(tank_liner_mat.clone()),
                Transform::from_xyz(0.0, 4.2, 0.0).with_scale(Vec3::new(1.0, 0.42, 1.0)),
                NoFrustumCulling,
            ));
            root.spawn((
                Mesh3d(tank_cap_mesh),
                MeshMaterial3d(tank_liner_mat),
                Transform::from_xyz(0.0, -1.2, 0.0).with_scale(Vec3::new(1.0, 0.42, 1.0)),
                NoFrustumCulling,
            ));

            // Dynamic Liquid Hydrogen Column (scales live with remaining propellant_kg!)
            root.spawn((
                Mesh3d(lh2_col_mesh),
                MeshMaterial3d(lh2_liquid_mat),
                Transform::from_xyz(0.0, 1.5, 0.0).with_scale(Vec3::new(1.0, 5.2, 1.0)),
                NoFrustumCulling,
                PropellantLiquidVisual {
                    full_height_m: 5.2,
                    bottom_y_m: -1.1,
                },
            ));

            // Cryogenic LH2 Feedlines (twin external/internal pipes into turbopump & core)
            for &side in &[-0.52_f32, 0.52] {
                root.spawn((
                    Mesh3d(feedline_mesh.clone()),
                    MeshMaterial3d(feedline_mat.clone()),
                    Transform::from_xyz(side, -2.5, 0.0),
                    NoFrustumCulling,
                ));
            }

            // === 3. RADIATION SHADOW SHIELD & THERMAL RADIATORS (y = -4.2 .. -2.0 m) ===
            root.spawn((
                Mesh3d(shadow_shield_mesh),
                MeshMaterial3d(shadow_shield_mat),
                Transform::from_xyz(0.0, -2.55, 0.0),
                NoFrustumCulling,
            ));
            for &side in &[-1.0_f32, 1.0] {
                root.spawn((
                    Mesh3d(radiator_wing_mesh.clone()),
                    MeshMaterial3d(radiator_mat.clone()),
                    Transform::from_xyz(side * 4.55, -3.55, 0.0),
                    NoFrustumCulling,
                ));
                root.spawn((
                    Mesh3d(radiator_spar_mesh.clone()),
                    MeshMaterial3d(dark_truss_mat.clone()),
                    Transform::from_xyz(side * 4.55, -3.55, 0.0),
                    NoFrustumCulling,
                ));
            }

            // === 4. AFT NTR FISSION CORE, TURBOPUMP, DE LAVAL NOZZLE & VACUUM PLUME ===
            // Removable Reactor Pressure Vessel (hidden in `X` Cutaway Mode)
            root.spawn((
                Mesh3d(reactor_vessel_mesh),
                MeshMaterial3d(titanium_mat.clone()),
                Transform::from_xyz(0.0, -4.55, 0.0),
                NoFrustumCulling,
                CraftOuterShell,
            ));

            // 7-Rod Hexagonal Uranium-Graphite Fission Core (visible in cutaway!)
            root.spawn((
                Mesh3d(fuel_rod_mesh.clone()),
                MeshMaterial3d(reactor_core_mat.clone()),
                Transform::from_xyz(0.0, -4.55, 0.0),
                NoFrustumCulling,
            ));
            for k in 0..6 {
                let a = (k as f32) * (TAU / 6.0);
                root.spawn((
                    Mesh3d(fuel_rod_mesh.clone()),
                    MeshMaterial3d(reactor_core_mat.clone()),
                    Transform::from_xyz(a.cos() * 0.42, -4.55, a.sin() * 0.42),
                    NoFrustumCulling,
                ));
            }

            // Twin LH2 Turbopump Volutes mounted beside the pressure vessel
            for &side in &[-0.92_f32, 0.92] {
                root.spawn((
                    Mesh3d(turbopump_mesh.clone()),
                    MeshMaterial3d(titanium_mat.clone()),
                    Transform::from_xyz(side, -4.15, 0.42),
                    NoFrustumCulling,
                ));
            }

            // Regeneratively Cooled De Laval Bell Nozzle + Glowing Throat Ring
            root.spawn((
                Mesh3d(throat_ring_mesh),
                MeshMaterial3d(nozzle_throat_mat),
                Transform::from_xyz(0.0, -5.70, 0.0),
                NoFrustumCulling,
            ));
            root.spawn((
                Mesh3d(nozzle_bell_mesh),
                MeshMaterial3d(nozzle_outer_mat),
                Transform::from_xyz(0.0, -6.95, 0.0),
                NoFrustumCulling,
            ));

            // Vacuum-Expanded Hydrogen Plasma Exhaust Plume
            root.spawn((
                Mesh3d(plume_mesh),
                MeshMaterial3d(plume_mat),
                Transform::from_xyz(0.0, -15.1, 0.0),
                NoFrustumCulling,
            ));
        })
        .id()
}

/// Drives real-time NTR engine thermodynamics, live test-fire (`V`), cutaway visibility (`X`),
/// dynamic LH2 tank liquid level, radiator blackbody glow, and local solar lighting.
pub(crate) fn update_craft_structure_and_engine_system(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    time_warp: Res<UniverseTimeWarp>,
    cam_query: Query<&OrbitCamera>,
    mut sun_light_q: Query<&mut Transform, (With<CraftSunLight>, Without<Spacecraft>)>,
    mut crafts: Query<(&mut Spacecraft, &NtrDynamicMaterials, &mut Transform, &mut Visibility)>,
    mut outer_shells: Query<&mut Visibility, (With<CraftOuterShell>, Without<Spacecraft>)>,
    mut lh2_visuals: Query<
        (&PropellantLiquidVisual, &mut Transform),
        (Without<Spacecraft>, Without<CraftSunLight>),
    >,
    mut std_mats: ResMut<Assets<StandardMaterial>>,
    mut plume_mats: ResMut<Assets<VacuumPlumeMaterial>>,
) {
    let Ok(orbit) = cam_query.single() else {
        return;
    };
    let dt = time.delta_secs().min(0.1);
    let ly_to_gpu = orbit.ly_to_gpu();
    let meters_to_gpu = (M_IN_LY * ly_to_gpu) as f32;

    for (mut craft, dyn_mats, mut tf, mut vis) in &mut crafts {
        // Toggle X-Ray / Cutaway Mode
        if keys.just_pressed(KeyCode::KeyX) {
            craft.engine.cutaway_mode = !craft.engine.cutaway_mode;
            craft.last_event = if craft.engine.cutaway_mode {
                "CUTAWAY VIEW: EXPOSING LH2 TANK & FISSION CORE".to_string()
            } else {
                "EXTERNAL MLI SHROUD & PRESSURE VESSEL RESTORED".to_string()
            };
        }

        // Hold `V` for live NTR static/propulsive firing test!
        let manual_fire = keys.pressed(KeyCode::KeyV) && craft.propellant_kg > 1.0;
        if craft.engine.burn_visual_timer > 0.0 {
            craft.engine.burn_visual_timer = (craft.engine.burn_visual_timer - dt).max(0.0);
        }

        let target_throttle = if manual_fire || craft.engine.burn_visual_timer > 0.0 {
            1.0_f32
        } else {
            0.0_f32
        };

        // Realistic turbopump spool-up / spool-down & reactor thermal inertia
        let throttle_rate = if target_throttle > craft.engine.throttle {
            2.4
        } else {
            3.2
        };
        craft.engine.throttle +=
            (target_throttle - craft.engine.throttle) * (1.0 - (-throttle_rate * dt).exp());

        let target_temp_k = 420.0 + craft.engine.throttle * (2750.0 - 420.0);
        let temp_rate = if target_temp_k > craft.engine.core_temp_k {
            1.4
        } else {
            0.55 // radiative cooling in vacuum is slower than fission ramp-up!
        };
        craft.engine.core_temp_k +=
            (target_temp_k - craft.engine.core_temp_k) * (1.0 - (-temp_rate * dt).exp());

        let th = craft.engine.throttle;
        craft.engine.chamber_pressure_mpa = th * 6.8;
        craft.engine.mass_flow_kg_s = th * 14.2;
        // Real thrust: F = m_dot * g0 * Isp (in kN)
        craft.engine.thrust_kn =
            craft.engine.mass_flow_kg_s * (G0_KM_S2 as f32 * 1000.0) * (craft.isp_s as f32) / 1000.0;
        // Stefan-Boltzmann T^4 radiator rejection power (MW)
        let t_norm = ((craft.engine.core_temp_k - 420.0) / (2750.0 - 420.0)).clamp(0.0, 1.0);
        craft.engine.radiator_mw = 0.08 + 18.5 * t_norm.powi(4);

        // Live manual firing consumes real LH2 propellant and imparts real prograde acceleration!
        if manual_fire && th > 0.05 {
            let dm = (craft.engine.mass_flow_kg_s as f64) * (dt as f64);
            let total_mass = (craft.dry_mass_kg + craft.propellant_kg).max(1.0);
            // thrust_kn (kN = 1000 kg*m/s^2) / total_mass (kg) = km/s^2
            let dv_km_s = (craft.engine.thrust_kn as f64) * (dt as f64) / total_mass;
            craft.propellant_kg = (craft.propellant_kg - dm).max(0.0);

            let now = time_warp.elapsed_years;
            let state = craft.state_at(now);
            let post = apply_maneuver_dv(&state, dv_km_s, 0.0, 0.0);
            if let Some(new_orbit) = state_to_kepler_elements(&post, craft.mu_au3_per_yr2) {
                craft.orbit = new_orbit;
                craft.epoch_years = now;
            }
        }

        // Update outer shell cutaway visibility
        let shell_vis = if craft.engine.cutaway_mode {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
        for mut sv in &mut outer_shells {
            *sv = shell_vis;
        }

        // Update internal LH2 liquid column height dynamically
        let prop_frac = (craft.propellant_kg / craft.max_propellant_kg.max(1.0)).clamp(0.0, 1.0) as f32;
        for (lh2, mut ltf) in &mut lh2_visuals {
            let h = (lh2.full_height_m * prop_frac).max(0.02);
            ltf.scale = Vec3::new(1.0, h, 1.0);
            ltf.translation.y = lh2.bottom_y_m + h * 0.5;
        }

        // Update emissive glow of fission core, radiators, feedlines, nozzle throat & vacuum plume
        if let Some(mut mat) = std_mats.get_mut(&dyn_mats.reactor_core_mat) {
            mat.emissive = LinearRgba::rgb(
                0.04 + 8.5 * t_norm.powf(1.6),
                0.12 + 3.8 * t_norm.powf(2.0),
                0.24 + 2.2 * t_norm.powf(2.4),
            );
        }
        if let Some(mut mat) = std_mats.get_mut(&dyn_mats.radiator_mat) {
            let glow = t_norm.powf(2.2);
            mat.emissive = LinearRgba::rgb(4.2 * glow, 0.85 * glow * glow, 0.08 * glow);
        }
        if let Some(mut mat) = std_mats.get_mut(&dyn_mats.feedline_mat) {
            let pulse = 0.5 + 0.5 * (time.elapsed_secs() * 14.0).sin();
            mat.emissive = LinearRgba::rgb(
                0.02 + 0.25 * th,
                0.08 + (1.2 + 0.5 * pulse) * th,
                0.16 + (2.4 + 0.8 * pulse) * th,
            );
        }
        if let Some(mut mat) = std_mats.get_mut(&dyn_mats.nozzle_throat_mat) {
            let hot = t_norm.powf(1.8);
            mat.emissive = LinearRgba::rgb(6.0 * hot, 1.6 * hot * hot, 0.2 * hot);
        }
        if let Some(mut pmat) = plume_mats.get_mut(&dyn_mats.plume_mat) {
            pmat.uniforms.params.x = th;
            pmat.uniforms.params.y = t_norm;
        }

        // Update local directional sunlight so spacecraft always receives true solar illumination
        if let Ok(mut light_tf) = sun_light_q.single_mut() {
            let to_sun = (craft.host_star_pos_ly - craft.world_pos_ly)
                .as_vec3()
                .normalize_or_zero();
            if to_sun != Vec3::ZERO {
                light_tf.look_to(-to_sun, Vec3::Y);
            }
        }

        // Place & scale the 18m craft assembly seamlessly in GPU floating-origin space!
        let gpu_pos = orbit.world_ly_to_gpu(craft.world_pos_ly);
        // Show 3D assembly once it spans > ~0.04 GPU units (~4 px on screen); below that the tactical diamond takes over
        if gpu_pos.length() < 6000.0 && meters_to_gpu * 18.0 > 0.04 {
            tf.translation = gpu_pos;
            tf.scale = Vec3::splat(meters_to_gpu);
            let vel_dir = craft.vel_au_per_year.as_vec3().normalize_or_zero();
            if vel_dir != Vec3::ZERO {
                tf.rotation = Quat::from_rotation_arc(Vec3::Y, vel_dir);
            }
            *vis = Visibility::Visible;
        } else {
            *vis = Visibility::Hidden;
        }
    }
}
