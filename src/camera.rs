use bevy::{
    core_pipeline::tonemapping::Tonemapping,
    input::mouse::{MouseMotion, MouseScrollUnit, MouseWheel},
    math::{DQuat, DVec3},
    post_process::bloom::Bloom,
    prelude::*,
};

use crate::{
    catalog::{LandmarkStar, StarData},
    craft::{SelectedCraft, Spacecraft},
    starfield::SelectedStar,
    system_view::{CelestialBody, SelectedBody},
};

pub const AU_IN_LY: f64 = 1.0 / 63_241.077_084_266_28;
pub const KM_IN_LY: f64 = 1.0 / 9_460_730_472_580.8;
pub const PC_IN_LY: f64 = 3.261_563_777;
/// Meter in light-years (`1e-3 * KM_IN_LY`).
pub const M_IN_LY: f64 = KM_IN_LY * 1e-3;
pub const CAMERA_GPU_RADIUS: f32 = 10.0;

/// Minimum zoom: 12 meters (full 360-degree close-up inspection of spacecraft internal structures).
pub const MIN_RADIUS_LY: f64 = 12.0 * M_IN_LY;
/// Maximum zoom: 2,200 light-years (Milky Way Local Arm & Gould Belt).
pub const MAX_RADIUS_LY: f64 = 2200.0;

/// Unified 12-order-of-magnitude `f64` floating-origin 3D orbit camera.
/// There are NO mode switches: the GPU camera always sits at distance `10.0` from origin,
/// while `ly_to_gpu = 10.0 / radius_ly` scales the entire universe smoothly around `focus_ly`.
/// Deterministic per-frame ordering for zero-jitter `f64` floating-origin rendering:
/// 1. `AdvanceOrbits`: compute exact `f64` world positions for all planets/moons this frame.
/// 2. `UpdateCamera`: read input, lock/track moving bodies to their current-frame `f64` position.
/// 3. `SyncRender`: project all stars, planets, gizmos, and HUD labels using the exact same `focus_ly`.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UniverseStage {
    AdvanceOrbits,
    UpdateCamera,
    SyncRender,
}

#[derive(Component)]
pub struct OrbitCamera {
    pub focus_ly: DVec3,
    pub target_focus_ly: DVec3,
    /// Relative offset from `tracking_body` that smoothly decays to zero (eliminates lag on fast-moving planets).
    pub track_offset_ly: DVec3,
    /// Free 3D quaternion orientation (zero gimbal lock — orbit & roll freely from any angle).
    pub orientation: Quat,
    pub radius_ly: f64,
    pub target_radius_ly: f64,
    pub dragging_orbit: bool,
    pub drag_distance: f32,
    /// Optional moving celestial body (planet/moon/companion) currently tracked by focus.
    pub tracking_body: Option<Entity>,
}

impl Default for OrbitCamera {
    fn default() -> Self {
        // Start at 14 ly from Sol looking toward the luminous NASA Gaia Galactic Core & Alpha Centauri
        let init_rot = Quat::from_euler(EulerRot::YXZ, 2.35, -0.18, 0.0);
        Self {
            focus_ly: DVec3::ZERO,
            target_focus_ly: DVec3::ZERO,
            track_offset_ly: DVec3::ZERO,
            orientation: init_rot,
            radius_ly: 14.0,
            target_radius_ly: 14.0,
            dragging_orbit: false,
            drag_distance: 0.0,
            tracking_body: None,
        }
    }
}

impl OrbitCamera {
    /// Dynamic scale factor mapping light-years -> GPU scene units so `radius_ly == 10.0` GPU units.
    #[inline]
    pub fn ly_to_gpu(&self) -> f64 {
        (CAMERA_GPU_RADIUS as f64) / self.radius_ly.max(MIN_RADIUS_LY * 0.5)
    }

    /// True camera position in light-years (`f64`).
    #[inline]
    pub fn camera_pos_ly(&self) -> DVec3 {
        let q = DQuat::from_xyzw(
            self.orientation.x as f64,
            self.orientation.y as f64,
            self.orientation.z as f64,
            self.orientation.w as f64,
        );
        self.focus_ly + q * DVec3::new(0.0, 0.0, self.radius_ly)
    }

