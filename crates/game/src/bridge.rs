//! The command/event API between the shell and the game. Commands come in from
//! the shell, events go out. Both sides only exchange these small messages;
//! no per-frame data crosses the boundary.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

/// Player settings. Stored by the shell (localStorage) and passed in at
/// startup and on change.
#[derive(Resource, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Pull back on the stick to climb (flight-sim style) when false; push
    /// up to climb when true.
    pub invert_pitch: bool,
    /// 0..1 strength of the speed blur near top speed. Stored now, drawn later.
    pub speed_blur: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { invert_pitch: false, speed_blur: 0.5 }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Command {
    /// Fly the scenario with this id (see [`ShellEvent::Scenarios`]), or the
    /// one already loaded when `scenario` is left out.
    StartFlight {
        #[serde(default)]
        scenario: Option<String>,
        /// Ship id from [`ShellEvent::Ships`]; left out keeps the last pick.
        #[serde(default)]
        ship: Option<String>,
    },
    Pause,
    Resume,
    Restart,
    QuitToMenu,
    JoinServer {
        url: String,
    },
    UpdateSettings {
        settings: Settings,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ShellEvent {
    State {
        state: String,
    },
    /// The scenarios on offer, in menu order, and the one loaded now. Sent
    /// once at startup.
    Scenarios {
        scenarios: Vec<ScenarioInfo>,
        loaded: String,
    },
    /// The ships on offer, in menu order, and the default pick. Sent once
    /// at startup.
    Ships {
        ships: Vec<ShipInfo>,
        default: String,
    },
    LoadingProgress {
        fraction: f32,
    },
    TargetReached {
        seconds: f64,
    },
    Destroyed,
    InputCaptured {
        captured: bool,
    },
    Error {
        message: String,
    },
}

/// One entry in the menu's scenario list.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScenarioInfo {
    pub id: String,
    pub name: String,
    pub description: String,
}

/// One entry in the menu's ship list: enough to choose by.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShipInfo {
    pub id: String,
    pub name: String,
    pub class: phoenix_protocol::ShipClass,
    pub description: String,
    /// Seats, pilot included.
    pub crew: u32,
    /// m
    pub length: f64,
    /// t
    pub mass: f64,
    /// m/s
    pub max_speed: f64,
    /// m/s²
    pub max_acceleration: f64,
    pub shield: f64,
    pub cost: u32,
}

/// Shared queues. The game drains `commands` and fills `events`.
#[derive(Resource, Clone, Default)]
pub struct Bridge {
    pub commands: Arc<Mutex<VecDeque<Command>>>,
    pub events: Arc<Mutex<VecDeque<ShellEvent>>>,
}

impl Bridge {
    pub fn push_command(&self, c: Command) {
        self.commands.lock().unwrap().push_back(c);
    }

    pub fn emit(&self, e: ShellEvent) {
        self.events.lock().unwrap().push_back(e);
    }

    pub fn take_commands(&self) -> Vec<Command> {
        self.commands.lock().unwrap().drain(..).collect()
    }

    pub fn take_events(&self) -> Vec<ShellEvent> {
        self.events.lock().unwrap().drain(..).collect()
    }
}
