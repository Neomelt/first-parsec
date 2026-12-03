mod structure;

use std::f32::consts::FRAC_PI_2;

use bevy::{math::DVec3, prelude::*, window::PrimaryWindow};

use crate::{
    camera::{OrbitCamera, UniverseStage, AU_IN_LY, MIN_RADIUS_LY, M_IN_LY},
    materials::VacuumPlumeMaterial,
    orbits::{
        apply_maneuver_dv, clip_segment_to_sphere, hohmann_transfer, kepler_offset_au,
        kepler_offset_ly, kepler_to_state_au, propellant_for_burn_kg, state_to_kepler_elements,
        tsiolkovsky_delta_v_km_s, KeplerElements, StateVector, AU_IN_KM, AU_PER_YEAR_TO_KM_S,
        MU_SUN_AU3_PER_YR2,
    },
    starfield::{SelectedStar, StarMapSettings},
    system_view::{CelestialBody, SelectedBody, UniverseTimeWarp},
};

pub use structure::EngineTelemetry;

#[derive(Resource, Default)]
pub struct SelectedCraft(pub Option<Entity>);

#[derive(Resource, Default)]
pub struct HoveredCraft(pub Option<Entity>);

#[derive(Resource, Default)]
struct LastCraftClick(Option<(Entity, f64)>);

#[derive(Debug, Clone)]
pub struct ClosestApproach {
    pub time_years: f64,
    pub dist_au: f64,
    pub craft_pos_ly: DVec3,
    pub target_pos_ly: DVec3,
    pub rel_vel_km_s: f64,
}

#[derive(Debug, Clone)]
pub struct PredictedTransfer {
    pub burn_pos_ly: DVec3,
    pub new_orbit: KeplerElements,
    pub closest_approach: Option<ClosestApproach>,
}

#[derive(Debug, Clone)]
pub struct ManeuverNode {
    pub burn_time_years: f64,
    pub prograde_km_s: f64,
    pub normal_km_s: f64,
    pub radial_km_s: f64,
    pub predicted: Option<PredictedTransfer>,
}

impl ManeuverNode {
    pub fn total_dv_km_s(&self) -> f64 {
        (self.prograde_km_s * self.prograde_km_s
            + self.normal_km_s * self.normal_km_s
            + self.radial_km_s * self.radial_km_s)
            .sqrt()
    }
}

/// Free-flying interplanetary NTR spacecraft propagated analytically on exact Keplerian elements
/// with Tsiolkovsky propellant accounting and live 3D internal propulsion architecture.
#[derive(Component)]
pub struct Spacecraft {
    pub name: String,
    pub host_star_pos_ly: DVec3,
    pub mu_au3_per_yr2: f64,
    pub orbit: KeplerElements,
    pub epoch_years: f64,
    pub dry_mass_kg: f64,
    pub propellant_kg: f64,
    pub max_propellant_kg: f64,
    pub isp_s: f64,
    pub world_pos_ly: DVec3,
    pub vel_au_per_year: DVec3,
    pub target_body: Option<Entity>,
    pub maneuver: Option<ManeuverNode>,
    pub engine: EngineTelemetry,
    pub last_event: String,
}

impl Spacecraft {
    pub fn remaining_dv_km_s(&self) -> f64 {
        tsiolkovsky_delta_v_km_s(self.dry_mass_kg, self.propellant_kg, self.isp_s)
    }

    pub fn speed_km_s(&self) -> f64 {
        self.vel_au_per_year.length() * AU_PER_YEAR_TO_KM_S
    }

    pub fn apoapsis_au(&self) -> f64 {
        self.orbit.semi_major_au * (1.0 + self.orbit.eccentricity)
    }

    pub fn periapsis_au(&self) -> f64 {
        self.orbit.semi_major_au * (1.0 - self.orbit.eccentricity)
    }

    pub fn state_at(&self, time_years: f64) -> StateVector {
        kepler_to_state_au(&self.orbit, time_years - self.epoch_years, self.mu_au3_per_yr2)
    }
}

