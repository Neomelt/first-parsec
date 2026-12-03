mod picking;
mod render;
mod spawn;

use std::collections::HashMap;

use bevy::{math::DVec3, prelude::*};

use crate::{
    camera::UniverseStage,
    materials::{CoronaMaterial, PhotosphereMaterial, PlanetRingMaterial},
    orbits::{kepler_offset_ly, KeplerElements},
};

pub(crate) const EARTH_RADIUS_KM: f64 = 6_371.0;
pub(crate) const SOL_RADIUS_KM: f64 = 696_340.0;

#[derive(Resource)]
pub struct UniverseTimeWarp {
    /// Simulated years elapsed per real second.
    pub years_per_sec: f64,
    pub paused: bool,
    pub elapsed_years: f64,
}

impl Default for UniverseTimeWarp {
    fn default() -> Self {
        Self {
            years_per_sec: 0.02,
            paused: false,
            elapsed_years: 0.0,
        }
    }
}

#[derive(Resource, Default)]
pub struct SelectedBody(pub Option<Entity>);

#[derive(Resource, Default)]
pub struct HoveredBody(pub Option<Entity>);

#[derive(Resource, Default)]
pub(crate) struct LastBodyClick(pub Option<(Entity, f64)>);

/// Unified always-existing celestial body (planet, moon, or binary companion star)
/// living continuously in the single `f64` universe at its true real-AU orbit & real physical radius!
#[derive(Component, Clone)]
pub struct CelestialBody {
    pub name: String,
    pub category: String,
    pub host_star_name: String,
    pub host_star_pos_ly: DVec3,
    pub parent_body: Option<Entity>,
    pub semi_major_au: f64,
    pub eccentricity: f64,
    pub inclination_rad: f64,
    pub period_years: f64,
    pub phase_offset: f64,
    pub radius_ly: f64,
    pub radius_earth: f32,
    pub is_companion_star: bool,
    pub marker_color: Color,
    pub notes: String,
    pub axial_tilt_rad: f32,
    pub spin_speed: f32,
    pub world_pos_ly: DVec3,
}

impl CelestialBody {
    #[inline]
    pub fn kepler_elements(&self) -> KeplerElements {
        KeplerElements::simple(
            self.semi_major_au,
            self.eccentricity,
            self.inclination_rad,
            self.period_years,
            self.phase_offset,
        )
    }
}

#[derive(Component)]
pub(crate) struct PlanetRingLink {
    pub parent_planet: Entity,
    pub material: Handle<PlanetRingMaterial>,
}

/// 3D boiling photosphere + corona rendered continuously for the closest real star (< 0.12 ly).
#[derive(Component)]
pub(crate) struct LocalStarRig {
    pub active_star: Option<Entity>,
    pub star_pos_ly: DVec3,
    pub star_radius_ly: f64,
    pub photosphere_mat: Handle<PhotosphereMaterial>,
    pub corona_mat: Handle<CoronaMaterial>,
}

#[derive(Component)]
pub(crate) struct CoronaBillboard;

pub struct StarSystemPlugin;

impl Plugin for StarSystemPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<UniverseTimeWarp>()
            .init_resource::<SelectedBody>()
            .init_resource::<HoveredBody>()
            .init_resource::<LastBodyClick>()
            .add_systems(PostStartup, spawn::spawn_always_alive_universe_bodies)
            .add_systems(
                Update,
                (time_warp_input_system, advance_celestial_orbits_system)
                    .chain()
                    .in_set(UniverseStage::AdvanceOrbits),
            )
            .add_systems(
                Update,
                (
                    render::update_local_star_rig_system,
                    render::sync_celestial_transforms_system,
                    render::sync_planet_lighting_and_rings_system,
                    render::billboard_coronas_system,
                    picking::pick_celestial_body_system,
                    render::draw_orbits_and_markers_system,
                )
                    .chain()
                    .in_set(UniverseStage::SyncRender),
            );
    }
}

fn time_warp_input_system(
    keys: Res<ButtonInput<KeyCode>>,
    mut time_warp: ResMut<UniverseTimeWarp>,
) {
    if keys.just_pressed(KeyCode::Space) {
        time_warp.paused = !time_warp.paused;
    }
    if keys.just_pressed(KeyCode::BracketRight) || keys.just_pressed(KeyCode::Equal) {
        time_warp.years_per_sec = (time_warp.years_per_sec * 2.0).min(256.0);
    }
    if keys.just_pressed(KeyCode::BracketLeft) || keys.just_pressed(KeyCode::Minus) {
        time_warp.years_per_sec = (time_warp.years_per_sec * 0.5).max(0.00025);
    }
}

fn advance_celestial_orbits_system(
    time: Res<Time>,
    mut time_warp: ResMut<UniverseTimeWarp>,
    mut bodies: Query<(Entity, &mut CelestialBody)>,
) {
    if !time_warp.paused {
        time_warp.elapsed_years += (time.delta_secs() as f64) * time_warp.years_per_sec;
    }

    let mut parent_positions: HashMap<Entity, DVec3> = HashMap::new();
    for (entity, mut body) in &mut bodies {
        if body.parent_body.is_some() {
            continue;
        }
        let pos_ly =
            body.host_star_pos_ly + kepler_offset_ly(&body.kepler_elements(), time_warp.elapsed_years);
        body.world_pos_ly = pos_ly;
        parent_positions.insert(entity, pos_ly);
    }

    for (_, mut body) in &mut bodies {
        let Some(parent_e) = body.parent_body else {
            continue;
        };
        if let Some(&parent_pos_ly) = parent_positions.get(&parent_e) {
            body.world_pos_ly =
                parent_pos_ly + kepler_offset_ly(&body.kepler_elements(), time_warp.elapsed_years);
        }
    }
}
