use bevy::prelude::*;

use crate::{
    camera::OrbitCamera,
    catalog::{LandmarkStar, StarCatalog, StarData, PC_TO_LY},
    starfield::{HoveredStar, SelectedStar, StarMapSettings},
    system_view::{ActiveSystem, HoveredBody, OrbitingBody, SelectedBody, SystemTimeWarp, ViewMode},
};

#[derive(Component)]
struct HeaderSubtitleText;

#[derive(Component)]
struct ScaleReadoutText;

#[derive(Component)]
struct TelemetryTitleText;

#[derive(Component)]
struct TelemetryBodyText;

#[derive(Component)]
struct ControlsHintText;

#[derive(Component)]
struct StarLabelNode {
    star_entity: Entity,
}

#[derive(Component)]
struct BodyLabelNode {
    body_entity: Entity,
}

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_hud)
            .add_systems(PostStartup, spawn_landmark_labels)
            .add_systems(OnExit(ViewMode::StarSystem), cleanup_body_labels)
            .add_systems(
                Update,
                (
                    update_header_and_controls_system,
                    update_telemetry_panel_system,
                    update_landmark_labels_system,
                    (spawn_added_body_labels_system, update_body_labels_system)
                        .chain()
                        .run_if(in_state(ViewMode::StarSystem)),
                ),
            );
    }
}

