use bevy::prelude::*;

use crate::{
    camera::{OrbitCamera, UniverseStage, AU_IN_LY, KM_IN_LY, M_IN_LY, PC_IN_LY},
    catalog::{LandmarkStar, StarCatalog, StarData},
    craft::{format_ca_distance, HoveredCraft, SelectedCraft, Spacecraft},
    starfield::{HoveredStar, SelectedStar, StarMapSettings},
    system_view::{CelestialBody, HoveredBody, SelectedBody, UniverseTimeWarp},
};

#[derive(Component)]
struct ScaleReadoutText;

#[derive(Component)]
struct TelemetryTitleText;

#[derive(Component)]
struct TelemetryBodyText;

#[derive(Component)]
struct StarLabelNode {
    star_entity: Entity,
}

#[derive(Component)]
struct BodyLabelNode {
    body_entity: Entity,
}

#[derive(Component)]
struct CraftLabelNode {
    craft_entity: Entity,
}

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_hud)
            .add_systems(PostStartup, spawn_landmark_labels)
            .add_systems(
                Update,
                (
                    spawn_added_body_labels_system,
                    spawn_added_craft_labels_system,
                    update_scale_readout_system,
                    update_telemetry_panel_system,
                    update_landmark_labels_system,
                    update_body_labels_system,
                    update_craft_labels_system,
                )
                    .in_set(UniverseStage::SyncRender),
            );
    }
}

fn format_cosmic_distance(dist_ly: f64) -> String {
    if dist_ly >= 0.5 {
        format!("{:.2} LY ({:.2} PC)", dist_ly, dist_ly / PC_IN_LY)
    } else if dist_ly >= 100.0 * AU_IN_LY {
        format!("{:.4} LY ({:.0} AU)", dist_ly, dist_ly / AU_IN_LY)
    } else if dist_ly >= 0.01 * AU_IN_LY {
        format!("{:.3} AU", dist_ly / AU_IN_LY)
    } else if dist_ly >= 2.0 * KM_IN_LY {
        format!("{:.0} KM", dist_ly / KM_IN_LY)
    } else {
        format!("{:.1} M", dist_ly / M_IN_LY)
    }
}

fn setup_hud(mut commands: Commands, catalog: Res<StarCatalog>) {
    let panel_bg = BackgroundColor(Color::srgba(0.02, 0.035, 0.065, 0.62));
    let panel_border = BorderColor::all(Color::srgba(0.32, 0.60, 0.82, 0.24));

    // Top-left minimal header & continuous 12-order-of-magnitude scale readout
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(14.0),
                left: Val::Px(14.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(3.0),
                padding: UiRect::axes(Val::Px(13.0), Val::Px(9.0)),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            panel_bg,
            panel_border,
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new("FIRST PARSEC"),
                TextFont {
                    font_size: FontSize::Px(16.0),
                    ..default()
                },
                TextColor(Color::srgb(0.86, 0.94, 1.0)),
            ));
            parent.spawn((
                Text::new(format!(
                    "HYG v4.4 | {} REAL STARS | NASA GAIA 4K",
                    catalog.full_stars.len()
                )),
                TextFont {
                    font_size: FontSize::Px(10.5),
                    ..default()
                },
                TextColor(Color::srgba(0.56, 0.72, 0.86, 0.82)),
            ));
            parent.spawn((
                Text::new("DIST: 14.00 LY"),
                TextFont {
                    font_size: FontSize::Px(11.5),
                    ..default()
                },
                TextColor(Color::srgb(0.42, 0.85, 0.98)),
                ScaleReadoutText,
            ));
        });

    // Top-right telemetry readout
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(14.0),
                right: Val::Px(14.0),
                width: Val::Px(310.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(5.0),
                padding: UiRect::axes(Val::Px(13.0), Val::Px(10.0)),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            panel_bg,
            panel_border,
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new("SOL"),
                TextFont {
                    font_size: FontSize::Px(16.0),
                    ..default()
                },
                TextColor(Color::srgb(0.98, 0.88, 0.56)),
                TelemetryTitleText,
            ));
            parent.spawn((
                Text::new("Loading telemetry..."),
                TextFont {
                    font_size: FontSize::Px(11.5),
                    ..default()
                },
                TextColor(Color::srgba(0.82, 0.89, 0.96, 0.90)),
                TelemetryBodyText,
            ));
        });

    // Bottom-left compact controls legend
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: Val::Px(14.0),
                left: Val::Px(14.0),
                right: Val::Px(14.0),
                max_width: Val::Px(1180.0),
                padding: UiRect::axes(Val::Px(12.0), Val::Px(7.0)),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.02, 0.035, 0.065, 0.54)),
            BorderColor::all(Color::srgba(0.28, 0.56, 0.78, 0.18)),
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new(
                    "LMB: Orbit | Q/E: Roll | Scroll: 12m-2200ly | P: Probe | C: 28m Hull | X: Cutaway | Hold V: Fire NTR | M: Node | T: Target | Space/[/]: Time | R: Sol",
                ),
                TextFont {
                    font_size: FontSize::Px(10.5),
                    ..default()
                },
                TextColor(Color::srgba(0.70, 0.80, 0.90, 0.82)),
            ));
        });
}

