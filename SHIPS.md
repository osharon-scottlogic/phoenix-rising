# Phoenix Rising: Ships

Status: agreed design. Section 8 was rewritten for the Godot version's realistic look; the rest is unchanged. Companion to `ARCHITECTURE.md` and `GAME_MECHANICS.md`. Numbers are starting proportions and will be tuned in play.

## 1. Principles

- **Ships are data, not code.** Each ship is one data file: hull stats, seats, weapon mounts, collision shapes and model path. Adding a ship means adding a file.
- **No built-in abilities.** Ships differ only by hull stats and what they can carry. Cloak, tractor beam and the rest are weapons (see `GAME_MECHANICS.md` section 7).
- **The server decides everything.** All rules here run in `godot/core/` and `godot/sim/`. The arena never loads a `.glb` model.

## 2. Roster

| Ship | Class | Seats | Gear it can carry |
|---|---|---|---|
| **Pixie** | Interceptor | Pilot | No battery, no slug cannon |
| **Hornet** | Fighter | Pilot | Battery **or** slug cannon (picked at spawn) |
| **Phoenix** | Corvette | Pilot + top gunner | Battery and slug cannon |
| **Wyvern** | Frigate | Pilot + up to 3 gunners (top, bottom, back) | Battery and slug cannon |
| **Behemoth** | Carrier | Pilot + up to 5 gunners | Battery and slug cannon. Small ships can land on it |

- **Slug cannon** is the Cannon from the weapons table. **Battery** is a piece of gear with real mass, required for laser, tractor beam and cloak. A ship without a battery cannot use those.
- **Hornet is the walking-skeleton ship** and the baseline every other ship is tuned against.

## 3. Choosing a ship

- Scenarios offer **free picks** from the full roster, or from a list the scenario's data file names (`"ships"`), for example to keep ships that don't fit out of narrow tunnels. The player picks a ship in the main menu before flying or joining an arena; the server falls back to the scenario's first ship if the pick isn't allowed. Picking again on respawn comes later.
- Until a ship has its own model, it is drawn with the Pixie model scaled to its length.
- **Later:** campaigns will unlock ships and track player scores. Not in scope now.

## 4. Hull stats and mass

Each ship has a fixed **hull**:

- Empty mass
- Two engines (`GAME_MECHANICS.md` section 4): engine 1 (lift) with its thrust and top speed, engine 2 (forward) with its thrust and minimum speed, and whether both can run at once (only the Phoenix)
- Top speed (forward), and top reverse speed on engine 1
- Turn rate (how fast the autopilot can swing the hull) and aim rate (how fast the crosshair moves)
- Health
- Fuel tank capacity
- Ammo capacity

**Fuel, ammo, battery and slug cannon add mass** on top of the hull. More mass means slower acceleration, slower turning and a harder fight against gravity. **Top speed stays fixed** per hull.

### Starting proportions (Hornet = 1.0)

| | Mass | Top speed | Turn rate | Health | Fuel | Ammo |
|---|---|---|---|---|---|---|
| Pixie | 0.6 | 1.25 | 1.3 | 0.5 | 0.7 | 0.6 |
| Hornet | 1.0 | 1.0 | 1.0 | 1.0 | 1.0 | 1.0 |
| Phoenix | 2 | 0.9 | 0.75 | 2 | 1.5 | 1.5 |
| Wyvern | 4 | 0.75 | 0.5 | 4 | 2.5 | 3 |
| Behemoth | 10 | 0.5 | 0.25 | 10 | 5 | 6 |

**The smaller the ship, the faster it goes.** Starting numbers (m/s, tuned in play):

| | Engine 1 top speed | Engine 2 minimum speed | Top speed | Both engines at once |
|---|---|---|---|---|
| Pixie | 35 | 30 | 140 | No |
| Hornet | 30 | 25 | 110 | No |
| Phoenix | 28 | 22 | 95 | **Yes** |
| Wyvern | 22 | 18 | 75 | No |
| Behemoth | 15 | 12 | 50 | No |

The exact numbers for every hull stat live in the ship's data file.

### Ramming

Collision damage to a ship scales with the **other** ship's mass. A Behemoth flattens a Pixie and barely notices.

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

## 7. Carrier landing (Behemoth)

- **Pixie, Hornet and Phoenix** can land on the Behemoth's deck.
- A ship that touches the deck at low speed **relative to the carrier** docks and rides with it. Touching down too fast is a normal collision.
- While docked, the ship **refuels, rearms and repairs over a few seconds** (not instantly), drawing from the carrier's own large stores.
- Pressing **gas** launches the ship.
- **Any ship may land on any carrier**, including an enemy's. In free-for-all modes there are no teams to restrict it.

