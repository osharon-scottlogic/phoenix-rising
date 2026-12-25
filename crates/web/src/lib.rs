//! WASM entry point. The TypeScript shell calls [`start`] once, then talks to
//! the game only through [`send_command`] (JSON in) and the listener given to
//! [`on_event`] (JSON out). No per-frame data crosses this boundary.
//!
//! This is the only crate allowed to depend on wasm-bindgen / web-sys / js-sys.

use std::cell::RefCell;

use phoenix_game::bevy::prelude::*;
use phoenix_game::bridge::{Bridge, Command, Settings};
use wasm_bindgen::prelude::*;

thread_local! {
    static BRIDGE: RefCell<Option<Bridge>> = const { RefCell::new(None) };
    static LISTENER: RefCell<Option<js_sys::Function>> = const { RefCell::new(None) };
}

/// Protocol version this build speaks, for the shell's "about" text.
#[wasm_bindgen]
pub fn protocol_version() -> u32 {
    phoenix_protocol::PROTOCOL_VERSION
}

/// Register the function that receives game events as JSON strings.
#[wasm_bindgen]
pub fn on_event(listener: js_sys::Function) {
    LISTENER.with(|l| *l.borrow_mut() = Some(listener));
}

/// Start the game in the canvas matching `canvas_selector`. `settings_json`
/// is the shell's stored settings (missing fields fall back to defaults).
#[wasm_bindgen]
pub fn start(canvas_selector: String, settings_json: String) -> Result<(), JsValue> {
    if BRIDGE.with(|b| b.borrow().is_some()) {
        return Err(JsValue::from_str("already started"));
    }
    let settings: Settings = serde_json::from_str(&settings_json).unwrap_or_default();
    let bridge = Bridge::default();
    BRIDGE.with(|b| *b.borrow_mut() = Some(bridge.clone()));
    let mut app = phoenix_game::build_app(Some(canvas_selector), bridge, settings);
    app.add_systems(Last, forward_events);
    app.run();
    Ok(())
}

/// Send a command such as `{"type":"start_flight"}`.
#[wasm_bindgen]
pub fn send_command(json: &str) -> Result<(), JsValue> {
    let command: Command =
        serde_json::from_str(json).map_err(|e| JsValue::from_str(&format!("bad command: {e}")))?;
    BRIDGE.with(|b| match b.borrow().as_ref() {
        Some(bridge) => {
            bridge.push_command(command);
            Ok(())
        }
        None => Err(JsValue::from_str("game not started")),
    })
}

fn forward_events(bridge: Res<Bridge>) {
    let events = bridge.take_events();
    if events.is_empty() {
        return;
    }
    LISTENER.with(|l| {
        let Some(listener) = l.borrow().clone() else { return };
        for event in events {
            let json = serde_json::to_string(&event).expect("events serialise");
            if let Err(e) = listener.call1(&JsValue::NULL, &JsValue::from_str(&json)) {
                web_sys::console::error_2(&"event listener threw".into(), &e);
            }
        }
    });
}