pub struct CraftPlugin;

impl Plugin for CraftPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SelectedCraft>()
            .init_resource::<HoveredCraft>()
            .init_resource::<LastCraftClick>()
            .add_systems(Startup, structure::spawn_craft_sunlight_system)
            .add_systems(
                Update,
                (bootstrap_pioneer_probe_system, advance_spacecraft_system)
                    .chain()
                    .in_set(UniverseStage::AdvanceOrbits),
            )
            .add_systems(
                Update,
                (
                    craft_controls_system,
                    structure::update_craft_structure_and_engine_system,
                    pick_spacecraft_system,
                    draw_spacecraft_and_maneuvers_system,
                )
                    .chain()
                    .in_set(UniverseStage::SyncRender),
            );
    }
}

fn bootstrap_pioneer_probe_system(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut plume_mats: ResMut<Assets<VacuumPlumeMaterial>>,
    existing: Query<Entity, With<Spacecraft>>,
    bodies: Query<(Entity, &CelestialBody)>,
    time_warp: Res<UniverseTimeWarp>,
) {
    if !existing.is_empty() {
        return;
    }

    let Some((_, earth)) = bodies.iter().find(|(_, b)| b.name == "Earth") else {
        return;
    };
    let mars_entity = bodies
        .iter()
        .find(|(_, b)| b.name == "Mars")
        .map(|(e, _)| e);

    let orbit = KeplerElements::simple(1.000, 0.0167, 0.0, 1.000, earth.phase_offset + 0.08);
    let state = kepler_to_state_au(&orbit, time_warp.elapsed_years, MU_SUN_AU3_PER_YR2);
    let world_pos_ly = earth.host_star_pos_ly + state.pos_au * AU_IN_LY;

    let craft = Spacecraft {
        name: "PIONEER-1".to_string(),
        host_star_pos_ly: earth.host_star_pos_ly,
        mu_au3_per_yr2: MU_SUN_AU3_PER_YR2,
        orbit,
        epoch_years: 0.0,
        dry_mass_kg: 1_200.0,
        propellant_kg: 4_800.0,
        max_propellant_kg: 4_800.0,
        isp_s: 850.0,
        world_pos_ly,
        vel_au_per_year: state.vel_au_per_year,
        target_body: mars_entity,
        maneuver: None,
        engine: EngineTelemetry::default(),
        last_event: "ONLINE | NTR STAGE READY (ISP 850s)".to_string(),
    };

    structure::spawn_ntr_probe_assembly(
        &mut commands,
        &mut meshes,
        &mut materials,
        &mut plume_mats,
        craft,
    );
}

fn execute_burn(craft: &mut Spacecraft, burn_time: f64, prograde: f64, normal: f64, radial: f64) {
    let dv_total = (prograde * prograde + normal * normal + radial * radial).sqrt();
    if dv_total < 1e-6 {
        craft.maneuver = None;
        return;
    }

    let Some(prop_used) =
        propellant_for_burn_kg(craft.dry_mass_kg, craft.propellant_kg, craft.isp_s, dv_total)
    else {
        craft.last_event = format!(
            "BURN ABORTED: NEED {:.2} km/s (HAVE {:.2} km/s)",
            dv_total,
            craft.remaining_dv_km_s()
        );
        return;
    };

    let state = craft.state_at(burn_time);
    let post_state = apply_maneuver_dv(&state, prograde, normal, radial);
    let Some(new_orbit) = state_to_kepler_elements(&post_state, craft.mu_au3_per_yr2) else {
        craft.last_event = "BURN REJECTED: HYPERBOLIC ESCAPE NOT YET SUPPORTED".to_string();
        return;
    };

    craft.propellant_kg = (craft.propellant_kg - prop_used).max(0.0);
    craft.orbit = new_orbit;
    craft.epoch_years = burn_time;
    craft.maneuver = None;
    craft.engine.burn_visual_timer = (dv_total as f32 * 1.4).clamp(1.8, 5.5);
    craft.last_event = format!(
        "BURN EXECUTED: {:.2} km/s | -{:.0} kg LH2",
        dv_total, prop_used
    );
}

