use std::f32::consts::FRAC_PI_2;

use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    math::DVec3,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    window::PrimaryWindow,
};

use crate::{
    camera::{OrbitCamera, UniverseStage, AU_IN_LY, PC_IN_LY},
    catalog::{
        bv_to_kelvin, equatorial_to_bevy, is_notable_landmark, kelvin_to_linear_rgb, LandmarkStar,
        StarCatalog, StarData,
    },
    craft::{HoveredCraft, SelectedCraft},
    materials::{MilkyWayMaterial, StarfieldMaterial},
    system_view::{HoveredBody, SelectedBody},
};

#[derive(Resource, Default)]
pub struct SelectedStar(pub Option<Entity>);

#[derive(Resource, Default)]
pub struct HoveredStar(pub Option<Entity>);

#[derive(Resource, Default)]
struct LastStarClick(Option<(Entity, f64)>);

#[derive(Resource)]
pub struct StarMapSettings {
    /// Interstellar reference rings (1 pc, 10/25/50/100 ly) — off by default for pure deep space.
    pub show_grid: bool,
    /// Subtle floating labels for famous stars & visible planets.
    pub show_labels: bool,
    /// Subtle Keplerian orbital ellipses when viewing planetary systems.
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

#[derive(Resource)]
pub struct StarfieldMaterialHandle(pub Handle<StarfieldMaterial>);

#[derive(Component)]
struct MilkyWaySkybox;

pub struct StarfieldPlugin;

impl Plugin for StarfieldPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SelectedStar>()
            .init_resource::<HoveredStar>()
            .init_resource::<LastStarClick>()
            .init_resource::<StarMapSettings>()
            .add_systems(Startup, spawn_real_universe)
            .add_systems(
                Update,
                (
                    toggle_settings_system,
                    sync_starfield_and_skybox_system,
                    pick_star_system,
                    draw_interstellar_gizmos_system,
                )
                    .in_set(UniverseStage::SyncRender),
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
    asset_server: Res<AssetServer>,
    catalog: Res<StarCatalog>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut milky_materials: ResMut<Assets<MilkyWayMaterial>>,
    mut star_materials: ResMut<Assets<StarfieldMaterial>>,
    mut selected: ResMut<SelectedStar>,
) {
    // 1. Real NASA SVS 4851 (ESA Gaia DR2) 4K J2000 Milky Way skybox
    let sky_mesh = meshes.add(Sphere::new(8500.0).mesh().ico(4).unwrap());
    let sky_tex: Handle<Image> = asset_server.load("textures/milky_way_gaia_4k.png");
    let sky_mat = milky_materials.add(MilkyWayMaterial::new(sky_tex));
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

fn sync_starfield_and_skybox_system(
    cam_query: Query<(&Transform, &OrbitCamera), Without<MilkyWaySkybox>>,
    mut sky_query: Query<&mut Transform, With<MilkyWaySkybox>>,
    sf_handle: Res<StarfieldMaterialHandle>,
    mut sf_mats: ResMut<Assets<StarfieldMaterial>>,
) {
    let Ok((cam_tf, orbit)) = cam_query.single() else {
        return;
    };
    if let Ok(mut sky_tf) = sky_query.single_mut() {
        sky_tf.translation = cam_tf.translation;
    }

    if let Some(mut sf) = sf_mats.get_mut(&sf_handle.0) {
        let cam_ly = orbit.camera_pos_ly();
        sf.params.ly_to_gpu = orbit.ly_to_gpu() as f32;
        sf.params.focus_ly_x = orbit.focus_ly.x as f32;
        sf.params.focus_ly_y = orbit.focus_ly.y as f32;
        sf.params.focus_ly_z = orbit.focus_ly.z as f32;
        sf.params.cam_ly_x = cam_ly.x as f32;
        sf.params.cam_ly_y = cam_ly.y as f32;
        sf.params.cam_ly_z = cam_ly.z as f32;
    }
}

fn toggle_settings_system(
    keys: Res<ButtonInput<KeyCode>>,
    mut settings: ResMut<StarMapSettings>,
) {
    if keys.just_pressed(KeyCode::KeyG) {
        settings.show_grid = !settings.show_grid;
    }
    if keys.just_pressed(KeyCode::KeyO) {
        settings.show_orbits = !settings.show_orbits;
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
    hovered_body: Res<HoveredBody>,
    hovered_craft: Res<HoveredCraft>,
    mut selected_body: ResMut<SelectedBody>,
    mut selected_craft: ResMut<SelectedCraft>,
    mut hovered: ResMut<HoveredStar>,
    mut selected: ResMut<SelectedStar>,
    mut last_click: ResMut<LastStarClick>,
) {
    // If cursor is hovering a closer planet/moon/spacecraft, let those take precedence
    if hovered_body.0.is_some() || hovered_craft.0.is_some() {
        hovered.0 = None;
        return;
    }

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

    let cam_ly = orbit.camera_pos_ly();
    let mut best: Option<(Entity, f32)> = None;
    let pick_radius_px = 18.0;

    for (entity, star) in &stars {
        let star_ly = star.world_pos.as_dvec3();
        let rel_focus = star_ly - orbit.focus_ly;
        let focus_dist_ly = rel_focus.length();
        let gpu_pos = if focus_dist_ly > 1e-7 {
            let gpu_dist = (focus_dist_ly * orbit.ly_to_gpu()).min(4200.0);
            ((rel_focus / focus_dist_ly) * gpu_dist).as_vec3()
        } else {
            Vec3::ZERO
        };

        if let Ok(screen_pos) = camera.world_to_viewport(cam_gt, gpu_pos) {
            let screen_dist = screen_pos.distance(cursor_pos);
            if screen_dist <= pick_radius_px {
                let cam_dist = cam_ly.distance(star_ly).max(0.001) as f32;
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
            selected_body.0 = None;
            selected_craft.0 = None;
            orbit.tracking_body = None;
            if let Ok((_, star)) = stars.get(hit) {
                orbit.target_focus_ly = star.world_pos.as_dvec3();
                // Double-click glides smoothly right down into planetary-system scale (~18 AU)
                // with ZERO orientation change or mode switch!
                if is_double {
                    orbit.target_radius_ly = 18.0 * AU_IN_LY;
                    last_click.0 = None;
                } else {
                    last_click.0 = Some((hit, now));
                }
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
    let ly_to_gpu = orbit.ly_to_gpu();

    // Only draw galactic distance rings when zoomed to interstellar scale (> 0.05 ly)
    if settings.show_grid && orbit.radius_ly > 0.05 {
        let sol_gpu = orbit.world_ly_to_gpu(DVec3::ZERO);

        // First Parsec ring (3.2616 ly)
        let pc_r = (PC_IN_LY * ly_to_gpu) as f32;
        if pc_r > 0.05 && pc_r < 3500.0 {
            gizmos
                .circle(
                    Isometry3d::new(sol_gpu, plane_rot),
                    pc_r,
                    Color::srgba(0.28, 0.78, 0.95, 0.30),
                )
                .resolution(96);
        }

        for &(r_ly, alpha) in &[
            (10.0_f64, 0.14_f32),
            (25.0, 0.12),
            (50.0, 0.10),
            (100.0, 0.08),
            (250.0, 0.06),
        ] {
            let r_gpu = (r_ly * ly_to_gpu) as f32;
            if r_gpu > 0.08 && r_gpu < 3500.0 {
                gizmos
                    .circle(
                        Isometry3d::new(sol_gpu, plane_rot),
                        r_gpu,
                        Color::srgba(0.45, 0.62, 0.80, alpha),
                    )
                    .resolution(128);
            }
        }
    }

    // Reticles only shown when at interstellar scale (> 0.02 ly) so they don't clutter planetary close-ups
    if orbit.radius_ly > 0.02 {
        if let Some(h_entity) = hovered.0 {
            if selected.0 != Some(h_entity) {
                if let Ok(star) = stars.get(h_entity) {
                    let pos_gpu = orbit.world_ly_to_gpu(star.world_pos.as_dvec3());
                    if pos_gpu.length() < 3500.0 {
                        gizmos.circle(
                            Isometry3d::new(pos_gpu, plane_rot),
                            0.14,
                            Color::srgba(0.78, 0.92, 1.0, 0.45),
                        );
                    }
                }
            }
        }

        if let Some(s_entity) = selected.0 {
            if let Ok(star) = stars.get(s_entity) {
                let pos_gpu = orbit.world_ly_to_gpu(star.world_pos.as_dvec3());
                if pos_gpu.length() < 3500.0 {
                    gizmos
                        .circle(
                            Isometry3d::new(pos_gpu, plane_rot),
                            0.18,
                            Color::srgba(0.42, 0.88, 1.0, 0.48),
                        )
                        .resolution(48);
                }
            }
        }
    }
}
