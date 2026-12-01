use std::f32::consts::FRAC_PI_2;

use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    window::PrimaryWindow,
};

use crate::{
    camera::OrbitCamera,
    catalog::{
        bv_to_kelvin, equatorial_to_bevy, is_notable_landmark, kelvin_to_linear_rgb, LandmarkStar,
        StarCatalog, StarData, PC_TO_LY,
    },
    materials::{MilkyWayMaterial, StarfieldMaterial},
    system_view::ViewMode,
};

#[derive(Resource, Default)]
pub struct SelectedStar(pub Option<Entity>);

#[derive(Resource, Default)]
pub struct HoveredStar(pub Option<Entity>);

/// Request emitted when double-clicking a star or zooming directly into it.
#[derive(Resource, Default)]
pub struct DiveIntoStarRequest(pub Option<Entity>);

#[derive(Resource, Default)]
struct LastStarClick(Option<(Entity, f64)>);

#[derive(Resource)]
pub struct StarMapSettings {
    /// Tactical reference rings & axes (off by default for pure deep-space cinema).
    pub show_grid: bool,
    /// Subtle floating labels for famous real stars / planets.
    pub show_labels: bool,
    /// Orbital lines inside Star System View.
    pub show_orbits: bool,
}

impl Default for StarMapSettings {
    fn default() -> Self {
        Self {
            show_grid: false,
            show_labels: true,
            show_orbits: true,
        }
    }
}

/// Handle to the single GPU starfield material so System View can shift the skybox origin.
#[derive(Resource)]
pub struct StarfieldMaterialHandle(pub Handle<StarfieldMaterial>);

#[derive(Component)]
struct MilkyWaySkybox;

pub struct StarfieldPlugin;

impl Plugin for StarfieldPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SelectedStar>()
            .init_resource::<HoveredStar>()
            .init_resource::<DiveIntoStarRequest>()
            .init_resource::<LastStarClick>()
            .init_resource::<StarMapSettings>()
            .add_systems(Startup, spawn_real_universe)
            .add_systems(
                Update,
                (
                    toggle_settings_system,
                    sync_skybox_to_camera_system,
                    pick_star_system.run_if(in_state(ViewMode::Interstellar)),
                    draw_interstellar_gizmos_system.run_if(in_state(ViewMode::Interstellar)),
                ),
            );
    }
}

fn build_gpu_starfield_mesh(catalog: &StarCatalog) -> Mesh {
    let n = catalog.full_stars.len();
    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(n * 4);
    let mut metas: Vec<[f32; 3]> = Vec::with_capacity(n * 4);
    let mut uvs: Vec<[f32; 2]> = Vec::with_capacity(n * 4);
    let mut colors: Vec<[f32; 4]> = Vec::with_capacity(n * 4);
    let mut indices: Vec<u32> = Vec::with_capacity(n * 6);

    const CORNERS: [[f32; 2]; 4] = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];

    for (idx, star) in catalog.full_stars.iter().enumerate() {
        let base = (idx * 4) as u32;
        let pos = [star.world_pos.x, star.world_pos.y, star.world_pos.z];
        let is_sol = if idx == 0 { 1.0 } else { 0.0 };
        let meta = [star.encoded_absmag, star.apparent_mag, is_sol];
        let linear = kelvin_to_linear_rgb(bv_to_kelvin(star.ci));
        let col = [linear.red, linear.green, linear.blue, 1.0];

        for corner in CORNERS {
            positions.push(pos);
            metas.push(meta);
            uvs.push(corner);
            colors.push(col);
        }

        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, metas);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