fn advance_spacecraft_system(
    time_warp: Res<UniverseTimeWarp>,
    bodies: Query<&CelestialBody>,
    mut crafts: Query<&mut Spacecraft>,
) {
    let now = time_warp.elapsed_years;
    for mut craft in &mut crafts {
        if let Some(node) = craft.maneuver.clone() {
            if !time_warp.paused && now >= node.burn_time_years {
                execute_burn(
                    &mut craft,
                    node.burn_time_years,
                    node.prograde_km_s,
                    node.normal_km_s,
                    node.radial_km_s,
                );
            }
        }

        let state = craft.state_at(now);
        craft.world_pos_ly = craft.host_star_pos_ly + state.pos_au * AU_IN_LY;
        craft.vel_au_per_year = state.vel_au_per_year;

        if let Some(mut node) = craft.maneuver.take() {
            let burn_state = craft.state_at(node.burn_time_years);
            let burn_pos_ly = craft.host_star_pos_ly + burn_state.pos_au * AU_IN_LY;
            let post_state = apply_maneuver_dv(
                &burn_state,
                node.prograde_km_s,
                node.normal_km_s,
                node.radial_km_s,
            );
            node.predicted =
                state_to_kepler_elements(&post_state, craft.mu_au3_per_yr2).map(|new_orbit| {
                    let closest_approach = craft
                        .target_body
                        .and_then(|tb| bodies.get(tb).ok())
                        .map(|target| {
                            solve_closest_approach(
                                &new_orbit,
                                node.burn_time_years,
                                craft.host_star_pos_ly,
                                craft.mu_au3_per_yr2,
                                target,
                            )
                        });
                    PredictedTransfer {
                        burn_pos_ly,
                        new_orbit,
                        closest_approach,
                    }
                });
            craft.maneuver = Some(node);
        }
    }
}

fn solve_closest_approach(
    pred_orbit: &KeplerElements,
    burn_time_years: f64,
    host_star_pos_ly: DVec3,
    mu_au3_per_yr2: f64,
    target: &CelestialBody,
) -> ClosestApproach {
    let target_elems = target.kepler_elements();
    let horizon = pred_orbit.period_years.clamp(0.15, 6.0);
    const SAMPLES: usize = 120;

    let eval_dist_sq = |dt: f64| -> f64 {
        let p_craft = kepler_offset_au(pred_orbit, dt);
        let p_target = kepler_offset_au(&target_elems, burn_time_years + dt);
        (p_craft - p_target).length_squared()
    };

    let mut best_i = 1usize;
    let mut best_d2 = f64::INFINITY;
    for i in 1..=SAMPLES {
        let dt = horizon * (i as f64) / (SAMPLES as f64);
        let d2 = eval_dist_sq(dt);
        if d2 < best_d2 {
            best_d2 = d2;
            best_i = i;
        }
    }

    let step = horizon / (SAMPLES as f64);
    let mut a = ((best_i as f64) * step - step).max(0.0);
    let mut b = ((best_i as f64) * step + step).min(horizon);
    let phi = 0.5 * (5.0_f64.sqrt() - 1.0);

    let mut c = b - phi * (b - a);
    let mut d = a + phi * (b - a);
    let mut fc = eval_dist_sq(c);
    let mut fd = eval_dist_sq(d);

    for _ in 0..16 {
        if fc < fd {
            b = d;
            d = c;
            fd = fc;
            c = b - phi * (b - a);
            fc = eval_dist_sq(c);
        } else {
            a = c;
            c = d;
            fc = fd;
            d = a + phi * (b - a);
            fd = eval_dist_sq(d);
        }
    }

    let best_dt = 0.5 * (a + b);
    let t_ca = burn_time_years + best_dt;
    let craft_state = kepler_to_state_au(pred_orbit, best_dt, mu_au3_per_yr2);
    let target_state = kepler_to_state_au(&target_elems, t_ca, mu_au3_per_yr2);
    let dist_au = (craft_state.pos_au - target_state.pos_au).length();
    let rel_vel_km_s =
        (craft_state.vel_au_per_year - target_state.vel_au_per_year).length() * AU_PER_YEAR_TO_KM_S;

    ClosestApproach {
        time_years: t_ca,
        dist_au,
        craft_pos_ly: host_star_pos_ly + craft_state.pos_au * AU_IN_LY,
        target_pos_ly: host_star_pos_ly + target_state.pos_au * AU_IN_LY,
        rel_vel_km_s,
    }
}

