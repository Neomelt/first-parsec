use bevy::{
    core_pipeline::tonemapping::Tonemapping,
    input::mouse::{MouseMotion, MouseScrollUnit, MouseWheel},
    post_process::bloom::Bloom,
    prelude::*,
};

use crate::{
    catalog::{LandmarkStar, StarData},
    starfield::SelectedStar,
    system_view::{OrbitingBody, SelectedBody, ViewMode},
};

#[derive(Component)]
pub struct OrbitCamera {
    pub focus: Vec3,
    pub target_focus: Vec3,
    /// Free 3D quaternion orientation (zero gimbal lock — orbit & tumble from any angle).
    pub orientation: Quat,
    pub radius: f32,
    pub target_radius: f32,
    pub dragging_orbit: bool,
    pub drag_distance: f32,
    /// When focusing an orbiting planet in StarSystem view, follow it smoothly.
    pub tracking_body: Option<Entity>,
    /// Cooldown preventing instant bounce on auto-dive / auto-exit zoom threshold.
    pub scale_transition_cooldown: f32,
}

impl Default for OrbitCamera {
    fn default() -> Self {
        // Aim across Sol toward the luminous Milky Way Galactic Center & Alpha Centauri
        let init_rot = Quat::from_euler(EulerRot::YXZ, 2.35, -0.18, 0.0);
        Self {
            focus: Vec3::ZERO,
            target_focus: Vec3::ZERO,
            orientation: init_rot,
            radius: 14.0,
            target_radius: 14.0,
            dragging_orbit: false,
            drag_distance: 0.0,
            tracking_body: None,
            scale_transition_cooldown: 0.0,
        }
    }
}

#[derive(Resource, Default)]
struct LandmarkCycleIndex(usize);

pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LandmarkCycleIndex>()
            .add_systems(Startup, spawn_camera)
            .add_systems(
                Update,
                (
                    camera_controls_system,
                    camera_shortcuts_system,
                    camera_track_body_system,
                    camera_apply_transform_system,
                )
                    .chain(),
            );
    }
}

fn spawn_camera(mut commands: Commands) {
    let orbit = OrbitCamera::default();
    let transform = compute_camera_transform(&orbit);

    commands.spawn((
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            fov: 48.0_f32.to_radians(),
            near: 0.02,
            far: 12000.0,
            ..default()
        }),
        Tonemapping::TonyMcMapface,
        Bloom {
            intensity: 0.24,
            low_frequency_boost: 0.48,
            ..Bloom::NATURAL
        },
        transform,
        orbit,
    ));
}

fn compute_camera_transform(orbit: &OrbitCamera) -> Transform {
    let offset = orbit.orientation * Vec3::new(0.0, 0.0, orbit.radius);
    let pos = orbit.focus + offset;
    Transform {
        translation: pos,
        rotation: orbit.orientation,
        scale: Vec3::ONE,
    }
}

fn camera_controls_system(
    time: Res<Time>,
    view_mode: Res<State<ViewMode>>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut motion_reader: MessageReader<MouseMotion>,
    mut wheel_reader: MessageReader<MouseWheel>,
    mut query: Query<&mut OrbitCamera>,
) {
    let Ok(mut orbit) = query.single_mut() else {
        return;
    };

    let dt = time.delta_secs();
    if orbit.scale_transition_cooldown > 0.0 {
        orbit.scale_transition_cooldown = (orbit.scale_transition_cooldown - dt).max(0.0);
    }

    let (min_r, max_r) = match view_mode.get() {
        ViewMode::Interstellar => (0.25, 2200.0),
        ViewMode::StarSystem => (0.45, 165.0),
    };

    let mut total_delta = Vec2::ZERO;
    for ev in motion_reader.read() {
        total_delta += ev.delta;
    }

    if mouse_buttons.just_pressed(MouseButton::Left) {
        orbit.dragging_orbit = true;
        orbit.drag_distance = 0.0;
    }
    if mouse_buttons.just_released(MouseButton::Left) {
        orbit.dragging_orbit = false;
    }

    // Left-mouse drag: 360-degree gimbal-lock-free quaternion orbit around focus!
    if mouse_buttons.pressed(MouseButton::Left) && total_delta != Vec2::ZERO {
        orbit.drag_distance += total_delta.length();
        let sensitivity = 0.0046;
        let local_up = orbit.orientation * Vec3::Y;
        let local_right = orbit.orientation * Vec3::X;
        let rot_yaw = Quat::from_axis_angle(local_up, -total_delta.x * sensitivity);
        let rot_pitch = Quat::from_axis_angle(local_right, -total_delta.y * sensitivity);
        orbit.orientation = (rot_yaw * rot_pitch * orbit.orientation).normalize();
    }

    // Q / E: free 3D roll around view axis so any cosmic orientation is effortless
    let roll_speed = 1.4;
    if keys.pressed(KeyCode::KeyQ) {
        let local_fwd = orbit.orientation * -Vec3::Z;
        orbit.orientation =
            (Quat::from_axis_angle(local_fwd, -roll_speed * dt) * orbit.orientation).normalize();
    }
    if keys.pressed(KeyCode::KeyE) {
        let local_fwd = orbit.orientation * -Vec3::Z;
        orbit.orientation =
            (Quat::from_axis_angle(local_fwd, roll_speed * dt) * orbit.orientation).normalize();
    }

    // Right / Middle drag: pan focus in camera view plane
    if (mouse_buttons.pressed(MouseButton::Right) || mouse_buttons.pressed(MouseButton::Middle))
        && total_delta != Vec2::ZERO
    {
        orbit.tracking_body = None;
        let right = orbit.orientation * Vec3::X;
        let up = orbit.orientation * Vec3::Y;
        let pan_speed = orbit.radius * 0.0016;
        orbit.target_focus += (-right * total_delta.x + up * total_delta.y) * pan_speed;
    }

    // True 3D free-flight: W/S moves along camera gaze direction, A/D strafes
    let mut move_dir = Vec3::ZERO;
    let forward = orbit.orientation * -Vec3::Z;
    let right = orbit.orientation * Vec3::X;
    if keys.pressed(KeyCode::KeyW) {
        move_dir += forward;
    }
    if keys.pressed(KeyCode::KeyS) {
        move_dir -= forward;
    }
    if keys.pressed(KeyCode::KeyD) {
        move_dir += right;
    }
    if keys.pressed(KeyCode::KeyA) {
        move_dir -= right;
    }
    if move_dir.length_squared() > 0.0 {
        orbit.tracking_body = None;
        let speed = (orbit.radius * 0.85).max(0.8);
        orbit.target_focus += move_dir.normalize() * speed * dt;
    }

    // Responsive logarithmic scroll zoom (supports both mouse wheel lines & trackpad pixels)
    for ev in wheel_reader.read() {
        let scroll = match ev.unit {
            MouseScrollUnit::Line => ev.y,
            MouseScrollUnit::Pixel => ev.y * 0.042,
        };
        let zoom_factor = 0.83_f32.powf(scroll);
        orbit.target_radius = (orbit.target_radius * zoom_factor).clamp(min_r, max_r);
    }
}