    /// Converts any universe `f64` position (in light-years) to camera-focus-relative GPU `Vec3`.
    #[inline]
    pub fn world_ly_to_gpu(&self, pos_ly: DVec3) -> Vec3 {
        ((pos_ly - self.focus_ly) * self.ly_to_gpu()).as_vec3()
    }
}

#[derive(Resource, Default)]
struct LandmarkCycleIndex(usize);

pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LandmarkCycleIndex>()
            .configure_sets(
                Update,
                (
                    UniverseStage::AdvanceOrbits,
                    UniverseStage::UpdateCamera,
                    UniverseStage::SyncRender,
                )
                    .chain(),
            )
            .add_systems(Startup, spawn_camera)
            .add_systems(
                Update,
                (
                    camera_controls_system,
                    camera_shortcuts_system,
                    camera_apply_transform_system,
                )
                    .chain()
                    .in_set(UniverseStage::UpdateCamera),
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
            far: 20000.0,
            ..default()
        }),
        Tonemapping::TonyMcMapface,
        Bloom {
            intensity: 0.22,
            low_frequency_boost: 0.45,
            ..Bloom::NATURAL
        },
        transform,
        orbit,
    ));
}

fn compute_camera_transform(orbit: &OrbitCamera) -> Transform {
    let pos = orbit.orientation * Vec3::new(0.0, 0.0, CAMERA_GPU_RADIUS);
    Transform {
        translation: pos,
        rotation: orbit.orientation,
        scale: Vec3::ONE,
    }
}

fn camera_controls_system(
    time: Res<Time>,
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

    // Left-mouse drag: 360-degree gimbal-lock-free quaternion orbit around focus
    if mouse_buttons.pressed(MouseButton::Left) && total_delta != Vec2::ZERO {
        orbit.drag_distance += total_delta.length();
        let sensitivity = 0.0046;
        let local_up = orbit.orientation * Vec3::Y;
        let local_right = orbit.orientation * Vec3::X;
        let rot_yaw = Quat::from_axis_angle(local_up, -total_delta.x * sensitivity);
        let rot_pitch = Quat::from_axis_angle(local_right, -total_delta.y * sensitivity);
        orbit.orientation = (rot_yaw * rot_pitch * orbit.orientation).normalize();
    }

    // Q / E: free roll around gaze axis
    let roll_speed = 1.4;
    if keys.pressed(KeyCode::KeyQ) {
        let fwd = orbit.orientation * -Vec3::Z;
        orbit.orientation =
            (Quat::from_axis_angle(fwd, -roll_speed * dt) * orbit.orientation).normalize();
    }
    if keys.pressed(KeyCode::KeyE) {
        let fwd = orbit.orientation * -Vec3::Z;
        orbit.orientation =
            (Quat::from_axis_angle(fwd, roll_speed * dt) * orbit.orientation).normalize();
    }

    // Right / Middle drag: pan focus in camera view plane (scaled cleanly to current radius_ly)
    if (mouse_buttons.pressed(MouseButton::Right) || mouse_buttons.pressed(MouseButton::Middle))
        && total_delta != Vec2::ZERO
    {
        orbit.tracking_body = None;
        let right = (orbit.orientation * Vec3::X).as_dvec3();
        let up = (orbit.orientation * Vec3::Y).as_dvec3();
        let pan_speed = orbit.radius_ly * 0.0016;
        orbit.target_focus_ly +=
            (-right * (total_delta.x as f64) + up * (total_delta.y as f64)) * pan_speed;
    }

    // WASD true 3D free flight along gaze direction
    let mut move_dir = DVec3::ZERO;
    let forward = (orbit.orientation * -Vec3::Z).as_dvec3();
    let right = (orbit.orientation * Vec3::X).as_dvec3();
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
        let speed = orbit.radius_ly * 0.9;
        orbit.target_focus_ly += move_dir.normalize() * speed * (dt as f64);
    }

    // Continuous logarithmic zoom across all 12 orders of magnitude (12,000 km <-> 2,200 ly)
    for ev in wheel_reader.read() {
        let scroll = match ev.unit {
            MouseScrollUnit::Line => ev.y as f64,
            MouseScrollUnit::Pixel => (ev.y as f64) * 0.042,
        };
        let zoom_factor = 0.80_f64.powf(scroll);
        orbit.target_radius_ly = (orbit.target_radius_ly * zoom_factor)
            .clamp(MIN_RADIUS_LY, MAX_RADIUS_LY);
    }
}