fn craft_controls_system(
    keys: Res<ButtonInput<KeyCode>>,
    time_warp: Res<UniverseTimeWarp>,
    mut selected_craft: ResMut<SelectedCraft>,
    mut selected_body: ResMut<SelectedBody>,
    mut selected_star: ResMut<SelectedStar>,
    mut cam_query: Query<&mut OrbitCamera>,
    bodies: Query<(Entity, &CelestialBody)>,
    mut crafts: Query<(Entity, &mut Spacecraft)>,
) {
    let Ok((craft_e, mut craft)) = crafts.single_mut() else {
        return;
    };

    // P: Focus Pioneer-1 at solar-system tactical planning scale (~3.4 AU)
    if keys.just_pressed(KeyCode::KeyP) {
        selected_craft.0 = Some(craft_e);
        selected_body.0 = None;
        selected_star.0 = None;
        if let Ok(mut orbit) = cam_query.single_mut() {
            orbit.track_offset_ly = orbit.focus_ly - craft.world_pos_ly;
            orbit.tracking_body = Some(craft_e);
            orbit.target_focus_ly = craft.world_pos_ly;
            orbit.target_radius_ly = 3.4 * AU_IN_LY;
        }
        return;
    }

    // C: Close-up 28-meter inspection view of Pioneer-1's full 3D NTR architecture!
    if keys.just_pressed(KeyCode::KeyC) {
        selected_craft.0 = Some(craft_e);
        selected_body.0 = None;
        selected_star.0 = None;
        if let Ok(mut orbit) = cam_query.single_mut() {
            orbit.track_offset_ly = orbit.focus_ly - craft.world_pos_ly;
            orbit.tracking_body = Some(craft_e);
            orbit.target_focus_ly = craft.world_pos_ly;
            orbit.target_radius_ly = 28.0 * M_IN_LY;
        }
        return;
    }

    // T: Set currently selected solar planet as target, or cycle solar planets
    if keys.just_pressed(KeyCode::KeyT) {
        let mut sol_planets: Vec<(Entity, f64, &str)> = bodies
            .iter()
            .filter(|(_, b)| b.host_star_name == "Sol" && b.parent_body.is_none())
            .map(|(e, b)| (e, b.semi_major_au, b.name.as_str()))
            .collect();
        sol_planets.sort_by(|a, b| a.1.total_cmp(&b.1));

        if let Some(sel_b) = selected_body.0 {
            if let Some((_, _, name)) = sol_planets.iter().find(|(e, _, _)| *e == sel_b) {
                craft.target_body = Some(sel_b);
                craft.last_event = format!("TARGET LOCKED: {name}");
                return;
            }
        }

        if !sol_planets.is_empty() {
            let next_idx = craft
                .target_body
                .and_then(|cur| sol_planets.iter().position(|(e, _, _)| *e == cur))
                .map(|i| (i + 1) % sol_planets.len())
                .unwrap_or(0);
            let (e, _, name) = sol_planets[next_idx];
            craft.target_body = Some(e);
            craft.last_event = format!("TARGET LOCKED: {name}");
        }
    }

    let craft_active = selected_craft.0 == Some(craft_e);
    if !craft_active && craft.maneuver.is_none() {
        return;
    }

    // M: Place or clear a maneuver node ahead of the probe (+15 days default)
    if keys.just_pressed(KeyCode::KeyM) {
        if craft.maneuver.is_some() {
            craft.maneuver = None;
            craft.last_event = "MANEUVER NODE CLEARED".to_string();
        } else {
            craft.maneuver = Some(ManeuverNode {
                burn_time_years: time_warp.elapsed_years + (15.0 / 365.25),
                prograde_km_s: 0.0,
                normal_km_s: 0.0,
                radial_km_s: 0.0,
                predicted: None,
            });
            craft.last_event = "MANEUVER NODE PLACED (+15 DAYS)".to_string();
        }
        return;
    }

    let Some(mut node) = craft.maneuver.take() else {
        return;
    };

    let fine = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    let dv_step = if fine { 0.01 } else { 0.10 };
    let dt_step = if fine { 0.5 / 365.25 } else { 5.0 / 365.25 };

    if keys.just_pressed(KeyCode::ArrowUp) {
        node.prograde_km_s += dv_step;
    }
    if keys.just_pressed(KeyCode::ArrowDown) {
        node.prograde_km_s -= dv_step;
    }
    if keys.just_pressed(KeyCode::ArrowRight) {
        node.burn_time_years += dt_step;
    }
    if keys.just_pressed(KeyCode::ArrowLeft) {
        node.burn_time_years = (node.burn_time_years - dt_step).max(time_warp.elapsed_years + 0.001);
    }
    if keys.just_pressed(KeyCode::KeyI) {
        node.normal_km_s += dv_step;
    }
    if keys.just_pressed(KeyCode::KeyK) {
        node.normal_km_s -= dv_step;
    }
    if keys.just_pressed(KeyCode::KeyJ) {
        node.radial_km_s += dv_step;
    }
    if keys.just_pressed(KeyCode::KeyU) {
        node.radial_km_s -= dv_step;
    }

    if keys.just_pressed(KeyCode::KeyH) {
        if let Some(target_e) = craft.target_body {
            if let Ok((_, target)) = bodies.get(target_e) {
                let r1 = craft.state_at(node.burn_time_years).pos_au.length();
                let r2 = target.semi_major_au;
                let tr = hohmann_transfer(r1, r2, craft.mu_au3_per_yr2);
                let sign = if r2 >= r1 { 1.0 } else { -1.0 };
                node.prograde_km_s = sign * tr.dv1_au_per_year * AU_PER_YEAR_TO_KM_S;
                node.normal_km_s = 0.0;
                node.radial_km_s = 0.0;
                craft.last_event = format!(
                    "HOHMANN REF -> {}: {:.2} km/s (TOF {:.0} d)",
                    target.name,
                    node.prograde_km_s.abs(),
                    tr.transfer_time_years * 365.25
                );
            }
        }
    }

    if keys.just_pressed(KeyCode::KeyB) {
        let p = node.prograde_km_s;
        let n = node.normal_km_s;
        let r = node.radial_km_s;
        execute_burn(&mut craft, time_warp.elapsed_years, p, n, r);
        return;
    }

    craft.maneuver = Some(node);
}