fn spawn_landmark_labels(
    mut commands: Commands,
    landmarks: Query<(Entity, &StarData), With<LandmarkStar>>,
) {
    for (entity, star) in &landmarks {
        let label_color = if star.id == 0 {
            Color::srgba(1.0, 0.88, 0.52, 0.92)
        } else {
            Color::srgba(0.72, 0.86, 0.96, 0.68)
        };

        commands.spawn((
            Text::new(star.name.clone()),
            TextFont {
                font_size: FontSize::Px(10.5),
                ..default()
            },
            TextColor(label_color),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(-1000.0),
                top: Val::Px(-1000.0),
                ..default()
            },
            Visibility::Hidden,
            StarLabelNode {
                star_entity: entity,
            },
        ));
    }
}

fn spawn_added_body_labels_system(
    mut commands: Commands,
    bodies: Query<(Entity, &CelestialBody), Added<CelestialBody>>,
) {
    for (entity, body) in &bodies {
        let col = if body.is_companion_star {
            Color::srgba(1.0, 0.86, 0.56, 0.92)
        } else {
            Color::srgba(0.76, 0.88, 0.98, 0.80)
        };
        commands.spawn((
            Text::new(body.name.clone()),
            TextFont {
                font_size: FontSize::Px(10.5),
                ..default()
            },
            TextColor(col),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(-1000.0),
                top: Val::Px(-1000.0),
                ..default()
            },
            Visibility::Hidden,
            BodyLabelNode {
                body_entity: entity,
            },
        ));
    }
}

fn spawn_added_craft_labels_system(
    mut commands: Commands,
    crafts: Query<(Entity, &Spacecraft), Added<Spacecraft>>,
) {
    for (entity, craft) in &crafts {
        commands.spawn((
            Text::new(craft.name.clone()),
            TextFont {
                font_size: FontSize::Px(11.0),
                ..default()
            },
            TextColor(Color::srgba(0.32, 1.0, 0.88, 0.96)),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(-1000.0),
                top: Val::Px(-1000.0),
                ..default()
            },
            Visibility::Hidden,
            CraftLabelNode {
                craft_entity: entity,
            },
        ));
    }
}

fn update_scale_readout_system(
    time_warp: Res<UniverseTimeWarp>,
    cam_query: Query<&OrbitCamera>,
    mut scale_q: Query<&mut Text, With<ScaleReadoutText>>,
) {
    let Ok(orbit) = cam_query.single() else {
        return;
    };
    let Ok(mut scale) = scale_q.single_mut() else {
        return;
    };

    let warp_str = if time_warp.paused {
        "PAUSED".to_string()
    } else if time_warp.years_per_sec >= 1.0 {
        format!("{:.1} YR/S", time_warp.years_per_sec)
    } else {
        format!("{:.1} D/S", time_warp.years_per_sec * 365.25)
    };

    **scale = format!(
        "CAM DIST: {}  |  WARP: {}",
        format_cosmic_distance(orbit.radius_ly),
        warp_str
    );
}

