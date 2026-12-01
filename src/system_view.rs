use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::{prelude::*, window::PrimaryWindow};

use crate::{
    camera::OrbitCamera,
    catalog::{kelvin_to_linear_rgb, StarData},
    materials::{
        CoronaMaterial, CoronaUniforms, PhotosphereMaterial, PhotosphereUniforms,
        StarfieldMaterial,
    },
    starfield::{DiveIntoStarRequest, SelectedStar, StarMapSettings, StarfieldMaterialHandle},
    systems_data::{blueprint_for_star, BodySpec},
};

#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ViewMode {
    #[default]
    Interstellar,
    StarSystem,
}

#[derive(Resource, Default)]
pub struct ActiveSystem {
    pub star_entity: Option<Entity>,
    pub star_name: String,
    pub star_spect: String,
    pub star_temp_k: f32,
    pub star_dist_ly: f32,
    pub star_world_pos: Vec3,
    pub summary: String,
}

#[derive(Resource)]
pub struct SystemTimeWarp {
    /// Simulated years elapsed per real second.
    pub years_per_sec: f32,
    pub paused: bool,
    pub elapsed_years: f32,
}

impl Default for SystemTimeWarp {
    fn default() -> Self {
        Self {
            years_per_sec: 0.15,
            paused: false,
            elapsed_years: 0.0,
        }
    }
}

#[derive(Resource, Default)]
pub struct SelectedBody(pub Option<Entity>);

#[derive(Resource, Default)]
pub struct HoveredBody(pub Option<Entity>);

/// Marker for every entity spawned inside `ViewMode::StarSystem` (auto-despawned on exit).
#[derive(Component)]
pub struct SystemEntity;

/// Billboarded additive corona quad that always faces the active camera.
#[derive(Component)]
pub struct CoronaBillboard;

/// Orbiting planetary or companion star body inside `ViewMode::StarSystem`.
#[derive(Component, Clone)]
pub struct OrbitingBody {
    pub name: String,
    pub category: String,
    pub semi_major_au: f32,
    pub visual_orbit: f32,
    pub eccentricity: f32,
    pub inclination_rad: f32,
    pub period_years: f32,
    pub phase_offset: f32,
    pub visual_radius: f32,
    pub radius_earth: f32,
    pub is_companion_star: bool,
    pub notes: String,
}

/// Marker for Earth's Moon orbiting Earth.
#[derive(Component)]
struct LocalMoon {
    parent_body: Entity,
    orbit_radius: f32,
    period_years: f32,
}

pub struct StarSystemPlugin;

impl Plugin for StarSystemPlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<ViewMode>()
            .init_resource::<ActiveSystem>()
            .init_resource::<SystemTimeWarp>()
            .init_resource::<SelectedBody>()
            .init_resource::<HoveredBody>()
            .add_systems(OnEnter(ViewMode::StarSystem), enter_star_system)
            .add_systems(OnExit(ViewMode::StarSystem), exit_star_system)
            .add_systems(
                Update,
                (
                    view_mode_transition_input_system,
                    (
                        time_warp_input_system,
                        update_kepler_orbits_system,
                        update_local_moons_system,
                        billboard_coronas_system,
                        pick_body_system,
                        draw_system_orbits_gizmos_system,
                    )
                        .run_if(in_state(ViewMode::StarSystem)),
                ),
            );
    }
}