## 8. Look and assets

### Style

- **Realistic, in the spirit of Star Citizen**: believable industrial
  spacecraft with panel lines, greebles, worn painted metal, glass canopies
  and glowing engines, lit by the same physically based lighting as the world
  (`ARCHITECTURE.md` section 9).
- **Readable at speed**: each class keeps a distinct silhouette, and engines,
  cockpit and navigation lights are emissive so ships stay visible at range
  and in tunnels.
- Detail comes from normal maps and textures more than from triangles, so
  ships stay cheap when many are on screen.

### Sources

- Each ship is an **original model built by a Python script for Blender**
  (`tools/blender/`), so it can be regenerated and changed by editing code.
  The exported `.glb` and its textures are committed with Git LFS.
- Materials may use **CC0 texture sets** (Poly Haven, ambientCG) as a base,
  baked into each ship's own textures.
- Only CC0 assets or our own work go in the repo.
- The Pixie "Dragonfly" is rebuilt first, keeping its current silhouette and
  proportions.

### Approximate lengths

| Pixie | Hornet | Phoenix | Wyvern | Behemoth |
|---|---|---|---|---|
| 8 m | 12 m | 20 m | 40 m | 150 m |

The Behemoth's deck must fit a landing Phoenix with margin.

Length also sets **sonar range**: 10 lengths (`GAME_MECHANICS.md` section 11), from 80 m for a Pixie to 1.5 km for a Behemoth.

### `.glb` conventions

- One `.glb` per ship.
- 1 unit = 1 m. **+Y up**, nose along **−Z** (Godot forward). Origin at the centre of mass.
- **Named empty nodes** for attachment points: `turret_top`, `turret_bottom`, `turret_back` (and further turret names for the Behemoth), `muzzle_*`, `engine_*`, `deck`.
- **Turrets are separate child nodes** so they can rotate.
- A **`paint` material slot** is tinted per player so players are distinguishable in free-for-all. Crewed ships take the pilot's colour.
- **Engine glow, lights and the canopy** are separate material slots (`glow`, `lights`, `glass`) so the game can drive them (thrust, damage flicker).
- **Budgets:** about 30k triangles (Pixie) up to about 200k (Behemoth), each with two lower-detail LODs for distance. One PBR texture set per ship (base colour, normal, ORM, emissive), 2048 px for small ships and up to 4096 px for the Behemoth. Godot compresses them on import.

### Collision

- **Collision shapes live in the ship's data file**, as a few simple capsules and boxes, not in the model. The arena never loads `.glb` files, keeping the "no rendering on the server" rule.

## 9. Ship data file

One JSON file per ship in `godot/data/ships/`, read by `ScenarioLibrary` and parsed by `core/ship_def.gd`. The flight numbers go into that ship's `Tuning`; anything left out keeps the `Tuning` default.

```json
{
  "name": "Phoenix",
  "class": "Corvette",
  "model": "phoenix",
  "length": 20.0,
  "hull": {
    "hull_radius": 5.0,
    "max_speed": 95.0, "max_reverse": 20.0,
    "lift_thrust": 20.0, "lift_top_speed": 28.0,
    "forward_thrust": 22.0, "forward_min_speed": 22.0,
    "both_engines": true, "engine_switch_time": 0.0,
    "turn_rate": 1.9, "aim_rate": 1.3,
    "health": 2.0, "fuel_capacity": 150.0, "fuel_burn": 2.4
  }
}
```

Planned additions, decided when each feature arrives: mass and gear, pilot weapons, seats and turrets, collision shapes, `can_land_on_carrier`.

## 10. Build order

1. **Walking skeleton**: Hornet only, CC0 placeholder model.
2. With weapons: battery and slug cannon as gear with mass.
3. With multi-crew (`GAME_MECHANICS.md` build step 4): Phoenix, then Wyvern.
4. Pixie (any time after the skeleton; pilot only, cheap to add).
5. Behemoth and carrier landing.

## 11. Open questions

- Exact Behemoth turret positions and arcs (5 gunner seats).
- Carrier store sizes, resupply rates, and whether docked ships can be shot.
- Hornet's battery-or-slug choice: picked only at spawn, or swappable while docked on a carrier?
- Whether the Wyvern or Behemoth can respawn players in future team modes.