fn camera_shortcuts_system(
    keys: Res<ButtonInput<KeyCode>>,
    view_mode: Res<State<ViewMode>>,
    mut selected_star: ResMut<SelectedStar>,
    selected_body: Res<SelectedBody>,
    mut cycle_idx: ResMut<LandmarkCycleIndex>,
    mut cam_query: Query<&mut OrbitCamera>,
    stars: Query<(Entity, &StarData)>,
    landmarks: Query<(Entity, &StarData), With<LandmarkStar>>,
    bodies: Query<(&OrbitingBody, &Transform)>,
) {
    let Ok(mut orbit) = cam_query.single_mut() else {
        return;
    };

    match view_mode.get() {
        ViewMode::Interstellar => {
            orbit.tracking_body = None;

            if keys.just_pressed(KeyCode::KeyR) {
                orbit.target_focus = Vec3::ZERO;
                orbit.target_radius = 14.0;
                if let Some((sol_e, _)) = stars.iter().find(|(_, s)| s.id == 0) {
                    selected_star.0 = Some(sol_e);
                }
            }

            if keys.just_pressed(KeyCode::KeyF) {
                if let Some(entity) = selected_star.0 {
                    if let Ok((_, star)) = stars.get(entity) {
                        orbit.target_focus = star.world_pos;
                        orbit.target_radius = 4.5;
                    }
                }
            }

            if keys.just_pressed(KeyCode::Tab) {
                let mut list: Vec<(Entity, f32, Vec3)> = landmarks
                    .iter()
                    .map(|(e, s)| (e, s.dist_ly, s.world_pos))
                    .collect();
                list.sort_by(|a, b| a.1.total_cmp(&b.1));
                if !list.is_empty() {
                    cycle_idx.0 = (cycle_idx.0 + 1) % list.len();
                    let (entity, _, pos) = list[cycle_idx.0];
                    selected_star.0 = Some(entity);
                    orbit.target_focus = pos;
                    orbit.target_radius = 5.5;
                }
            }
        }
        ViewMode::StarSystem => {
            if keys.just_pressed(KeyCode::KeyR) {
                orbit.tracking_body = None;
                orbit.target_focus = Vec3::ZERO;
                orbit.target_radius = 22.0;
            }

            if keys.just_pressed(KeyCode::KeyF) {
                if let Some(body_entity) = selected_body.0 {
                    if let Ok((body, tf)) = bodies.get(body_entity) {
                        orbit.tracking_body = Some(body_entity);
                        orbit.target_focus = tf.translation;
                        orbit.target_radius = (body.visual_radius * 3.8).clamp(0.8, 10.0);
                    }
                }
            }
        }
    }
}

fn camera_track_body_system(
    view_mode: Res<State<ViewMode>>,
    mut cam_query: Query<&mut OrbitCamera>,
    bodies: Query<&Transform, With<OrbitingBody>>,
) {
    if *view_mode.get() != ViewMode::StarSystem {
        return;
    }
    let Ok(mut orbit) = cam_query.single_mut() else {
        return;
    };
    if let Some(body_e) = orbit.tracking_body {
        if let Ok(tf) = bodies.get(body_e) {
            orbit.target_focus = tf.translation;
        } else {
            orbit.tracking_body = None;
        }
    }
}

fn camera_apply_transform_system(
    time: Res<Time>,
    mut query: Query<(&mut OrbitCamera, &mut Transform)>,
) {
    let Ok((mut orbit, mut transform)) = query.single_mut() else {
        return;
    };

    let t = 1.0 - (-10.0 * time.delta_secs()).exp();
    orbit.focus = orbit.focus.lerp(orbit.target_focus, t);
    orbit.radius = orbit.radius + (orbit.target_radius - orbit.radius) * t;

    *transform = compute_camera_transform(&orbit);
}