fn view_mode_transition_input_system(
    keys: Res<ButtonInput<KeyCode>>,
    view_mode: Res<State<ViewMode>>,
    mut next_state: ResMut<NextState<ViewMode>>,
    mut selected_star: ResMut<SelectedStar>,
    mut dive_req: ResMut<DiveIntoStarRequest>,
    stars: Query<(Entity, &StarData)>,
    cam_query: Query<&OrbitCamera>,
    mut active_system: ResMut<ActiveSystem>,
) {
    let Ok(orbit) = cam_query.single() else {
        return;
    };

    match view_mode.get() {
        ViewMode::Interstellar => {
            // 1. Explicit Enter / I / Double-click dive
            let mut target_to_dive = dive_req.0.take();
            if target_to_dive.is_none()
                && (keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::KeyI))
            {
                target_to_dive = selected_star.0;
            }

            // 2. Seamless zoom-in auto-dive: scrolling right up to any star (< 0.85 ly) dives in!
            if target_to_dive.is_none()
                && orbit.scale_transition_cooldown <= 0.0
                && orbit.radius < 0.85
            {
                // Find the closest interactive star to the camera focus (within 1.5 ly)
                let mut nearest: Option<(Entity, f32)> = None;
                for (entity, star) in &stars {
                    let d = orbit.focus.distance(star.world_pos);
                    if d < 1.5 && nearest.is_none_or(|(_, bd)| d < bd) {
                        nearest = Some((entity, d));
                    }
                }
                if let Some((e, _)) = nearest {
                    selected_star.0 = Some(e);
                    target_to_dive = Some(e);
                }
            }

            if let Some(entity) = target_to_dive {
                if let Ok((_, star)) = stars.get(entity) {
                    let bp = blueprint_for_star(&star.proper, &star.bf, &star.spect, star.lum);
                    active_system.star_entity = Some(entity);
                    active_system.star_name = star.name.clone();
                    active_system.star_spect = if star.spect.is_empty() {
                        "Unknown".into()
                    } else {
                        star.spect.clone()
                    };
                    active_system.star_temp_k = star.temp_kelvin;
                    active_system.star_dist_ly = star.dist_ly;
                    active_system.star_world_pos = star.world_pos;
                    active_system.summary = bp.summary.to_string();
                    next_state.set(ViewMode::StarSystem);
                }
            }
        }
        ViewMode::StarSystem => {
            // Exit via Esc/Backspace OR smoothly zooming all the way out past 135 units!
            if keys.just_pressed(KeyCode::Escape)
                || keys.just_pressed(KeyCode::Backspace)
                || (orbit.scale_transition_cooldown <= 0.0 && orbit.radius > 135.0)
            {
                next_state.set(ViewMode::Interstellar);
            }
        }
    }
}

fn spawn_boiling_star(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    photo_mats: &mut Assets<PhotosphereMaterial>,
    corona_mats: &mut Assets<CoronaMaterial>,
    position: Vec3,
    radius: f32,
    temp_k: f32,
    light_intensity: f32,
) -> Entity {
    let base_lin = kelvin_to_linear_rgb(temp_k);
    let edge_lin = kelvin_to_linear_rgb((temp_k * 0.72).max(1900.0));

    let star_mesh = meshes.add(Sphere::new(radius).mesh().ico(5).unwrap());
    let photo_mat = photo_mats.add(PhotosphereMaterial {
        uniforms: PhotosphereUniforms {
            core_color: Vec4::new(
                (base_lin.red * 1.15).min(1.0),
                (base_lin.green * 1.12).min(1.0),
                (base_lin.blue * 1.10).min(1.0),
                1.0,
            ),
            edge_color: Vec4::new(edge_lin.red, edge_lin.green * 0.85, edge_lin.blue * 0.75, 1.0),
            params: Vec4::new(2.7, 0.35, 5.5, 0.0),
        },
    });

    let corona_size = radius * 7.8;
    let corona_mesh = meshes.add(Rectangle::new(corona_size, corona_size));
    let corona_mat = corona_mats.add(CoronaMaterial {
        uniforms: CoronaUniforms {
            color: Vec4::new(base_lin.red, base_lin.green, base_lin.blue, 1.0),
            params: Vec4::new(2.2, 0.45, 0.0, 0.0),
        },
    });

    let star_entity = commands
        .spawn((
            Mesh3d(star_mesh),
            MeshMaterial3d(photo_mat),
            Transform::from_translation(position),
            SystemEntity,
        ))
        .with_children(|parent| {
            parent.spawn((
                Mesh3d(corona_mesh),
                MeshMaterial3d(corona_mat),
                Transform::IDENTITY,
                CoronaBillboard,
            ));
            if light_intensity > 0.0 {
                parent.spawn((
                    PointLight {
                        color: Color::from(base_lin),
                        intensity: light_intensity,
                        range: 400.0,
                        radius: radius * 0.8,
                        shadow_maps_enabled: false,
                        ..default()
                    },
                    Transform::IDENTITY,
                ));
            }
        })
        .id();

    star_entity
}