fn spawn_real_universe(
    mut commands: Commands,
    catalog: Res<StarCatalog>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut milky_materials: ResMut<Assets<MilkyWayMaterial>>,
    mut star_materials: ResMut<Assets<StarfieldMaterial>>,
    mut selected: ResMut<SelectedStar>,
) {
    // 1. Astronomically tilted procedural Milky Way galactic skybox
    let sky_mesh = meshes.add(Sphere::new(8500.0).mesh().ico(4).unwrap());
    let sky_mat = milky_materials.add(MilkyWayMaterial::default());
    commands.spawn((
        Mesh3d(sky_mesh),
        MeshMaterial3d(sky_mat),
        Transform::IDENTITY,
        NoFrustumCulling,
        MilkyWaySkybox,
    ));

    // 2. Single-draw-call GPU optical starfield for ALL 119,615 real HYG v4.4 stars
    let starfield_mesh = meshes.add(build_gpu_starfield_mesh(&catalog));
    let starfield_mat = star_materials.add(StarfieldMaterial::default());
    commands.insert_resource(StarfieldMaterialHandle(starfield_mat.clone()));
    commands.spawn((
        Mesh3d(starfield_mesh),
        MeshMaterial3d(starfield_mat),
        Transform::IDENTITY,
        NoFrustumCulling,
    ));

    // 3. Lightweight interactive metadata entities for 4,082 nearby & bright landmark stars
    for rec in &catalog.nearby {
        let is_sol = rec.id == 0;
        let world_pos = equatorial_to_bevy(rec.x_ly, rec.y_ly, rec.z_ly);
        let temp_kelvin = bv_to_kelvin(rec.ci);

        let star_data = StarData {
            id: rec.id,
            name: rec.name.clone(),
            proper: rec.proper.clone(),
            gl: rec.gl.clone(),
            bf: rec.bf.clone(),
            hip: rec.hip.clone(),
            con: rec.con.clone(),
            dist_ly: rec.dist_ly,
            dist_pc: rec.dist_pc,
            equatorial_ly: Vec3::new(rec.x_ly, rec.y_ly, rec.z_ly),
            world_pos,
            absmag: rec.absmag,
            mag: rec.mag,
            lum: rec.lum,
            spect: rec.spect.clone(),
            ci: rec.ci,
            temp_kelvin,
        };

        let mut cmd = commands.spawn(star_data);
        if is_notable_landmark(rec) {
            cmd.insert(LandmarkStar);
        }
        if is_sol {
            selected.0 = Some(cmd.id());
        }
    }
}

fn sync_skybox_to_camera_system(
    cam_query: Query<&Transform, (With<OrbitCamera>, Without<MilkyWaySkybox>)>,
    mut sky_query: Query<&mut Transform, With<MilkyWaySkybox>>,
) {
    let Ok(cam_tf) = cam_query.single() else {
        return;
    };
    if let Ok(mut sky_tf) = sky_query.single_mut() {
        sky_tf.translation = cam_tf.translation;
    }
}

fn toggle_settings_system(
    keys: Res<ButtonInput<KeyCode>>,
    view_mode: Res<State<ViewMode>>,
    mut settings: ResMut<StarMapSettings>,
) {
    if keys.just_pressed(KeyCode::KeyG) {
        match view_mode.get() {
            ViewMode::Interstellar => settings.show_grid = !settings.show_grid,
            ViewMode::StarSystem => settings.show_orbits = !settings.show_orbits,
        }
    }
    if keys.just_pressed(KeyCode::KeyL) {
        settings.show_labels = !settings.show_labels;
    }
}