fn camera_shortcuts_system(
    keys: Res<ButtonInput<KeyCode>>,
    mut selected_star: ResMut<SelectedStar>,
    mut selected_body: ResMut<SelectedBody>,
    mut selected_craft: ResMut<SelectedCraft>,
    mut cycle_idx: ResMut<LandmarkCycleIndex>,
    mut cam_query: Query<&mut OrbitCamera>,
    stars: Query<(Entity, &StarData)>,
    landmarks: Query<(Entity, &StarData), With<LandmarkStar>>,
    bodies: Query<&CelestialBody>,
    crafts: Query<&Spacecraft>,
) {
    let Ok(mut orbit) = cam_query.single_mut() else {
        return;
    };

    // R: return smoothly to Sol at 14 ly (without twisting your camera orientation)
    if keys.just_pressed(KeyCode::KeyR) {
        orbit.tracking_body = None;
        selected_body.0 = None;
        selected_craft.0 = None;
        orbit.target_focus_ly = DVec3::ZERO;
        orbit.target_radius_ly = 14.0;
        if let Some((sol_e, _)) = stars.iter().find(|(_, s)| s.id == 0) {
            selected_star.0 = Some(sol_e);
        }
    }

    // F or Enter: smoothly glide close to currently selected craft, planet, or star
    if keys.just_pressed(KeyCode::KeyF) || keys.just_pressed(KeyCode::Enter) {
        if let Some(craft_e) = selected_craft.0 {
            if let Ok(craft) = crafts.get(craft_e) {
                orbit.track_offset_ly = orbit.focus_ly - craft.world_pos_ly;
                orbit.tracking_body = Some(craft_e);
                orbit.target_focus_ly = craft.world_pos_ly;
                orbit.target_radius_ly = (2.2 * AU_IN_LY).clamp(MIN_RADIUS_LY, 1.0);
                return;
            }
        }
        if let Some(body_e) = selected_body.0 {
            if let Ok(body) = bodies.get(body_e) {
                orbit.track_offset_ly = orbit.focus_ly - body.world_pos_ly;
                orbit.tracking_body = Some(body_e);
                orbit.target_focus_ly = body.world_pos_ly;
                orbit.target_radius_ly = (body.radius_ly * 5.0).clamp(MIN_RADIUS_LY, 1.0);
                return;
            }
        }
        if let Some(star_e) = selected_star.0 {
            if let Ok((_, star)) = stars.get(star_e) {
                orbit.tracking_body = None;
                orbit.track_offset_ly = DVec3::ZERO;
                orbit.target_focus_ly = star.world_pos.as_dvec3();
                // Glide smoothly to planetary-system overview scale (~18 AU)
                orbit.target_radius_ly = 18.0 * AU_IN_LY;
            }
        }
    }

    // Esc: pull back to neighborhood overview (~15 ly) without changing orientation
    if keys.just_pressed(KeyCode::Escape) {
        orbit.tracking_body = None;
        selected_body.0 = None;
        selected_craft.0 = None;
        orbit.target_radius_ly = orbit.target_radius_ly.max(12.0);
    }

    // Tab: cycle through famous real nearby landmark stars
    if keys.just_pressed(KeyCode::Tab) {
        let mut list: Vec<(Entity, f32, DVec3)> = landmarks
            .iter()
            .map(|(e, s)| (e, s.dist_ly, s.world_pos.as_dvec3()))
            .collect();
        list.sort_by(|a, b| a.1.total_cmp(&b.1));
        if !list.is_empty() {
            cycle_idx.0 = (cycle_idx.0 + 1) % list.len();
            let (entity, _, pos_ly) = list[cycle_idx.0];
            selected_star.0 = Some(entity);
            selected_body.0 = None;
            orbit.tracking_body = None;
            orbit.target_focus_ly = pos_ly;
            // Keep current scale if already zoomed into AU/ly, or frame nicely at 6 ly
            orbit.target_radius_ly = orbit.target_radius_ly.clamp(2.5, 20.0);
        }
    }
}