fn enter_star_system(
    mut commands: Commands,
    active_system: Res<ActiveSystem>,
    stars: Query<&StarData>,
    starfield_handle: Res<StarfieldMaterialHandle>,
    mut starfield_mats: ResMut<Assets<StarfieldMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut std_mats: ResMut<Assets<StandardMaterial>>,
    mut photo_mats: ResMut<Assets<PhotosphereMaterial>>,
    mut corona_mats: ResMut<Assets<CoronaMaterial>>,
    mut time_warp: ResMut<SystemTimeWarp>,
    mut selected_body: ResMut<SelectedBody>,
    mut hovered_body: ResMut<HoveredBody>,
    mut cam_query: Query<&mut OrbitCamera>,
) {
    let Some(star_entity) = active_system.star_entity else {
        return;
    };
    let Ok(star) = stars.get(star_entity) else {
        return;
    };

    // Shift the 119,615-star real galaxy skybox to the exact astronomical vantage point of this star!
    if let Some(mut sf_mat) = starfield_mats.get_mut(&starfield_handle.0) {
        sf_mat.params.skybox_mode = 1.0;
        sf_mat.params.system_origin_x = star.world_pos.x;
        sf_mat.params.system_origin_y = star.world_pos.y;
        sf_mat.params.system_origin_z = star.world_pos.z;
        sf_mat.params.brightness = 0.82;
    }

    let bp = blueprint_for_star(&star.proper, &star.bf, &star.spect, star.lum);

    // Choose a pleasant default time warp based on orbital period scale
    time_warp.paused = false;
    time_warp.elapsed_years = 0.0;
    time_warp.years_per_sec = if let Some(first) = bp.bodies.first() {
        (first.period_years * 0.14).clamp(0.001, 2.0)
    } else {
        0.1
    };
    selected_body.0 = None;
    hovered_body.0 = None;

    // 1. Spawn the host boiling 3D star at (0, 0, 0)
    spawn_boiling_star(
        &mut commands,
        &mut meshes,
        &mut photo_mats,
        &mut corona_mats,
        Vec3::ZERO,
        bp.star_visual_radius,
        star.temp_kelvin,
        6_500_000.0,
    );

    // Subtle cosmic ambient so dark night-sides remain barely legible against deep space
    commands.insert_resource(GlobalAmbientLight {
        color: Color::srgb(0.45, 0.55, 0.72),
        brightness: 16.0,
        affects_lightmapped_meshes: false,
    });

    // 2. Spawn all real orbiting planets & binary companions
    let planet_sphere = meshes.add(Sphere::new(1.0).mesh().ico(4).unwrap());

    for (idx, body) in bp.bodies.iter().enumerate() {
        let phase = (idx as f32) * 1.87 + 0.55;
        let orbit_comp = OrbitingBody {
            name: body.name.to_string(),
            category: body.category.to_string(),
            semi_major_au: body.semi_major_au,
            visual_orbit: body.visual_orbit,
            eccentricity: body.eccentricity,
            inclination_rad: body.inclination_deg.to_radians(),
            period_years: body.period_years,
            phase_offset: phase,
            visual_radius: body.visual_radius,
            radius_earth: body.radius_earth,
            is_companion_star: body.is_companion_star,
            notes: body.notes.to_string(),
        };

        let init_pos = kepler_position(&orbit_comp, 0.0);

        let entity = if body.is_companion_star {
            let e = spawn_boiling_star(
                &mut commands,
                &mut meshes,
                &mut photo_mats,
                &mut corona_mats,
                init_pos,
                body.visual_radius,
                body.companion_temp_k,
                2_200_000.0,
            );
            commands.entity(e).insert(orbit_comp);
            e
        } else {
            let mat = std_mats.add(StandardMaterial {
                base_color: body.color,
                perceptual_roughness: body.roughness,
                metallic: 0.05,
                ..default()
            });

            let e = commands
                .spawn((
                    Mesh3d(planet_sphere.clone()),
                    MeshMaterial3d(mat),
                    Transform::from_translation(init_pos)
                        .with_scale(Vec3::splat(body.visual_radius)),
                    orbit_comp,
                    SystemEntity,
                ))
                .id();

            // Add translucent planetary rings (Saturn / Uranus / AEgir)
            if body.has_rings {
                spawn_planet_ring(&mut commands, &mut meshes, &mut std_mats, e, body);
            }

            // Add Earth's Moon!
            if body.name == "Earth" {
                let moon_mat = std_mats.add(StandardMaterial {
                    base_color: Color::srgb(0.68, 0.68, 0.66),
                    perceptual_roughness: 0.94,
                    ..default()
                });
                commands.spawn((
                    Mesh3d(planet_sphere.clone()),
                    MeshMaterial3d(moon_mat),
                    Transform::from_translation(init_pos + Vec3::X * 0.95)
                        .with_scale(Vec3::splat(0.095)),
                    LocalMoon {
                        parent_body: e,
                        orbit_radius: 0.95,
                        period_years: 0.0748,
                    },
                    SystemEntity,
                ));
            }

            e
        };

        if body.name == "Earth" || (idx == 0 && selected_body.0.is_none()) {
            selected_body.0 = Some(entity);
        }
    }

    // Frame the newly entered star system cinematically
    if let Ok(mut orbit) = cam_query.single_mut() {
        orbit.focus = Vec3::ZERO;
        orbit.target_focus = Vec3::ZERO;
        orbit.tracking_body = None;
        let ideal_r = bp
            .bodies
            .last()
            .map(|b| (b.visual_orbit * 0.95).clamp(16.0, 48.0))
            .unwrap_or(bp.star_visual_radius * 4.2);
        orbit.radius = ideal_r * 1.45;
        orbit.target_radius = ideal_r;
        orbit.orientation = Quat::from_euler(EulerRot::YXZ, 0.75, -0.36, 0.0);
        orbit.scale_transition_cooldown = 0.65;
    }
}

