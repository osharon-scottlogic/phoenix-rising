class_name Settings
extends RefCounted
## Player settings, stored in user://settings.cfg (ARCHITECTURE.md section 8).

const PATH: String = "user://settings.cfg"

enum Quality { LOW, MEDIUM, HIGH, ULTRA }

var quality: int = Quality.MEDIUM
var invert_pitch: bool = false
## Strength of the speed blur near top speed, 0..1 (GAME_MECHANICS.md 4).
var speed_blur: float = 0.5
var fullscreen: bool = false
var display_name: String = "pilot"
## The ship type picked in the main menu (data/ships/<ship>.json).
var ship: String = "pixie"
## Last rendezvous address used on the Join screen.
var rendezvous_url: String = ""


static func load_or_default() -> Settings:
	var s := Settings.new()
	var cfg := ConfigFile.new()
	if cfg.load(PATH) == OK:
		s.quality = clampi(int(cfg.get_value("graphics", "quality", s.quality)), 0, 3)
		s.speed_blur = clampf(float(cfg.get_value("graphics", "speed_blur", s.speed_blur)), 0.0, 1.0)
		s.fullscreen = cfg.get_value("graphics", "fullscreen", s.fullscreen) == true
		s.invert_pitch = cfg.get_value("controls", "invert_pitch", s.invert_pitch) == true
		s.display_name = str(cfg.get_value("player", "display_name", s.display_name))
		s.ship = str(cfg.get_value("player", "ship", s.ship))
		s.rendezvous_url = str(cfg.get_value("multiplayer", "rendezvous_url", s.rendezvous_url))
	return s


func save() -> void:
	var cfg := ConfigFile.new()
	cfg.set_value("graphics", "quality", quality)
	cfg.set_value("graphics", "speed_blur", speed_blur)
	cfg.set_value("graphics", "fullscreen", fullscreen)
	cfg.set_value("controls", "invert_pitch", invert_pitch)
	cfg.set_value("player", "display_name", display_name)
	cfg.set_value("player", "ship", ship)
	cfg.set_value("multiplayer", "rendezvous_url", rendezvous_url)
	cfg.save(PATH)


static func quality_name(q: int) -> String:
	return ["Low", "Medium", "High", "Ultra"][clampi(q, 0, 3)]