fn setup_hud(mut commands: Commands, catalog: Res<StarCatalog>) {
    let panel_bg = BackgroundColor(Color::srgba(0.02, 0.035, 0.065, 0.62));
    let panel_border = BorderColor::all(Color::srgba(0.32, 0.60, 0.82, 0.24));

    // Top-left minimal header & scale readout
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
                    "HYG v4.4 | {} REAL STARS | MILKY WAY",
                    catalog.full_stars.len()
                )),
                TextFont {
                    font_size: FontSize::Px(10.5),
                    ..default()
                },
                TextColor(Color::srgba(0.56, 0.72, 0.86, 0.82)),
                HeaderSubtitleText,
            ));
            parent.spawn((
                Text::new("CAM DIST: 18.0 LY (5.52 PC)"),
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

    // Bottom-left compact controls legend (wraps cleanly on narrower windows)
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: Val::Px(14.0),
                left: Val::Px(14.0),
                right: Val::Px(14.0),
                max_width: Val::Px(1120.0),
                padding: UiRect::axes(Val::Px(12.0), Val::Px(7.0)),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.02, 0.035, 0.065, 0.54)),
            BorderColor::all(Color::srgba(0.28, 0.56, 0.78, 0.18)),
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new(""),
                TextFont {
                    font_size: FontSize::Px(10.5),
                    ..default()
                },
                TextColor(Color::srgba(0.70, 0.80, 0.90, 0.82)),
                ControlsHintText,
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
    bodies: Query<(Entity, &OrbitingBody), Added<OrbitingBody>>,
) {
    for (entity, body) in &bodies {
        let col = if body.is_companion_star {
            Color::srgba(1.0, 0.86, 0.56, 0.92)
        } else {
            Color::srgba(0.76, 0.88, 0.98, 0.78)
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

fn cleanup_body_labels(mut commands: Commands, labels: Query<Entity, With<BodyLabelNode>>) {
    for e in &labels {
        commands.entity(e).despawn();
    }
}

fn update_header_and_controls_system(
    view_mode: Res<State<ViewMode>>,
    catalog: Res<StarCatalog>,
    active_system: Res<ActiveSystem>,
    time_warp: Res<SystemTimeWarp>,
    cam_query: Query<&OrbitCamera>,
    mut sub_q: Query<
        &mut Text,
        (
            With<HeaderSubtitleText>,
            Without<ScaleReadoutText>,
            Without<ControlsHintText>,
        ),
    >,
    mut scale_q: Query<
        &mut Text,
        (
            With<ScaleReadoutText>,
            Without<HeaderSubtitleText>,
            Without<ControlsHintText>,
        ),
    >,
    mut hint_q: Query<
        &mut Text,
        (
            With<ControlsHintText>,
            Without<HeaderSubtitleText>,
            Without<ScaleReadoutText>,
        ),
    >,
) {
    let Ok(orbit) = cam_query.single() else {
        return;
    };

    match view_mode.get() {
        ViewMode::Interstellar => {
            if let Ok(mut sub) = sub_q.single_mut() {
                **sub = format!(
                    "HYG v4.4 | {} REAL STARS | MILKY WAY",
                    catalog.full_stars.len()
                );
            }
            if let Ok(mut scale) = scale_q.single_mut() {
                **scale = format!(
                    "CAM DIST: {:.2} LY ({:.2} PC)  |  SOL OFFSET: {:.2} LY",
                    orbit.radius,
                    orbit.radius / PC_TO_LY,
                    orbit.focus.length()
                );
            }
            if let Ok(mut hint) = hint_q.single_mut() {
                **hint = "LMB: Orbit | RMB/WASD: Pan | Scroll: Zoom | Click: Select | Enter: Dive In | F: Fly | Tab: Landmark | G: Grid | L: Labels | R: Sol".into();
            }
        }
        ViewMode::StarSystem => {
            if let Ok(mut sub) = sub_q.single_mut() {
                **sub = format!(
                    "SYSTEM VIEW | {} ({}) | {:.2} LY FROM SOL",
                    active_system.star_name.to_uppercase(),
                    active_system.star_spect,
                    active_system.star_dist_ly
                );
            }
            if let Ok(mut scale) = scale_q.single_mut() {
                let warp_label = if time_warp.paused {
                    "PAUSED".to_string()
                } else if time_warp.years_per_sec >= 1.0 {
                    format!("{:.1} YR/S", time_warp.years_per_sec)
                } else {
                    format!("{:.1} DAYS/S", time_warp.years_per_sec * 365.25)
                };
                **scale = format!(
                    "EPOCH +{:.2} YR  |  TIME WARP: {}",
                    time_warp.elapsed_years, warp_label
                );
            }
            if let Ok(mut hint) = hint_q.single_mut() {
                **hint = "LMB: Orbit | Scroll: Zoom | Click Planet | F: Follow | R: Star | Space: Pause | [/]: Warp | G: Orbits | L: Labels | Esc: Galaxy".into();
            }
        }
    }
}

fn update_telemetry_panel_system(
    view_mode: Res<State<ViewMode>>,
    hovered_star: Res<HoveredStar>,
    selected_star: Res<SelectedStar>,
    stars: Query<&StarData>,
    active_system: Res<ActiveSystem>,
    hovered_body: Res<HoveredBody>,
    selected_body: Res<SelectedBody>,
    bodies: Query<&OrbitingBody>,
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

    match view_mode.get() {
        ViewMode::Interstellar => {
            let target_entity = hovered_star.0.or(selected_star.0);
            let Some(entity) = target_entity else {
                return;
            };
            let Ok(star) = stars.get(entity) else {
                return;
            };

            let status_tag =
                if hovered_star.0 == Some(entity) && selected_star.0 != Some(entity) {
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
            let focus_dist = cam_query
                .single()
                .map(|o| o.focus.distance(star.world_pos))
                .unwrap_or(star.dist_ly);
            let lum_str = if star.lum >= 0.01 {
                format!("{:.3} L_sun", star.lum)
            } else {
                format!("{:.2e} L_sun", star.lum)
            };

            **body_text = format!(
                "CATALOG : {id_line}\n\
                 SPECTRAL: {spect}  (~{:.0} K, B-V {:.2})\n\
                 DIST SOL: {:.3} ly  ({:.3} pc)\n\
                 DIST FOC: {:.3} ly\n\
                 LUMINOS : {lum_str}\n\
                 ABS MAG : {:.2}  |  APP MAG: {:.2}\n\
                 EQ (LY) : X {:+.2}  Y {:+.2}  Z {:+.2}\n\n\
                 [ENTER] DIVE INTO STAR SYSTEM",
                star.temp_kelvin,
                star.ci,
                star.dist_ly,
                star.dist_pc,
                focus_dist,
                star.absmag,
                star.mag,
                star.equatorial_ly.x,
                star.equatorial_ly.y,
                star.equatorial_ly.z,
            );
        }
        ViewMode::StarSystem => {
            if let Some(body_e) = hovered_body.0.or(selected_body.0) {
                if let Ok(b) = bodies.get(body_e) {
                    let period_str = if b.period_years >= 1.0 {
                        format!("{:.2} yr", b.period_years)
                    } else {
                        format!("{:.2} days", b.period_years * 365.25)
                    };
                    **title = b.name.clone();
                    **body_text = format!(
                        "CLASS   : {}\n\
                         ORBIT A : {:.4} AU\n\
                         ECCENT  : {:.3}\n\
                         PERIOD  : {period_str}\n\
                         RADIUS  : {:.2} R_earth\n\n\
                         {}\n\n\
                         [F] FOLLOW BODY  |  [ESC] GALAXY MAP",
                        b.category, b.semi_major_au, b.eccentricity, b.radius_earth, b.notes
                    );
                    return;
                }
            }

            **title = active_system.star_name.clone();
            **body_text = format!(
                "SPECTRAL: {}  (~{:.0} K)\n\
                 DIST SOL: {:.2} ly\n\n\
                 {}\n\n\
                 [ESC] RETURN TO 119k STAR GALAXY",
                active_system.star_spect,
                active_system.star_temp_k,
                active_system.star_dist_ly,
                active_system.summary,
            );
        }
    }
}

fn update_landmark_labels_system(
    view_mode: Res<State<ViewMode>>,
    settings: Res<StarMapSettings>,
    cam_query: Query<(&Camera, &GlobalTransform), With<OrbitCamera>>,
    stars: Query<&StarData>,
    mut labels: Query<(Entity, &StarLabelNode, &mut Node, &mut Visibility)>,
) {
    let Ok((camera, cam_gt)) = cam_query.single() else {
        return;
    };
    let show = *view_mode.get() == ViewMode::Interstellar && settings.show_labels;
    let cam_pos = cam_gt.translation();

    // Sort candidates by priority (Sol first, then closest to camera) to prevent label collisions
    let mut candidates: Vec<(Entity, Vec2, f32, bool)> = Vec::new();
    for (label_e, label, _, mut vis) in &mut labels {
        *vis = Visibility::Hidden;
        if !show {
            continue;
        }
        let Ok(star) = stars.get(label.star_entity) else {
            continue;
        };
        let cam_dist = cam_pos.distance(star.world_pos);
        if star.id != 0 && cam_dist > 700.0 {
            continue;
        }
        if let Ok(screen_pos) = camera.world_to_viewport(cam_gt, star.world_pos) {
            candidates.push((label_e, screen_pos, cam_dist, star.id == 0));
        }
    }

    candidates.sort_by(|a, b| {
        b.3.cmp(&a.3).then_with(|| a.2.total_cmp(&b.2))
    });

    let mut placed: Vec<Vec2> = Vec::with_capacity(candidates.len());
    for (label_e, pos, _, _) in candidates {
        let mut draw_pos = Vec2::new(pos.x + 11.0, pos.y - 7.0);
        // If colliding with an already placed closer label, try shifting slightly below; otherwise hide cleanly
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
    cam_query: Query<(&Camera, &GlobalTransform), With<OrbitCamera>>,
    bodies: Query<&Transform, With<OrbitingBody>>,
    mut labels: Query<(&BodyLabelNode, &mut Node, &mut Visibility)>,
) {
    let Ok((camera, cam_gt)) = cam_query.single() else {
        return;
    };

    for (label, mut node, mut vis) in &mut labels {
        if !settings.show_labels {
            *vis = Visibility::Hidden;
            continue;
        }
        let Ok(tf) = bodies.get(label.body_entity) else {
            *vis = Visibility::Hidden;
            continue;
        };
        match camera.world_to_viewport(cam_gt, tf.translation) {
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