fn spawn_planet_ring(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    std_mats: &mut Assets<StandardMaterial>,
    parent: Entity,
    body: &BodySpec,
) {
    // Annulus is in XY plane; rotate to planet equatorial plane with slight realistic tilt
    let ring_mesh = meshes.add(Annulus::new(1.42, 2.38));
    let ring_mat = std_mats.add(StandardMaterial {
        base_color: body.ring_color,
        alpha_mode: AlphaMode::Blend,
        double_sided: true,
        cull_mode: None,
        perceptual_roughness: 0.85,
        ..default()
    });
    let tilt = if body.name == "Uranus" {
        Quat::from_rotation_x(0.15)
    } else {
        Quat::from_rotation_x(FRAC_PI_2 - 0.42)
    };
    commands.entity(parent).with_children(|p| {
        p.spawn((
            Mesh3d(ring_mesh),
            MeshMaterial3d(ring_mat),
            Transform::from_rotation(tilt),
        ));
    });
}

fn exit_star_system(
    mut commands: Commands,
    system_entities: Query<Entity, With<SystemEntity>>,
    active_system: Res<ActiveSystem>,
    starfield_handle: Res<StarfieldMaterialHandle>,
    mut starfield_mats: ResMut<Assets<StarfieldMaterial>>,
    mut cam_query: Query<&mut OrbitCamera>,
) {
    for entity in &system_entities {
        commands.entity(entity).despawn();
    }

    // Restore true 3D interstellar starfield
    if let Some(mut sf_mat) = starfield_mats.get_mut(&starfield_handle.0) {
        sf_mat.params.skybox_mode = 0.0;
        sf_mat.params.brightness = 1.05;
    }

    // Return camera cleanly to the star we just exited
    if let Ok(mut orbit) = cam_query.single_mut() {
        orbit.tracking_body = None;
        orbit.focus = active_system.star_world_pos;
        orbit.target_focus = active_system.star_world_pos;
        orbit.radius = 2.8;
        orbit.target_radius = 6.0;
        orbit.scale_transition_cooldown = 0.65;
    }
}

/// Solves Kepler's equation `M = E - e*sin(E)` via Newton-Raphson for accurate elliptical motion.
pub fn kepler_position(body: &OrbitingBody, elapsed_years: f32) -> Vec3 {
    let mean_anomaly = (elapsed_years / body.period_years.max(0.0001)) * TAU + body.phase_offset;
    let e = body.eccentricity.clamp(0.0, 0.92);

    let mut eccentric_anomaly = mean_anomaly;
    for _ in 0..5 {
        let f = eccentric_anomaly - e * eccentric_anomaly.sin() - mean_anomaly;
        let df = 1.0 - e * eccentric_anomaly.cos();
        eccentric_anomaly -= f / df.max(1e-4);
    }

    let a = body.visual_orbit;
    let b = a * (1.0 - e * e).sqrt();
    let x = a * (eccentric_anomaly.cos() - e);
    let z = b * eccentric_anomaly.sin();

    // Apply orbital inclination around X axis
    let inc = body.inclination_rad;
    Vec3::new(x, z * inc.sin(), z * inc.cos())
}

fn time_warp_input_system(
    keys: Res<ButtonInput<KeyCode>>,
    mut time_warp: ResMut<SystemTimeWarp>,
) {
    if keys.just_pressed(KeyCode::Space) {
        time_warp.paused = !time_warp.paused;
    }
    if keys.just_pressed(KeyCode::BracketRight) || keys.just_pressed(KeyCode::Equal) {
        time_warp.years_per_sec = (time_warp.years_per_sec * 2.0).min(128.0);
    }
    if keys.just_pressed(KeyCode::BracketLeft) || keys.just_pressed(KeyCode::Minus) {
        time_warp.years_per_sec = (time_warp.years_per_sec * 0.5).max(0.0005);
    }
}

