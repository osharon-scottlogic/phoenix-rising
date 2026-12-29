//! App state. Rust is the single source of truth; the shell only renders what
//! it is told through [`ShellEvent::State`].

use bevy::prelude::*;

use crate::bridge::{Bridge, Command, Settings, ShellEvent};
use crate::net::Net;

#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum AppState {
    #[default]
    Loading,
    Menu,
    Flying,
    /// Single-player only.
    Paused,
}

impl AppState {
    fn name(self) -> &'static str {
        match self {
            AppState::Loading => "loading",
            AppState::Menu => "menu",
            AppState::Flying => "flying",
            AppState::Paused => "paused",
        }
    }
}

/// Fired when a flight should (re)start from the spawn point.
#[derive(Message, Debug, Clone, Copy)]
pub struct RestartFlight;

/// Fired to swap in another scenario: a fresh in-process server, and the
/// world rebuilt while the app shows `Loading`. With `then_fly`, the flight
/// starts as soon as the world is built; otherwise the menu comes back.
#[derive(Message, Debug, Clone)]
pub struct LoadScenario {
    pub id: String,
    pub then_fly: bool,
}

pub struct StatePlugin;

impl Plugin for StatePlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<AppState>()
            .add_message::<RestartFlight>()
            .add_message::<LoadScenario>()
            .add_systems(PreUpdate, handle_commands)
            .add_systems(Update, (report_state, pause_key));
    }
}

fn handle_commands(
    bridge: Res<Bridge>,
    state: Res<State<AppState>>,
    mut next: ResMut<NextState<AppState>>,
    mut settings: ResMut<Settings>,
    mut restart: MessageWriter<RestartFlight>,
    mut load: MessageWriter<LoadScenario>,
    mut net: ResMut<Net>,
) {
    for command in bridge.take_commands() {
        let now = *state.get();
        match command {
            Command::StartFlight { scenario, ship } if now == AppState::Menu => {
                if ship.is_some() {
                    net.ship = ship;
                }
                match scenario {
                    Some(id) if id != net.scenario_id => {
                        if phoenix_sim::scenario(&id).is_some() {
                            load.write(LoadScenario { id, then_fly: true });
                            next.set(AppState::Loading);
                        } else {
                            bridge
                                .emit(ShellEvent::Error { message: format!("No scenario {id}.") });
                        }
                    }
                    _ => {
                        restart.write(RestartFlight);
                        next.set(AppState::Flying);
                    }
                }
            }
            Command::Pause if now == AppState::Flying => next.set(AppState::Paused),
            Command::Resume if now == AppState::Paused => next.set(AppState::Flying),
            Command::Restart if matches!(now, AppState::Flying | AppState::Paused) => {
                restart.write(RestartFlight);
                next.set(AppState::Flying);
            }
            Command::QuitToMenu if matches!(now, AppState::Flying | AppState::Paused) => {
                next.set(AppState::Menu);
            }
            Command::JoinServer { url } => bridge.emit(ShellEvent::Error {
                message: format!(
                    "Joining {url} isn't available yet: multiplayer arrives in the next milestone."
                ),
            }),
            Command::UpdateSettings { settings: s } => *settings = s,
            _ => {}
        }
    }
}

fn report_state(state: Res<State<AppState>>, bridge: Res<Bridge>) {
    if state.is_changed() {
        bridge.emit(ShellEvent::State { state: state.get().name().into() });
    }
}

fn pause_key(
    keys: Res<ButtonInput<KeyCode>>,
    state: Res<State<AppState>>,
    mut next: ResMut<NextState<AppState>>,
) {
    if keys.just_pressed(KeyCode::KeyP) {
        match state.get() {
            AppState::Flying => next.set(AppState::Paused),
            AppState::Paused => next.set(AppState::Flying),
            _ => {}
        }
    }
}