fn camera_apply_transform_system(
    time: Res<Time>,
    bodies: Query<&CelestialBody>,
    crafts: Query<&Spacecraft>,
    mut query: Query<(&mut OrbitCamera, &mut Transform)>,
) {
    let Ok((mut orbit, mut transform)) = query.single_mut() else {
        return;
    };

    let dt = time.delta_secs() as f64;
    let t = 1.0 - (-10.0 * dt).exp();

    // Log-space radius interpolation gives buttery "Powers of Ten" smooth zoom across 12 magnitudes!
    let ln_cur = orbit.radius_ly.max(MIN_RADIUS_LY).ln();
    let ln_tgt = orbit.target_radius_ly.max(MIN_RADIUS_LY).ln();
    orbit.radius_ly = (ln_cur + (ln_tgt - ln_cur) * t).exp();

    // When tracking an orbiting planet/moon/spacecraft, damp ONLY the relative offset to zero and anchor
    // `focus_ly` directly to the entity's EXACT current-frame `f64` coordinates — ZERO lag or jitter!
    if let Some(tracked_e) = orbit.tracking_body {
        let tracked_pos = bodies
            .get(tracked_e)
            .map(|b| b.world_pos_ly)
            .ok()
            .or_else(|| crafts.get(tracked_e).map(|c| c.world_pos_ly).ok());
        if let Some(world_pos_ly) = tracked_pos {
            orbit.track_offset_ly *= (-12.0 * dt).exp();
            if orbit.track_offset_ly.length() < orbit.radius_ly * 1e-4 {
                orbit.track_offset_ly = DVec3::ZERO;
            }
            orbit.focus_ly = world_pos_ly + orbit.track_offset_ly;
            orbit.target_focus_ly = world_pos_ly;
        } else {
            orbit.tracking_body = None;
            orbit.track_offset_ly = DVec3::ZERO;
        }
    } else {
        orbit.focus_ly = orbit.focus_ly.lerp(orbit.target_focus_ly, t);
    }

    *transform = compute_camera_transform(&orbit);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floating_origin_maps_focus_to_zero_and_camera_to_fixed_gpu_radius() {
        let mut cam = OrbitCamera::default();
        // Far away at TRAPPIST-1 (~40.66 ly) zoomed down to planetary close-up (50,000 km)
        cam.focus_ly = DVec3::new(38.1, -4.2, -13.6);
        cam.radius_ly = 50_000.0 * KM_IN_LY;

        assert_eq!(cam.world_ly_to_gpu(cam.focus_ly), Vec3::ZERO);

        let cam_gpu = cam.world_ly_to_gpu(cam.camera_pos_ly());
        assert!((cam_gpu.length() - CAMERA_GPU_RADIUS).abs() < 1e-4);
    }

    #[test]
    fn scale_span_covers_twelve_orders_of_magnitude_without_overflow() {
        let mut cam = OrbitCamera::default();
        for &r in &[MIN_RADIUS_LY, AU_IN_LY, 1.0, PC_IN_LY, MAX_RADIUS_LY] {
            cam.radius_ly = r;
            let k = cam.ly_to_gpu();
            assert!(k.is_finite() && k > 0.0);
            let test_pt = cam.focus_ly + DVec3::new(r, 0.0, 0.0);
            let mapped = cam.world_ly_to_gpu(test_pt);
            assert!((mapped.x - CAMERA_GPU_RADIUS).abs() < 1e-4);
        }
    }
}