fn update_kepler_orbits_system(
    time: Res<Time>,
    mut time_warp: ResMut<SystemTimeWarp>,
    mut bodies: Query<(&OrbitingBody, &mut Transform)>,
) {
    if !time_warp.paused {
        time_warp.elapsed_years += time.delta_secs() * time_warp.years_per_sec;
    }

    for (body, mut tf) in &mut bodies {
        tf.translation = kepler_position(body, time_warp.elapsed_years);
    }
}

fn update_local_moons_system(
    time_warp: Res<SystemTimeWarp>,
    bodies: Query<&Transform, (With<OrbitingBody>, Without<LocalMoon>)>,
    mut moons: Query<(&LocalMoon, &mut Transform)>,
) {
    for (moon, mut tf) in &mut moons {
        if let Ok(parent_tf) = bodies.get(moon.parent_body) {
            let angle = (time_warp.elapsed_years / moon.period_years) * TAU;
            tf.translation = parent_tf.translation
                + Vec3::new(
                    angle.cos() * moon.orbit_radius,
                    angle.sin() * moon.orbit_radius * 0.09,
                    angle.sin() * moon.orbit_radius,
                );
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

fn pick_body_system(
    windows: Query<&Window, With<PrimaryWindow>>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    mut cam_query: Query<(&Camera, &GlobalTransform, &mut OrbitCamera)>,
    bodies: Query<(Entity, &OrbitingBody, &Transform)>,
    mut hovered: ResMut<HoveredBody>,
    mut selected: ResMut<SelectedBody>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    let Some(cursor_pos) = window.cursor_position() else {
        hovered.0 = None;
        return;
    };
    let Ok((camera, cam_gt, mut orbit)) = cam_query.single_mut() else {
        return;
    };

    let mut best: Option<(Entity, f32)> = None;
    for (entity, _, tf) in &bodies {
        if let Ok(screen_pos) = camera.world_to_viewport(cam_gt, tf.translation) {
            let d = screen_pos.distance(cursor_pos);
            if d <= 22.0 && best.is_none_or(|(_, bd)| d < bd) {
                best = Some((entity, d));
            }
        }
    }

    hovered.0 = best.map(|(e, _)| e);

    if mouse_buttons.just_released(MouseButton::Left) && orbit.drag_distance < 6.0 {
        if let Some(hit) = hovered.0 {
            let already_selected = selected.0 == Some(hit);
            selected.0 = Some(hit);
            // Clicking an already-selected planet smoothly zooms in & follows it!
            if already_selected {
                if let Ok((_, body, tf)) = bodies.get(hit) {
                    orbit.tracking_body = Some(hit);
                    orbit.target_focus = tf.translation;
                    orbit.target_radius = (body.visual_radius * 3.8).clamp(0.8, 10.0);
                }
            }
        }
    }
}

fn draw_system_orbits_gizmos_system(
    mut gizmos: Gizmos,
    settings: Res<StarMapSettings>,
    selected_body: Res<SelectedBody>,
    bodies: Query<(Entity, &OrbitingBody, &Transform)>,
) {
    if !settings.show_orbits {
        return;
    }

    const SEGMENTS: usize = 96;
    for (entity, body, tf) in &bodies {
        let is_selected = selected_body.0 == Some(entity);
        let color = if is_selected {
            Color::srgba(0.45, 0.88, 1.0, 0.55)
        } else if body.is_companion_star {
            Color::srgba(0.95, 0.72, 0.42, 0.30)
        } else {
            Color::srgba(0.42, 0.58, 0.76, 0.20)
        };

        let mut prev = kepler_position(body, 0.0);
        for i in 1..=SEGMENTS {
            let t = (i as f32 / SEGMENTS as f32) * body.period_years;
            let next = kepler_position(body, t);
            gizmos.line(prev, next, color);
            prev = next;
        }

        if is_selected {
            gizmos.circle(
                Isometry3d::new(tf.translation, Quat::from_rotation_x(FRAC_PI_2)),
                body.visual_radius * 2.1,
                Color::srgba(0.45, 0.90, 1.0, 0.72),
            );
        }
    }
}
