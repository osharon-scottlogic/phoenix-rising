class_name PilotInput
extends RefCounted
## Turns keyboard and gamepad into a Controls value once per fixed tick
## (ARCHITECTURE.md section 11). Keys go through Godot input actions so they
## can be rebound; the defaults match the Bevy version.

## Keyboard axes ramp toward their target at this rate per second.
const KEY_AXIS_RATE: float = 5.0
const DEADZONE: float = 0.1

## Action name -> default keys and joypad buttons.
const KEYS: Dictionary = {
	"nose_down": [KEY_W, KEY_UP],
	"nose_up": [KEY_S, KEY_DOWN],
	"roll_left": [KEY_A, KEY_LEFT],
	"roll_right": [KEY_D, KEY_RIGHT],
	"gas": [KEY_SPACE, KEY_K],
	"brake": [KEY_SHIFT, KEY_J],
	"fire": [KEY_F, KEY_ENTER],
	"switch_weapon": [KEY_Q],
	"pause": [KEY_P],
	"release": [KEY_ESCAPE],
	"restart": [KEY_R],
}
const PAD_BUTTONS: Dictionary = {
	"gas": [JOY_BUTTON_A],
	"brake": [JOY_BUTTON_B],
	"fire": [JOY_BUTTON_RIGHT_SHOULDER],
	"switch_weapon": [JOY_BUTTON_Y],
	"pause": [JOY_BUTTON_START],
}
const PAD_TRIGGERS: Dictionary = {
	"gas": JOY_AXIS_TRIGGER_RIGHT,
	"brake": JOY_AXIS_TRIGGER_LEFT,
}

var invert_pitch: bool = false
## False after Escape or focus loss: controls snap to neutral.
var captured: bool = true
var _current: Controls = Controls.new()


## Register the default actions once. Safe to call again.
static func register_actions() -> void:
	for action: String in KEYS:
		if InputMap.has_action(action):
			continue
		InputMap.add_action(action, 0.2)
		for key: int in KEYS[action]:
			var ev := InputEventKey.new()
			ev.physical_keycode = key as Key
			InputMap.action_add_event(action, ev)
		for button: int in PAD_BUTTONS.get(action, []):
			var jb := InputEventJoypadButton.new()
			jb.button_index = button as JoyButton
			InputMap.action_add_event(action, jb)
		if PAD_TRIGGERS.has(action):
			var ja := InputEventJoypadMotion.new()
			ja.axis = PAD_TRIGGERS[action] as JoyAxis
			ja.axis_value = 1.0
			InputMap.action_add_event(action, ja)


## Read this tick's controls. `dt` is the fixed tick length.
func read(dt: float) -> Controls:
	if not captured:
		_current = Controls.neutral()
		return _current
	var key_pitch := _axis("nose_down", "nose_up")
	if invert_pitch:
		key_pitch = -key_pitch
	var key_roll := _axis("roll_left", "roll_right")
	var c := Controls.new()
	c.pitch = _ramp(_current.pitch, key_pitch, dt)
	c.roll = _ramp(_current.roll, key_roll, dt)
	c.gas = Input.is_action_pressed("gas")
	c.brake = Input.is_action_pressed("brake")
	c.fire = Input.is_action_pressed("fire")
	c.switch_weapon = Input.is_action_pressed("switch_weapon")
	for pad in Input.get_connected_joypads():
		var stick_y := Input.get_joy_axis(pad, JOY_AXIS_LEFT_Y)
		var stick_x := Input.get_joy_axis(pad, JOY_AXIS_LEFT_X)
		# Stick back (positive y) pulls the nose up.
		if absf(stick_y) > DEADZONE:
			c.pitch = -stick_y if invert_pitch else stick_y
		if absf(stick_x) > DEADZONE:
			c.roll = stick_x
	_current = c.sanitised()
	return _current


func release() -> void:
	captured = false
	_current = Controls.neutral()


static func _axis(neg: String, pos: String) -> float:
	return (1.0 if Input.is_action_pressed(pos) else 0.0) - (1.0 if Input.is_action_pressed(neg) else 0.0)


static func _ramp(current: float, target: float, dt: float) -> float:
	var step := KEY_AXIS_RATE * dt
	if target == 0.0:
		step *= 2.0
	return current + clampf(target - current, -step, step)