fn pick_star_system(
    time: Res<Time>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    mut cam_query: Query<(&Camera, &GlobalTransform, &mut OrbitCamera)>,
    stars: Query<(Entity, &StarData)>,
    mut hovered: ResMut<HoveredStar>,
    mut selected: ResMut<SelectedStar>,
    mut last_click: ResMut<LastStarClick>,
    mut dive_req: ResMut<DiveIntoStarRequest>,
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

    let cam_pos = cam_gt.translation();
    let mut best: Option<(Entity, f32)> = None;
    let pick_radius_px = 18.0;

    for (entity, star) in &stars {
        if let Ok(screen_pos) = camera.world_to_viewport(cam_gt, star.world_pos) {
            let screen_dist = screen_pos.distance(cursor_pos);
            if screen_dist <= pick_radius_px {
                let cam_dist = cam_pos.distance(star.world_pos).max(0.1);
                let score = screen_dist + (cam_dist.ln() * 1.1) + (star.absmag * 0.12);
                if best.is_none_or(|(_, best_score)| score < best_score) {
                    best = Some((entity, score));
                }
            }
        }
    }

    hovered.0 = best.map(|(e, _)| e);

    if mouse_buttons.just_released(MouseButton::Left) && orbit.drag_distance < 6.0 {
        if let Some(hit) = hovered.0 {
            let now = time.elapsed_secs_f64();
            let is_double = last_click
                .0
                .is_some_and(|(prev, t)| prev == hit && (now - t) < 0.42);
            selected.0 = Some(hit);
            if let Ok((_, star)) = stars.get(hit) {
                // Single-click centers focus gently so scrolling immediately zooms right toward the clicked star!
                orbit.target_focus = star.world_pos;
            }
            if is_double {
                dive_req.0 = Some(hit);
                last_click.0 = None;
            } else {
                last_click.0 = Some((hit, now));
            }
        }
    }
}

fn draw_interstellar_gizmos_system(
    mut gizmos: Gizmos,
    settings: Res<StarMapSettings>,
    selected: Res<SelectedStar>,
    hovered: Res<HoveredStar>,
    stars: Query<&StarData>,
    cam_query: Query<&OrbitCamera>,
) {
    let Ok(orbit) = cam_query.single() else {
        return;
    };

    let plane_rot = Quat::from_rotation_x(FRAC_PI_2);

    if settings.show_grid {
        // First Parsec ring (3.2616 ly)
        gizmos
            .circle(
                Isometry3d::new(Vec3::ZERO, plane_rot),
                PC_TO_LY,
                Color::srgba(0.28, 0.78, 0.95, 0.30),
            )
            .resolution(96);

        for &(r_ly, alpha) in &[
            (10.0, 0.14),
            (25.0, 0.12),
            (50.0, 0.10),
            (100.0, 0.08),
            (250.0, 0.06),
        ] {
            gizmos
                .circle(
                    Isometry3d::new(Vec3::ZERO, plane_rot),
                    r_ly,
                    Color::srgba(0.45, 0.62, 0.80, alpha),
                )
                .resolution(128);
        }

        let axis_color = Color::srgba(0.35, 0.50, 0.68, 0.10);
        gizmos.line(Vec3::new(-100.0, 0.0, 0.0), Vec3::new(100.0, 0.0, 0.0), axis_color);
        gizmos.line(Vec3::new(0.0, 0.0, -100.0), Vec3::new(0.0, 0.0, 100.0), axis_color);
    }

    // Subtle hovered reticle
    if let Some(h_entity) = hovered.0 {
        if selected.0 != Some(h_entity) {
            if let Ok(star) = stars.get(h_entity) {
                let d = orbit.focus.distance(star.world_pos).max(orbit.radius);
                let r = (d * 0.014).clamp(0.08, 6.0);
                gizmos.circle(
                    Isometry3d::new(star.world_pos, plane_rot),
                    r,
                    Color::srgba(0.78, 0.92, 1.0, 0.45),
                );
            }
        }
    }

    // Selected star subtle targeting ring (+ equatorial drop line only when grid is active)
    if let Some(s_entity) = selected.0 {
        if let Ok(star) = stars.get(s_entity) {
            let d = orbit.focus.distance(star.world_pos).max(orbit.radius);
            let r = (d * 0.011).clamp(0.06, 5.5);
            gizmos
                .circle(
                    Isometry3d::new(star.world_pos, plane_rot),
                    r,
                    Color::srgba(0.42, 0.88, 1.0, 0.48),
                )
                .resolution(48);

            if settings.show_grid {
                let foot = Vec3::new(star.world_pos.x, 0.0, star.world_pos.z);
                gizmos.line(star.world_pos, foot, Color::srgba(0.35, 0.82, 1.0, 0.32));
                if star.id != 0 {
                    gizmos.line(
                        Vec3::ZERO,
                        star.world_pos,
                        Color::srgba(0.95, 0.78, 0.38, 0.28),
                    );
                }
            }
        }
    }
}
