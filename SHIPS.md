# Phoenix Rising: Ships

Status: agreed design. The 25-ship roster is in code (section 10). Companion to `ARCHITECTURE.md` and `GAME_MECHANICS.md`. Numbers are starting proportions and will be tuned in play.

## 1. Principles

- **Ships are data, not code.** Each ship is one data file: hull stats, seats, weapon mounts, collision shapes and model path. Adding a ship means adding a file.
- **No built-in abilities.** Ships differ only by hull stats and what they can carry. Cloak, tractor beam and the rest are weapons (see `GAME_MECHANICS.md` section 7).
- **The server decides everything.** All rules here run in `sim` / `flight-model`. The server never loads a `.glb` model.

## 2. Roster

Five classes, five designs each: 25 ships. The designs come from Oded's sketch sheets (one sheet per class). Every ship's numbers are in its data file, `assets/ships/<id>.json`; the table in section 4 is a summary.

| Class | Seats | Gear it can carry | Designs (menu order) |
|---|---|---|---|
| **Interceptor** | Pilot | No battery, no slug cannon | Catamaran, Vector-Y, Ghost Dart, Dragonfly, Apex Strider |
| **Fighter** | Pilot | Battery **or** slug cannon (picked at spawn) | Vanguard, Scimitar, Chariot, Raptor Strike, Broadsword |
| **Corvette** | Pilot + top gunner | Battery and slug cannon | Sentinel, Split-Wing, Stryker, Prowler, Quadstar |
| **Frigate** | Pilot + 3 gunners (top, bottom, back) | Battery and slug cannon | Gunhawk, Retribution, Typhoon, Twin-Boom, Duskwing |
| **Carrier** | Pilot + 5 gunners (two on top, left, right, bottom) | Battery and slug cannon. Interceptors, fighters and corvettes can land on it | Catamaran Deck, Gateway, Ringhold, Talon Claw, Aft-Bay |