fn update_telemetry_panel_system(
    time_warp: Res<UniverseTimeWarp>,
    hovered_craft: Res<HoveredCraft>,
    selected_craft: Res<SelectedCraft>,
    crafts: Query<&Spacecraft>,
    hovered_star: Res<HoveredStar>,
    selected_star: Res<SelectedStar>,
    stars: Query<&StarData>,
    hovered_body: Res<HoveredBody>,
    selected_body: Res<SelectedBody>,
    bodies: Query<&CelestialBody>,
    cam_query: Query<&OrbitCamera>,
    mut title_q: Query<&mut Text, (With<TelemetryTitleText>, Without<TelemetryBodyText>)>,
    mut body_q: Query<&mut Text, (With<TelemetryBodyText>, Without<TelemetryTitleText>)>,
) {
    let Ok(mut title) = title_q.single_mut() else {
        return;
    };
    let Ok(mut body_text) = body_q.single_mut() else {
        return;
    };

    // 1. Prefer hovered/selected spacecraft when active
    if let Some(craft_e) = hovered_craft.0.or(selected_craft.0) {
        if let Ok(craft) = crafts.get(craft_e) {
            let target_name = craft
                .target_body
                .and_then(|te| bodies.get(te).ok())
                .map(|b| b.name.as_str())
                .unwrap_or("NONE");

            let maneuver_block = if let Some(node) = &craft.maneuver {
                let eta_days = ((node.burn_time_years - time_warp.elapsed_years) * 365.25).max(0.0);
                let pred_line = if let Some(pred) = &node.predicted {
                    let p_ap = pred.new_orbit.semi_major_au * (1.0 + pred.new_orbit.eccentricity);
                    let p_pe = pred.new_orbit.semi_major_au * (1.0 - pred.new_orbit.eccentricity);
                    let ca_str = if let Some(ca) = &pred.closest_approach {
                        let ca_days = ((ca.time_years - time_warp.elapsed_years) * 365.25).max(0.0);
                        format!(
                            "CA DIST : {} (T+{:.0} d)\nCA RELV : {:.2} km/s",
                            format_ca_distance(ca.dist_au),
                            ca_days,
                            ca.rel_vel_km_s
                        )
                    } else {
                        "CA DIST : --".to_string()
                    };
                    format!("PRED AP : {:.3} / PE {:.3} AU\n{ca_str}", p_ap, p_pe)
                } else {
                    "PRED    : ESCAPE / UNBOUND".to_string()
                };

                format!(
                    "\n--- MANEUVER NODE ---\n\
                     BURN IN : T+{:.1} d  |  ΔV: {:.2} km/s\n\
                     P/N/R   : {:+.2} / {:+.2} / {:+.2}\n\
                     {pred_line}\n\
                     [UP/DN] Prograde  [LT/RT] Window\n\
                     [I/K] Norm [J/U] Rad [Shift] Fine\n\
                     [H] Hohmann Ref | [B] Burn Now | [M] Clear",
                    eta_days,
                    node.total_dv_km_s(),
                    node.prograde_km_s,
                    node.normal_km_s,
                    node.radial_km_s
                )
            } else {
                "\n[M] Place Maneuver Node  |  [T] Cycle Target".to_string()
            };

            let hull_mode = if craft.engine.cutaway_mode {
                "CUTAWAY"
            } else {
                "SHIELDED"
            };
            let eng = &craft.engine;

            **title = format!("{} [NTR PROBE]", craft.name);
            **body_text = format!(
                "AP / PE : {:.3} / {:.3} AU\n\
                 ECC/INC : {:.4}  |  {:.2} deg\n\
                 SPEED   : {:.2} km/s  |  T: {:.2} yr\n\
                 LH2 TANK: {:.0} / {:.0} kg (Isp {:.0}s)\n\
                 REM ΔV  : {:.2} km/s  |  HULL: {hull_mode}\n\
                 CORE    : {:.0} K  |  P: {:.1} MPa\n\
                 THRUST  : {:.1} kN  |  FLOW: {:.1} kg/s\n\
                 RADIATOR: {:.2} MW  |  TGT: {target_name}\n\
                 STATUS  : {}\n\
                 [C] 28m Inspect | [X] Cutaway | [Hold V] Fire{maneuver_block}",
                craft.apoapsis_au(),
                craft.periapsis_au(),
                craft.orbit.eccentricity,
                craft.orbit.inclination_rad.to_degrees(),
                craft.speed_km_s(),
                craft.orbit.period_years,
                craft.propellant_kg,
                craft.max_propellant_kg,
                craft.isp_s,
                craft.remaining_dv_km_s(),
                eng.core_temp_k,
                eng.chamber_pressure_mpa,
                eng.thrust_kn,
                eng.mass_flow_kg_s,
                eng.radiator_mw,
                craft.last_event
            );
            return;
        }
    }

    // 2. Prefer hovered/selected planet or moon when active
    if let Some(body_e) = hovered_body.0.or(selected_body.0) {
        if let Ok(b) = bodies.get(body_e) {
            let period_str = if b.period_years >= 1.0 {
                format!("{:.2} yr", b.period_years)
            } else {
                format!("{:.2} days", b.period_years * 365.25)
            };
            let cam_dist = cam_query
                .single()
                .map(|o| format_cosmic_distance(o.camera_pos_ly().distance(b.world_pos_ly)))
                .unwrap_or_default();

            **title = format!("{} ({})", b.name, b.host_star_name);
            **body_text = format!(
                "CLASS   : {}\n\
                 ORBIT A : {:.5} AU\n\
                 ECCENT  : {:.4}\n\
                 PERIOD  : {period_str}\n\
                 RADIUS  : {:.2} R_earth ({:.0} km)\n\
                 CAM DIST: {cam_dist}\n\n\
                 {}\n\n\
                 [DBL-CLICK / F] FLY CLOSE",
                b.category,
                b.semi_major_au,
                b.eccentricity,
                b.radius_earth,
                b.radius_earth * 6371.0,
                b.notes
            );
            return;
        }
    }

    let Some(entity) = hovered_star.0.or(selected_star.0) else {
        return;
    };
    let Ok(star) = stars.get(entity) else {
        return;
    };

    let status_tag = if hovered_star.0 == Some(entity) && selected_star.0 != Some(entity) {
        " [HOVER]"
    } else {
        ""
    };
    let con_suffix = if star.con.is_empty() {
        String::new()
    } else {
        format!(" ({})", star.con)
    };
    **title = format!("{}{}{}", star.name, con_suffix, status_tag);

    let mut ids = Vec::new();
    if !star.hip.is_empty() {
        ids.push(format!("HIP {}", star.hip));
    }
    if !star.gl.is_empty() {
        ids.push(star.gl.clone());
    }
    if !star.bf.is_empty() {
        ids.push(star.bf.clone());
    }
    let id_line = if ids.is_empty() {
        format!("HYG #{}", star.id)
    } else {
        ids.join(" | ")
    };

    let spect = if star.spect.is_empty() {
        "Unknown"
    } else {
        star.spect.as_str()
    };
    let cam_dist = cam_query
        .single()
        .map(|o| format_cosmic_distance(o.camera_pos_ly().distance(star.world_pos.as_dvec3())))
        .unwrap_or_default();
    let lum_str = if star.lum >= 0.01 {
        format!("{:.3} L_sun", star.lum)
    } else {
        format!("{:.2e} L_sun", star.lum)
    };

    **body_text = format!(
        "CATALOG : {id_line}\n\
         SPECTRAL: {spect}  (~{:.0} K, B-V {:.2})\n\
         DIST SOL: {:.3} ly  ({:.3} pc)\n\
         CAM DIST: {cam_dist}\n\
         LUMINOS : {lum_str}\n\
         ABS MAG : {:.2}  |  APP MAG: {:.2}\n\
         EQ (LY) : X {:+.2}  Y {:+.2}  Z {:+.2}\n\n\
         [SCROLL IN / DBL-CLICK] ZOOM TO SYSTEM",
        star.temp_kelvin,
        star.ci,
        star.dist_ly,
        star.dist_pc,
        star.absmag,
        star.mag,
        star.equatorial_ly.x,
        star.equatorial_ly.y,
        star.equatorial_ly.z,
    );
}

