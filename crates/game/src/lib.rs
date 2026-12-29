//! Bevy client plugins for Phoenix Rising.
//!
//! Glue only: the rules live in `sim` and `flight-model`. This crate draws the
//! world, turns devices into `Controls`, and talks to a server through a
//! [`net::Link`]. It knows nothing about JavaScript; `crates/web` connects the
//! [`bridge::Bridge`] queues to the TypeScript shell.

#![allow(clippy::type_complexity)] // Normal for Bevy queries.

pub mod aircraft;
pub mod bridge;
pub mod camera;
pub mod input;
pub mod instruments;
pub mod maze;
pub mod net;
pub mod origin;
pub mod ships;
pub mod sonar_view;
pub mod spheres;
pub mod state;
pub mod target_hud;
pub mod terrain;
pub mod toon;

pub use bevy;

use bevy::prelude::*;
use bridge::{Bridge, Settings};

/// Everything the client needs, in one plugin.
pub struct GamePlugin {
    pub bridge: Bridge,
    pub settings: Settings,
}

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(self.bridge.clone())
            .insert_resource(self.settings.clone())
            .insert_resource(Time::<Fixed>::from_hz(phoenix_sim::TICK_HZ as f64))
            .insert_resource(ClearColor(toon::palette::SKY))
            .add_plugins((
                toon::ToonPlugin,
                state::StatePlugin,
                origin::OriginPlugin,
                input::InputPlugin,
                net::NetPlugin,
                terrain::TerrainPlugin,
                aircraft::AircraftPlugin,
                camera::CameraPlugin,
                instruments::InstrumentsPlugin,
                spheres::SpheresPlugin,
                target_hud::TargetHudPlugin,
            ));
    }
}

/// Build the whole app. `canvas` is a CSS selector for the canvas to draw
/// into (web), or `None` for a native window.
pub fn build_app(canvas: Option<String>, bridge: Bridge, settings: Settings) -> App {
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Phoenix Rising".into(),
                    canvas,
                    fit_canvas_to_parent: true,
                    // Let the page keep F5, Ctrl+R and friends.
                    prevent_default_event_handling: false,
                    ..default()
                }),
                ..default()
            })
            .set(bevy::log::LogPlugin { level: bevy::log::Level::WARN, ..default() }),
    )
    .add_plugins(GamePlugin { bridge, settings });
    app
}