fn pick_spacecraft_system(
    time: Res<Time>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    mut cam_query: Query<(&Camera, &GlobalTransform, &mut OrbitCamera)>,
    crafts: Query<(Entity, &Spacecraft)>,
    mut selected_craft: ResMut<SelectedCraft>,
    mut hovered_craft: ResMut<HoveredCraft>,
    mut selected_body: ResMut<SelectedBody>,
    mut selected_star: ResMut<SelectedStar>,
    mut last_click: ResMut<LastCraftClick>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    let Some(cursor_pos) = window.cursor_position() else {
        hovered_craft.0 = None;
        return;
    };
    let Ok((camera, cam_gt, mut orbit)) = cam_query.single_mut() else {
        return;
    };

    let mut best: Option<(Entity, f32)> = None;
    for (entity, craft) in &crafts {
        let gpu_pos = orbit.world_ly_to_gpu(craft.world_pos_ly);
        if gpu_pos.length() > 6000.0 {
            continue;
        }
        if let Ok(screen_pos) = camera.world_to_viewport(cam_gt, gpu_pos) {
            let d = screen_pos.distance(cursor_pos);
            if d <= 22.0 && best.is_none_or(|(_, bd)| d < bd) {
                best = Some((entity, d));
            }
        }
    }

    hovered_craft.0 = best.map(|(e, _)| e);

    if mouse_buttons.just_released(MouseButton::Left) && orbit.drag_distance < 6.0 {
        if let Some(hit) = hovered_craft.0 {
            let now = time.elapsed_secs_f64();
            let is_double = last_click
                .0
                .is_some_and(|(prev, t)| prev == hit && (now - t) < 0.42);
            selected_craft.0 = Some(hit);
            selected_body.0 = None;
            selected_star.0 = None;
            if let Ok((_, craft)) = crafts.get(hit) {
                orbit.track_offset_ly = orbit.focus_ly - craft.world_pos_ly;
                orbit.tracking_body = Some(hit);
                orbit.target_focus_ly = craft.world_pos_ly;
                if is_double {
                    orbit.target_radius_ly = (28.0 * M_IN_LY).max(MIN_RADIUS_LY);
                    last_click.0 = None;
                } else {
                    last_click.0 = Some((hit, now));
                }
            }
        }
    }
}

