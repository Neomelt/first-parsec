mod camera;
mod catalog;
mod craft;
mod materials;
mod orbits;
mod starfield;
mod system_view;
mod systems_data;
mod ui;

use bevy::prelude::*;

fn main() {
    App::new()
        .insert_resource(ClearColor(Color::srgb(0.001, 0.0015, 0.003)))
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "First Parsec — Real HYG v4.4 Universe".into(),
                resolution: (1440, 900).into(),
                ..default()
            }),
            ..default()
        }))
        .add_plugins((
            materials::SpaceMaterialsPlugin,
            catalog::CatalogPlugin,
            camera::CameraPlugin,
            starfield::StarfieldPlugin,
            system_view::StarSystemPlugin,
            craft::CraftPlugin,
            ui::HudPlugin,
        ))
        .run();
}
