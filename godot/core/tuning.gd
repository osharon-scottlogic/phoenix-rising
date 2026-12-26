class_name Tuning
extends RefCounted
## Ship handling numbers. All of them are first guesses, to be tuned in play.
## Carried over unchanged from the Bevy version.

## Nose up/down rate at full stick, rad/s.
var pitch_rate: float = 1.8
## Roll rate at full stick, rad/s. Fast, so turns are bank and pull.
var roll_rate: float = 3.5
## Forward acceleration from gas, m/s². Must beat G to hover.
var thrust: float = 24.0
## Deceleration from brake, m/s².
var brake: float = 30.0
## Top speed, m/s. Also caps falls (terminal speed).
var max_speed: float = 110.0
## Top reverse speed, m/s.
var max_reverse: float = 25.0
## Fraction of top speed where navigation starts to get jittery.
var jitter_start: float = 0.85
## Random rotation rate at top speed, rad/s.
var jitter_rate: float = 0.6
## Fuel carried at start, litres.
var fuel_capacity: float = 100.0
## Litres per second while gas or brake is held.
var fuel_burn: float = 1.6
## Seconds before drift can be used again.
var drift_cooldown: float = 1.5
## Seconds over which velocity turns back to the nose after a drift.
var drift_blend: float = 0.4
## Collision sphere radius, metres.
var hull_radius: float = 3.0
## Overall length of the hull, metres. The sonar reaches 10 lengths.
var length: float = 12.0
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