fn draw_spacecraft_and_maneuvers_system(
    mut gizmos: Gizmos,
    time_warp: Res<UniverseTimeWarp>,
    settings: Res<StarMapSettings>,
    selected_craft: Res<SelectedCraft>,
    hovered_craft: Res<HoveredCraft>,
    cam_query: Query<&OrbitCamera>,
    crafts: Query<(Entity, &Spacecraft)>,
) {
    let Ok(orbit) = cam_query.single() else {
        return;
    };
    let ly_to_gpu = orbit.ly_to_gpu();
    let meters_to_gpu = (M_IN_LY * ly_to_gpu) as f32;
    let plane_rot = Quat::from_rotation_x(FRAC_PI_2);

    for (entity, craft) in &crafts {
        let orbit_gpu = (craft.orbit.semi_major_au * AU_IN_LY * ly_to_gpu) as f32;
        let fade_in = ((orbit_gpu - 0.12) / 0.6).clamp(0.0, 1.0);
        // Smoothly hide orbital gizmo lines when zoomed down to meter-scale hull inspection (< 5 km)
        let closeup_fade = ((orbit.radius_ly - 500.0 * M_IN_LY) / (4500.0 * M_IN_LY)).clamp(0.0, 1.0) as f32;
        let line_alpha = fade_in * closeup_fade;
        if fade_in <= 0.01 {
            continue;
        }

        let is_selected = selected_craft.0 == Some(entity);
        let is_hovered = hovered_craft.0 == Some(entity);

        if settings.show_orbits && line_alpha > 0.01 {
            let col = if is_selected {
                Color::srgba(0.24, 0.96, 0.84, 0.72 * line_alpha)
            } else {
                Color::srgba(0.22, 0.82, 0.74, 0.44 * line_alpha)
            };
            draw_kepler_ellipse_centered(
                &mut gizmos,
                orbit,
                craft.host_star_pos_ly,
                &craft.orbit,
                time_warp.elapsed_years - craft.epoch_years,
                col,
                false,
            );
        }

        // Fade out tactical diamond marker once the real 3D 18m hull is clearly visible
        let marker_fade = (1.0 - ((meters_to_gpu * 18.0 - 0.08) / 0.18).clamp(0.0, 1.0)) * fade_in;
        let pos_gpu = orbit.world_ly_to_gpu(craft.world_pos_ly);
        if marker_fade > 0.01 && pos_gpu.length() < 6000.0 {
            let r = if is_selected {
                0.22
            } else if is_hovered {
                0.18
            } else {
                0.15
            };
            let marker_col = Color::srgba(0.28, 1.0, 0.88, 0.95 * marker_fade);
            gizmos
                .circle(Isometry3d::new(pos_gpu, plane_rot), r, marker_col)
                .resolution(4);
            if is_selected {
                gizmos
                    .circle(
                        Isometry3d::new(pos_gpu, plane_rot),
                        r * 1.45,
                        Color::srgba(0.28, 1.0, 0.88, 0.38 * marker_fade),
                    )
                    .resolution(24);
            }
        }

        if line_alpha > 0.01 {
            if let Some(node) = &craft.maneuver {
                if let Some(pred) = &node.predicted {
                    let burn_gpu = orbit.world_ly_to_gpu(pred.burn_pos_ly);
                    if burn_gpu.length() < 6000.0 {
                        gizmos
                            .circle(
                                Isometry3d::new(burn_gpu, plane_rot),
                                0.20,
                                Color::srgba(1.0, 0.78, 0.22, 0.95 * line_alpha),
                            )
                            .resolution(6);
                    }

                    draw_kepler_ellipse_centered(
                        &mut gizmos,
                        orbit,
                        craft.host_star_pos_ly,
                        &pred.new_orbit,
                        0.0,
                        Color::srgba(1.0, 0.76, 0.24, 0.78 * line_alpha),
                        true,
                    );

                    if let Some(ca) = &pred.closest_approach {
                        let c_gpu = orbit.world_ly_to_gpu(ca.craft_pos_ly);
                        let t_gpu = orbit.world_ly_to_gpu(ca.target_pos_ly);
                        if c_gpu.length() < 6000.0 && t_gpu.length() < 6000.0 {
                            let ca_col = if ca.dist_au < 0.05 {
                                Color::srgba(0.32, 1.0, 0.56, 0.95 * line_alpha)
                            } else {
                                Color::srgba(1.0, 0.42, 0.62, 0.88 * line_alpha)
                            };
                            gizmos.line(c_gpu, t_gpu, ca_col);
                            gizmos
                                .circle(Isometry3d::new(c_gpu, plane_rot), 0.14, ca_col)
                                .resolution(16);
                            gizmos
                                .circle(Isometry3d::new(t_gpu, plane_rot), 0.14, ca_col)
                                .resolution(16);
                        }
                    }
                }
            }
        }
    }
}