fn update_landmark_labels_system(
    settings: Res<StarMapSettings>,
    cam_query: Query<(&Camera, &GlobalTransform, &OrbitCamera)>,
    stars: Query<&StarData>,
    mut labels: Query<(Entity, &StarLabelNode, &mut Node, &mut Visibility)>,
) {
    let Ok((camera, cam_gt, orbit)) = cam_query.single() else {
        return;
    };
    let show = settings.show_labels && orbit.radius_ly > 0.015;
    let cam_ly = orbit.camera_pos_ly();
    let ly_to_gpu = orbit.ly_to_gpu();

    let mut candidates: Vec<(Entity, Vec2, f64, bool)> = Vec::new();
    for (label_e, label, _, mut vis) in &mut labels {
        *vis = Visibility::Hidden;
        if !show {
            continue;
        }
        let Ok(star) = stars.get(label.star_entity) else {
            continue;
        };
        let star_ly = star.world_pos.as_dvec3();
        let cam_dist = cam_ly.distance(star_ly);
        if star.id != 0 && cam_dist > 700.0 {
            continue;
        }
        let rel_focus = star_ly - orbit.focus_ly;
        let focus_dist = rel_focus.length();
        let gpu_pos = if focus_dist > 1e-7 {
            ((rel_focus / focus_dist) * (focus_dist * ly_to_gpu).min(4200.0)).as_vec3()
        } else {
            Vec3::ZERO
        };

        if let Ok(screen_pos) = camera.world_to_viewport(cam_gt, gpu_pos) {
            candidates.push((label_e, screen_pos, cam_dist, star.id == 0));
        }
    }

    candidates.sort_by(|a, b| b.3.cmp(&a.3).then_with(|| a.2.total_cmp(&b.2)));

    let mut placed: Vec<Vec2> = Vec::with_capacity(candidates.len());
    for (label_e, pos, _, _) in candidates {
        let mut draw_pos = Vec2::new(pos.x + 11.0, pos.y - 7.0);
        let overlaps = |p: Vec2, existing: &[Vec2]| {
            existing
                .iter()
                .any(|o| (p.x - o.x).abs() < 110.0 && (p.y - o.y).abs() < 15.0)
        };
        if overlaps(draw_pos, &placed) {
            let shifted = Vec2::new(pos.x + 11.0, pos.y + 10.0);
            if overlaps(shifted, &placed) {
                continue;
            }
            draw_pos = shifted;
        }
        placed.push(draw_pos);
        if let Ok((_, _, mut node, mut vis)) = labels.get_mut(label_e) {
            node.left = Val::Px(draw_pos.x);
            node.top = Val::Px(draw_pos.y);
            *vis = Visibility::Visible;
        }
    }
}

