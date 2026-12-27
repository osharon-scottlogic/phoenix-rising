class_name Tuning
extends RefCounted
## Ship handling numbers. All of them are first guesses, to be tuned in play.
## The defaults are the Hornet, the baseline ship (SHIPS.md section 4). Each
## ship's data file overrides the hull numbers (ShipDef); the rest are shared.

# --- Hull (set per ship by its data file) ---

## Top speed, m/s. Also caps falls (terminal speed).
var max_speed: float = 110.0
## Top reverse speed on engine 1, m/s. Engine 2 cannot reverse.
var max_reverse: float = 25.0
## Engine 1 (lift, thrusts along the ship's up axis): full acceleration, m/s².
## Must beat G to hover.
var lift_thrust: float = 24.0
## Engine 1 works from a standstill up to this speed, m/s.
var lift_top_speed: float = 30.0
## Engine 2 (forward, thrusts along the nose): full acceleration, m/s².
var forward_thrust: float = 24.0
## Engine 2 works from this speed up to max_speed, m/s.
var forward_min_speed: float = 25.0
## True if both engines can run at once (only the Phoenix): no change-over
## gap, and on engine 2 engine 1 keeps lifting.
var both_engines: bool = false
## Seconds with no thrust while changing from one engine to the other.
var engine_switch_time: float = 0.5
## How fast the autopilot can swing the hull toward the attitude it wants,
## rad/s.
var turn_rate: float = 2.5
## How fast the crosshair moves at full stick, rad/s.
var aim_rate: float = 1.6
## Hull toughness: damage is divided by this (Hornet 1).
var health: float = 1.0
## Fuel carried at start, litres.
var fuel_capacity: float = 100.0
## Litres per second at full thrust. Burn is proportional to thrust.
var fuel_burn: float = 1.6
## Collision sphere radius, metres.
var hull_radius: float = 3.0
## Overall length of the hull, metres. The sonar reaches 10 lengths.
var length: float = 12.0

# --- Shared by every ship ---

## Crosshair pitch limit, radians (85°).
var aim_pitch_limit: float = deg_to_rad(85.0)
## How hard the autopilot corrects the velocity toward the crosshair, 1/s.
var autopilot_gain: float = 1.2
## The chosen speed stays within this many m/s of the actual speed, so
## holding gas against a wall doesn't wind it up.
var speed_lead: float = 15.0
## On engine 1 with gravity, the hull tilts at most this far from upright.
var lift_max_tilt: float = deg_to_rad(60.0)
## On engine 2 alone, the nose stays within this angle of the motion, so a
## single-engine ship holds its height with its nose a little raised.
var nose_off_path_max: float = deg_to_rad(35.0)
## Deceleration from air brakes on engine 2, m/s². Costs no fuel.
var air_brake: float = 8.0
## Braking on engine 2 above this fraction of top speed flips the ship.
var flip_speed_fraction: float = 0.6
## Large swings (a flip and the flip back) turn this many times faster.
var flip_rate_factor: float = 1.6
## Fraction of top speed where navigation starts to get jittery.
var jitter_start: float = 0.85
## Random rotation rate at top speed, rad/s.
var jitter_rate: float = 0.6
## Seconds before drift can be used again.
var drift_cooldown: float = 1.5
## Impacts slower than this (m/s into the surface) do no damage.
var safe_impact_speed: float = 5.0
## Health lost per m/s of impact above the safe speed (health is 0..1).
var impact_damage_per_mps: float = 0.012
## Water entry uses the impact rule scaled by this.
var water_impact_multiplier: float = 0.15
## Exponential drag underwater, 1/s.
var water_drag: float = 0.8
## Health per second underwater at acidity 1.
var acid_damage_per_second: float = 0.08
## Below this normal speed a contact stops instead of bouncing.
var rest_speed: float = 3.0
## Fraction of the impact speed that bounces back.
var restitution: float = 0.8
## Exponential slow-down while touching the ground, 1/s.
var ground_friction: float = 0.6

## The hull numbers a ship data file may set (SHIPS.md section 9).
const HULL_KEYS: Array[String] = ["max_speed", "max_reverse", "lift_thrust", "lift_top_speed",
	"forward_thrust", "forward_min_speed", "both_engines", "engine_switch_time", "turn_rate",
	"aim_rate", "health", "fuel_capacity", "fuel_burn", "hull_radius"]


## The strongest engine's full acceleration, m/s².
func max_thrust() -> float:
	return maxf(lift_thrust, forward_thrust)