fn draw_kepler_ellipse_centered(
    gizmos: &mut Gizmos,
    orbit: &OrbitCamera,
    host_pos_ly: DVec3,
    elems: &KeplerElements,
    center_t_years: f64,
    color: Color,
    dashed: bool,
) {
    const HALF_SEGMENTS: i32 = 80;
    let ly_to_gpu = orbit.ly_to_gpu();
    let sample_dvec = |i: i32| -> DVec3 {
        let u = (i as f64) / (HALF_SEGMENTS as f64);
        let dt = u.signum() * u.abs().powf(2.6) * (elems.period_years * 0.5);
        let pos_ly = host_pos_ly + kepler_offset_ly(elems, center_t_years + dt);
        (pos_ly - orbit.focus_ly) * ly_to_gpu
    };

    let mut prev = sample_dvec(-HALF_SEGMENTS);
    for i in (-HALF_SEGMENTS + 1)..=HALF_SEGMENTS {
        let next = sample_dvec(i);
        if !dashed || i.rem_euclid(2) == 1 {
            if let Some((a, b)) = clip_segment_to_sphere(prev, next, 10_000.0) {
                gizmos.line(a, b, color);
            }
        }
        prev = next;
    }
}

pub fn format_ca_distance(dist_au: f64) -> String {
    if dist_au >= 0.01 {
        format!("{:.4} AU ({:.1} M km)", dist_au, dist_au * AU_IN_KM / 1e6)
    } else {
        format!("{:.0} km", dist_au * AU_IN_KM)
    }
}
