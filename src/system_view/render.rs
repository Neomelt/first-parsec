use std::collections::HashMap;
use std::f32::consts::FRAC_PI_2;

use bevy::{math::DVec3, prelude::*};

use crate::{
    camera::{OrbitCamera, AU_IN_LY},
    catalog::{kelvin_to_linear_rgb, StarData},
    materials::{
        CoronaMaterial, ExoplanetMaterial, PhotosphereMaterial, PlanetRingMaterial,
        TexturedPlanetMaterial,
    },
    orbits::{clip_segment_to_sphere, kepler_offset_ly},
    starfield::StarMapSettings,
};

use super::{
    spawn::estimate_star_radius_ly, CelestialBody, CoronaBillboard, HoveredBody, LocalStarRig,
    PlanetRingLink, SelectedBody, UniverseTimeWarp,
};

pub(crate) fn update_local_star_rig_system(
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

    // Match `starfield.wesl`'s `smoothstep(0.00035, 0.0045, dist_ly)` handoff so the 3D star
    // + corona seamlessly takes over at the same apparent halo size without shrinking.
    let u = ((dist_ly - 0.00035) / (0.0045 - 0.00035)).clamp(0.0, 1.0);
    let smooth_u = u * u * (3.0 - 2.0 * u);
    let fade = (1.0 - smooth_u) as f32;
    if let Some(mut cm) = corona_mats.get_mut(&rig.corona_mat) {
        cm.uniforms.params.x = 2.6 * fade;
    }

    let gpu_pos = orbit.world_ly_to_gpu(rig.star_pos_ly);
    let true_r = (rig.star_radius_ly * orbit.ly_to_gpu()) as f32;
    let optical_floor = if dist_ly < 0.005 { 0.115 * fade } else { 0.0 };
    let gpu_r = true_r.max(optical_floor);

    if gpu_pos.length() > 16000.0 || gpu_r < 0.001 {
        *vis = Visibility::Hidden;
        return;
    }

    tf.translation = gpu_pos;
    tf.scale = Vec3::splat(gpu_r);
    *vis = Visibility::Visible;
}

pub(crate) fn sync_celestial_transforms_system(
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
pub(crate) fn sync_planet_lighting_and_rings_system(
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
        let dir = sun_direction(body);
        if let Some(mut mat) = textured_mats.get_mut(&mat_handle.0) {
            mat.uniforms.sun_dir.x = dir.x;
            mat.uniforms.sun_dir.y = dir.y;
            mat.uniforms.sun_dir.z = dir.z;
        }
    }

    for (body, mat_handle) in &exo_bodies {
        let dir = sun_direction(body);
        if let Some(mut mat) = exo_mats.get_mut(&mat_handle.0) {
            mat.uniforms.sun_dir.x = dir.x;
            mat.uniforms.sun_dir.y = dir.y;
            mat.uniforms.sun_dir.z = dir.z;
        }
    }

    for ring in &rings {
        if let Ok(planet) = all_bodies.get(ring.parent_planet) {
            let dir = sun_direction(planet);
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

#[inline]
fn sun_direction(body: &CelestialBody) -> Vec3 {
    let to_star = (body.host_star_pos_ly - body.world_pos_ly).as_vec3();
    if to_star.length_squared() > 1e-18 {
        to_star.normalize()
    } else {
        Vec3::X
    }
}

pub(crate) fn billboard_coronas_system(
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

pub(crate) fn draw_orbits_and_markers_system(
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

    let parent_positions: HashMap<Entity, DVec3> = bodies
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

        let origin_ly = body
            .parent_body
            .and_then(|parent_e| parent_positions.get(&parent_e).copied())
            .unwrap_or(body.host_star_pos_ly);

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

            let elems = body.kepler_elements();
            let sample_pt = |i: i32| -> DVec3 {
                let u = (i as f64) / (HALF_SEGMENTS as f64);
                let dt = u.signum() * u.abs().powf(2.4) * (body.period_years * 0.5);
                let pos_ly = origin_ly + kepler_offset_ly(&elems, time_warp.elapsed_years + dt);
                (pos_ly - orbit.focus_ly) * ly_to_gpu
            };

            let mut prev = sample_pt(-HALF_SEGMENTS);
            for i in (-HALF_SEGMENTS + 1)..=HALF_SEGMENTS {
                let next = sample_pt(i);
                if let Some((a, b)) = clip_segment_to_sphere(prev, next, 10_000.0) {
                    gizmos.line(a, b, color);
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