- **Slug cannon** is the Cannon from the weapons table. **Battery** is a piece of gear with real mass, required for laser, tractor beam and cloak. A ship without a battery cannot use those.
- **Vanguard is the baseline** every other ship is tuned against (it takes the Hornet's old role). It is also the default pick.
- Design names that echoed other works or real aircraft were given original names: the Starfury-inspired corvette is the **Quadstar**, the Apache-inspired frigate the **Gunhawk**, the B-2-inspired bomber the **Duskwing**, and the Babylon-station carrier the **Ringhold**.
- **Pilot rank.** Each ship names the lowest rank that may fly it. Every ship is `cadet` for now; campaigns will raise them.

## 3. Choosing a ship

- The menu lists the whole roster, grouped by class. The player picks before starting and may pick again on restart.
- **Later:** campaigns will unlock ships by rank and cost, and track player scores. Not in scope now.

## 4. Hull stats and mass

Each ship type has:

- **Mass** (empty, tonnes) and **max cargo** (tonnes of fuel, ammo and gear it can carry)
- **Top speed** forward and reverse (m/s)
- **Max acceleration** (gas) and **brake**, m/s², with no cargo
- **Pitch and roll rate**, degrees per second at full stick, with no cargo
- **Shield**: hit points (section 6 of `GAME_MECHANICS.md`)
- **Fuel** capacity and burn rate, **ammo** capacity
- **Cost** in credits, for campaigns
- Length and a collision radius

**Cargo slows a ship.** Fuel (0.8 kg per litre), ammo (2 kg per round) and gear add mass on top of the hull. Acceleration, braking and turn rates are scaled by `mass / (mass + cargo)`; **top speed stays fixed** per hull. Today the cargo is the full fuel tank and full ammo at spawn; gear joins it with weapons. Every ship can still beat gravity with a full load.

### Starting numbers

| Ship | Class | Length m | Mass t | Max cargo t | Top speed m/s | Max accel m/s² | Pitch / roll °/s | Shield | Cost |
|---|---|---|---|---|---|---|---|---|---|
| Catamaran | Interceptor | 7.9 | 6.5 | 1.5 | 135 | 29 | 125 / 230 | 60 | 950 |
| Vector-Y | Interceptor | 7.5 | 5.5 | 1.5 | 145 | 31 | 135 / 270 | 45 | 1,000 |
| Ghost Dart | Interceptor | 7.3 | 5 | 1.5 | 155 | 30 | 125 / 240 | 40 | 1,200 |
| Dragonfly | Interceptor | 7.8 | 4.5 | 1.5 | 125 | 32 | 150 / 290 | 45 | 850 |
| Apex Strider | Interceptor | 8.3 | 6 | 1.5 | 150 | 33 | 130 / 250 | 50 | 1,100 |
| Vanguard | Fighter | 11.7 | 12 | 4 | 110 | 24 | 103 / 200 | 100 | 1,500 |
| Scimitar | Fighter | 10.7 | 11 | 4 | 115 | 25 | 110 / 210 | 85 | 1,600 |
| Chariot | Fighter | 12.1 | 14 | 4 | 120 | 28 | 85 / 170 | 95 | 1,700 |
| Raptor Strike | Fighter | 11.6 | 13 | 4 | 105 | 23 | 100 / 190 | 110 | 1,750 |
| Broadsword | Fighter | 11.2 | 16 | 4 | 95 | 21 | 85 / 160 | 150 | 1,900 |
| Sentinel | Corvette | 19.9 | 34 | 10 | 95 | 19 | 72 / 140 | 230 | 4,200 |
| Split-Wing | Corvette | 19.1 | 28 | 10 | 105 | 21 | 82 / 160 | 190 | 4,300 |
| Stryker | Corvette | 18.5 | 31 | 10 | 100 | 20 | 78 / 150 | 210 | 4,600 |
| Prowler | Corvette | 18.3 | 27 | 10 | 110 | 21 | 80 / 155 | 170 | 4,800 |
| Quadstar | Corvette | 19.5 | 29 | 10 | 100 | 23 | 85 / 165 | 190 | 4,500 |
| Gunhawk | Frigate | 40.1 | 85 | 30 | 80 | 16 | 55 / 105 | 420 | 11,000 |
| Retribution | Frigate | 43.3 | 78 | 30 | 88 | 17 | 52 / 100 | 380 | 11,500 |
| Typhoon | Frigate | 39.2 | 100 | 30 | 72 | 14.5 | 45 / 85 | 520 | 12,500 |
| Twin-Boom | Frigate | 39.7 | 92 | 30 | 78 | 15 | 50 / 95 | 440 | 12,000 |
| Duskwing | Frigate | 36.5 | 75 | 30 | 90 | 16.5 | 50 / 100 | 350 | 13,500 |
| Catamaran Deck | Carrier | 146.8 | 620 | 200 | 55 | 12.5 | 26 / 50 | 1000 | 45,000 |
| Gateway | Carrier | 145.2 | 680 | 200 | 50 | 12 | 24 / 45 | 1200 | 48,000 |
| Ringhold | Carrier | 149.6 | 650 | 200 | 52 | 12.5 | 24 / 48 | 1100 | 47,000 |
| Talon Claw | Carrier | 141.9 | 560 | 200 | 60 | 13 | 28 / 55 | 900 | 50,000 |
| Aft-Bay | Carrier | 150.4 | 600 | 200 | 56 | 12.5 | 26 / 50 | 1050 | 46,000 |

Within a class the designs trade off against each other: the stealth designs (Ghost Dart, Prowler, Duskwing) are fastest and thinnest-skinned, the armoured ones (Broadsword, Typhoon, Gateway) slowest and toughest.

### Ramming

Collision damage to a ship scales with the **other** ship's mass. A carrier flattens an interceptor and barely notices.

## 5. Seats and turrets

Extends `GAME_MECHANICS.md` section 3.

- **Turret arcs**
  - Top: the full upper hemisphere.
  - Bottom: the mirror of top, below the ship.
  - Back: a cone of about 120° behind the ship.
  - A turret cannot fire through its own hull. Crew cannot damage their own ship.
- **Turret weapons** are listed per turret in the ship's data file. The default is bullets, plus laser if the ship carries a battery.
- **Shared stores.** All seats share the ship's ammo and battery. (Answers the "turret limits" open question in `GAME_MECHANICS.md`.)
- **Empty seats.** Unmanned turrets are idle. Bots may fill them later in single-player.
- **Switching seats.** A player can move to a free seat on the same ship with a key, after a delay of about 2 s.
- **Empty pilot seat.** The ship receives neutral controls: it coasts and, with gravity, falls.

## 6. Destruction and kill credit

- When a crewed ship is destroyed, **everyone aboard dies**.
- The killer gets **one kill per person** aboard. Big ships are high-value targets.
- Each crew member respawns separately, with a free pick of ship.

## 7. Carrier landing

- **Interceptors, fighters and corvettes** can land on a carrier. Each carrier's data file gives the largest class it takes and how many ships can dock at once.
- The landing surface is the model's `deck` node: an open flight deck (Catamaran Deck), an enclosed hangar behind a bow door (Gateway, Ringhold), a docking channel between the arms (Talon Claw), or a stern bay entered from behind (Aft-Bay).
- A ship that touches the deck at low speed **relative to the carrier** docks and rides with it. Touching down too fast is a normal collision.
- While docked, the ship **refuels, rearms and repairs over a few seconds** (not instantly), drawing from the carrier's own large stores.
- Pressing **gas** launches the ship.
- **Any ship may land on any carrier**, including an enemy's. In free-for-all modes there are no teams to restrict it.

## 8. Look and assets

### Style

- **Low-poly, flat-shaded, with emissive accents** (engines, cockpit, muzzles). Cheap to render in the browser, consistent for a solo developer, readable at speed.

### Sources

- Today every ship is a **procedural low-poly model built in code** (`crates/game/src/ships/`), one function per design, from a small modelling kit (lofted hulls, slabs, ducts). Each has the player-colour `paint` slot and an empty extension port on the belly where carried gear will attach.
- A ship can later be replaced by an **original `.glb` made in Blender**, keeping the same node names.
- Only CC0 assets or our own work go in the repo.

### Approximate lengths

| Interceptor | Fighter | Corvette | Frigate | Carrier |
|---|---|---|---|---|
| 8 m | 12 m | 20 m | 40 m | 150 m |

Every carrier's deck fits a landing corvette with margin. The chase camera pulls back in proportion to length.

Length also sets **sonar range**: 10 lengths (`GAME_MECHANICS.md` section 11), from about 75 m for an interceptor to 1.5 km for a carrier.

### `.glb` conventions

- One `.glb` per ship.
- 1 unit = 1 m. **+Y up**, nose along **−Z** (Bevy forward). Origin at the centre of mass.
- **Named empty nodes** for attachment points: `turret_top`, `turret_bottom`, `turret_back` (carriers: `turret_top_front`, `turret_top_back`, `turret_left`, `turret_right`, `turret_bottom`), `muzzle_*`, `engine_*`, `port`, `deck`.
- **Turrets are separate child nodes** so they can rotate.
- A **`paint` material slot** is tinted per player so players are distinguishable in free-for-all. Crewed ships take the pilot's colour.
- **Budgets:** at most 1.5k triangles for an interceptor, 2.5k fighter, 4k corvette, 6k frigate and 10k carrier (checked by tests). A `.glb` replacement may use one texture, at most 1024 px, as KTX2.

### Collision

- **Collision shapes live in the ship's data file**, as a few simple capsules and boxes, not in the model. The headless server never loads `.glb` files, keeping the "no rendering on the server" rule.

## 9. Ship data file

One JSON file per ship in `assets/ships/`, bundled into the build like scenarios and parsed into `protocol::ShipSpec`. The file name is the ship's id. Units: metres, tonnes, seconds, degrees, litres.

```json
{
  "name": "Stryker",
  "class": "corvette",
  "description": "Modular swept corvette with a spinal slug cannon and a raised heavy turret.",
  "pilot_rank": "cadet",
  "cost": 4600,
  "length": 18.5,
  "hull_radius": 5.0,
  "mass": 31.0,
  "max_cargo": 10,
  "max_speed": 100,
  "max_reverse": 22,
  "max_acceleration": 20,
  "brake": 25.0,
  "pitch_rate": 78,
  "roll_rate": 150,
  "shield": 210,
  "fuel_capacity": 150,
  "fuel_burn": 2.2,
  "ammo_capacity": 750,
  "gear": "both",
  "seats": [
    { "kind": "pilot" },
    { "kind": "gunner", "node": "turret_top", "arc": "upper_hemisphere" }
  ],
  "can_land_on_carrier": true
}
```

Carriers add `"carrier": { "largest_lander": "corvette", "docking_slots": 4 }`. `gear` is `none`, `battery_or_slug_cannon` or `both`; turret `arc` is `upper_hemisphere`, `lower_hemisphere`, `left_hemisphere`, `right_hemisphere` or `rear_cone`. Collision is a single sphere (`hull_radius`) for now; the capsules and boxes of section 8 come with ship-to-ship collisions.

## 10. Build order

1. **Roster**: all 25 ships flyable from the menu with their own handling, shield and model (done).
2. With weapons: battery and slug cannon as gear with mass.
3. With multi-crew (`GAME_MECHANICS.md` build step 4): gunner seats and turrets for corvettes, then frigates.
4. Carriers: landing, docking, resupply.

## 11. Open questions

- Carrier turret arcs: the side turrets are given half-spheres; check in play.
- Carrier store sizes, resupply rates, and whether docked ships can be shot.
- A fighter's battery-or-slug choice: picked only at spawn, or swappable while docked on a carrier?
- Whether frigates or carriers can respawn players in future team modes.
- Collision for long or wide ships: a single sphere is crude for a 150 m carrier.
