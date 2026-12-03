use bevy::{prelude::*, window::PrimaryWindow};

use crate::{
    camera::{OrbitCamera, AU_IN_LY, MIN_RADIUS_LY},
    craft::{HoveredCraft, SelectedCraft},
    starfield::SelectedStar,
};

use super::{CelestialBody, HoveredBody, LastBodyClick, SelectedBody};

pub(crate) fn pick_celestial_body_system(
    time: Res<Time>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    mut cam_query: Query<(&Camera, &GlobalTransform, &mut OrbitCamera)>,
    bodies: Query<(Entity, &CelestialBody)>,
    hovered_craft: Res<HoveredCraft>,
    mut selected_craft: ResMut<SelectedCraft>,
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

    if mouse_buttons.just_released(MouseButton::Left)
        && orbit.drag_distance < 6.0
        && hovered_craft.0.is_none()
    {
        if let Some(hit) = hovered_body.0 {
            let now = time.elapsed_secs_f64();
            let is_double = last_click
                .0
                .is_some_and(|(prev, t)| prev == hit && (now - t) < 0.42);
            selected_body.0 = Some(hit);
            selected_star.0 = None;
            selected_craft.0 = None;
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
