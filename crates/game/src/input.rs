//! Keyboard and gamepad into a per-tick [`Controls`] value.
//!
//! Gameplay input is live only while the window is focused and the player
//! hasn't pressed Escape. On Escape or focus loss controls snap to neutral
//! (browsers may never deliver the key-up). The world keeps running.

use bevy::prelude::*;
use bevy::window::WindowFocused;
use phoenix_protocol::Controls;

use crate::bridge::{Bridge, Settings, ShellEvent};

/// The controls the local pilot is holding right now.
#[derive(Resource, Debug, Clone, Copy, Default)]
pub struct LocalControls(pub Controls);

#[derive(Resource, Debug, Clone, Copy)]
pub struct InputCapture {
    pub captured: bool,
}

/// Keyboard axes ramp at this rate (full deflection per second), so a tap is
/// gentle and a hold is full stick. A first guess.
const KEY_AXIS_RATE: f32 = 5.0;

pub struct InputPlugin;

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LocalControls>()
            .insert_resource(InputCapture { captured: true })
            .add_systems(PreUpdate, capture.after(bevy::input::InputSystems))
            .add_systems(FixedPreUpdate, read_controls);
    }
}

fn capture(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut focus: MessageReader<WindowFocused>,
    mut cap: ResMut<InputCapture>,
    mut controls: ResMut<LocalControls>,
    bridge: Res<Bridge>,
) {
    let before = cap.captured;
    for f in focus.read() {
        cap.captured = f.focused;
    }
    if keys.just_pressed(KeyCode::Escape) {
        cap.captured = false;
    }
    if !cap.captured && mouse.get_just_pressed().next().is_some() {
        cap.captured = true;
    }
    if !cap.captured {
        controls.0 = Controls::NEUTRAL;
    }
    if before != cap.captured {
        bridge.emit(ShellEvent::InputCaptured { captured: cap.captured });
    }
}

fn read_controls(
    keys: Res<ButtonInput<KeyCode>>,
    gamepads: Query<&Gamepad>,
    cap: Res<InputCapture>,
    settings: Res<Settings>,
    time: Res<Time>,
    mut controls: ResMut<LocalControls>,
) {
    if !cap.captured {
        controls.0 = Controls::NEUTRAL;
        return;
    }
    let held = |codes: &[KeyCode]| codes.iter().any(|k| keys.pressed(*k));
    let axis = |neg: &[KeyCode], pos: &[KeyCode]| held(pos) as i8 as f32 - held(neg) as i8 as f32;

    // Flight-stick convention: W / Up pushes the nose down.
    let mut key_pitch =
        axis(&[KeyCode::KeyW, KeyCode::ArrowUp], &[KeyCode::KeyS, KeyCode::ArrowDown]);
    if settings.invert_pitch {
        key_pitch = -key_pitch;
    }
    let key_roll =
        axis(&[KeyCode::KeyA, KeyCode::ArrowLeft], &[KeyCode::KeyD, KeyCode::ArrowRight]);

    let dt = time.delta_secs();
    let ramp = |current: f32, target: f32| {
        let step = KEY_AXIS_RATE * dt;
        // Snap back to centre faster than we deflect.
        let step = if target == 0.0 { step * 2.0 } else { step };
        current + (target - current).clamp(-step, step)
    };
    let mut c = Controls {
        pitch: ramp(controls.0.pitch, key_pitch),
        roll: ramp(controls.0.roll, key_roll),
        gas: held(&[KeyCode::Space, KeyCode::KeyK]),
        brake: held(&[KeyCode::ShiftLeft, KeyCode::ShiftRight, KeyCode::KeyJ]),
        fire: held(&[KeyCode::KeyF, KeyCode::Enter]),
        switch_weapon: held(&[KeyCode::KeyQ]),
    };

    for pad in &gamepads {
        let stick_y = pad.get(GamepadAxis::LeftStickY).unwrap_or(0.0);
        let stick_x = pad.get(GamepadAxis::LeftStickX).unwrap_or(0.0);
        if stick_y.abs() > 0.1 {
            // Stick back (negative y) pulls the nose up.
            c.pitch = if settings.invert_pitch { stick_y } else { -stick_y };
        }
        if stick_x.abs() > 0.1 {
            c.roll = stick_x;
        }
        c.gas |= pad.pressed(GamepadButton::RightTrigger2) || pad.pressed(GamepadButton::South);
        c.brake |= pad.pressed(GamepadButton::LeftTrigger2) || pad.pressed(GamepadButton::East);
        c.fire |= pad.pressed(GamepadButton::RightTrigger);
        c.switch_weapon |= pad.pressed(GamepadButton::North);
    }
    controls.0 = c.sanitised();
}