fn update_body_labels_system(
    settings: Res<StarMapSettings>,
    cam_query: Query<(&Camera, &GlobalTransform, &OrbitCamera)>,
    bodies: Query<&CelestialBody>,
    mut labels: Query<(&BodyLabelNode, &mut Node, &mut Visibility)>,
) {
    let Ok((camera, cam_gt, orbit)) = cam_query.single() else {
        return;
    };
    let ly_to_gpu = orbit.ly_to_gpu();

    for (label, mut node, mut vis) in &mut labels {
        if !settings.show_labels {
            *vis = Visibility::Hidden;
            continue;
        }
        let Ok(body) = bodies.get(label.body_entity) else {
            *vis = Visibility::Hidden;
            continue;
        };

        // Naturally show planet/moon labels only once their orbit is legible (> 0.35 GPU units)
        let orbit_gpu = (body.semi_major_au * AU_IN_LY * ly_to_gpu) as f32;
        if orbit_gpu < 0.35 || orbit_gpu > 4000.0 {
            *vis = Visibility::Hidden;
            continue;
        }

        let gpu_pos = orbit.world_ly_to_gpu(body.world_pos_ly);
        if gpu_pos.length() > 6000.0 {
            *vis = Visibility::Hidden;
            continue;
        }

        match camera.world_to_viewport(cam_gt, gpu_pos) {
            Ok(screen_pos) => {
                node.left = Val::Px(screen_pos.x + 10.0);
                node.top = Val::Px(screen_pos.y - 7.0);
                *vis = Visibility::Visible;
            }
            Err(_) => {
                *vis = Visibility::Hidden;
            }
        }
    }
}

fn update_craft_labels_system(
    settings: Res<StarMapSettings>,
    cam_query: Query<(&Camera, &GlobalTransform, &OrbitCamera)>,
    crafts: Query<&Spacecraft>,
    mut labels: Query<(&CraftLabelNode, &mut Node, &mut Visibility)>,
) {
    let Ok((camera, cam_gt, orbit)) = cam_query.single() else {
        return;
    };
    let ly_to_gpu = orbit.ly_to_gpu();

    for (label, mut node, mut vis) in &mut labels {
        if !settings.show_labels {
            *vis = Visibility::Hidden;
            continue;
        }
        let Ok(craft) = crafts.get(label.craft_entity) else {
            *vis = Visibility::Hidden;
            continue;
        };

        let orbit_gpu = (craft.orbit.semi_major_au * AU_IN_LY * ly_to_gpu) as f32;
        if orbit_gpu < 0.15 {
            *vis = Visibility::Hidden;
            continue;
        }

        let gpu_pos = orbit.world_ly_to_gpu(craft.world_pos_ly);
        if gpu_pos.length() > 6000.0 {
            *vis = Visibility::Hidden;
            continue;
        }

        match camera.world_to_viewport(cam_gt, gpu_pos) {
            Ok(screen_pos) => {
                node.left = Val::Px(screen_pos.x + 12.0);
                node.top = Val::Px(screen_pos.y - 8.0);
                *vis = Visibility::Visible;
            }
            Err(_) => {
                *vis = Visibility::Hidden;
            }
        }
    }
}
