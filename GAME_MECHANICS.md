# Phoenix Rising: Game Mechanics

Status: agreed design, no code yet. Companion to `ARCHITECTURE.md`. Numbers (speeds, damage, cooldowns) are deliberately left open and will be tuned in play.

## 1. Principles

- **The server decides everything.** Every rule below runs in the authoritative simulation (`sim` / `flight-model`), never only on the client. Anything purely visual is a setting, not a rule.
- **Maps and scenarios are data, not code.** A scenario is a map plus a goal, described in a data file.
- **One rule, many feels.** The flight model is the same everywhere; map parameters (gravity, water, edges) change how it plays.

## 2. Maps

A map is defined by:

| Parameter | Meaning |
|---|---|
| Size (x, y, z) | Playable volume. Height (y) acts as the ceiling |
| Edge behaviour | Wall, wrap to the opposite side, or lose thrust. **First build: wall** |
| Gravity | 0..1. 0 is pure space, 1 is full gravity |
| Water height | Water surface level (or none) |
| Water acidity | 0..1. Damage per second while submerged |
| Water transparency | 0..1. How far you can see into water; submerged ships are harder to spot |
| Maze (optional) | Solid rock with tunnels cut through it, filling the whole map: a grid of cubic cells, written as layers of text rows (`#` is rock, anything else open). Ships collide with the rock like any wall, and sonar cannot see through it |

Terrain is procedurally generated from a seed (see `terrain-gen`). A map with a maze keeps its terrain only as the floor under the grid and does not draw it.

## 3. Ships and seats

- A ship has one or more **seats**. A player controls a seat, never a ship directly.
- **Pilot seat**: flies the ship and uses the main weapons.
- **Gunner seat** (multi-crew ships only): controls one turret, seen through the turret's own camera. Up/down/left/right aim the turret; gas and brake do nothing.
- The **12-player limit counts people**, not ships.
- Seats exist in the protocol and simulation from the first build, even though the first ship has only a pilot seat. Adding them later would mean reworking the protocol.

## 4. Flight model

- **Inputs (pilot)**: pitch (nose up/down), roll (left/right), gas, brake, fire, switch weapon (cycle), number keys (select a weapon directly), pause (single-player only).
- **No yaw.** Turning is bank and pull. Roll is fast and turns are tight, so it feels arcade rather than sim.
- **Velocity follows the nose.** Turning the nose turns the motion with it, except during drift. **No sideways slide:** apart from drift, the only motion not along the nose is the vertical motion from gravity or a bounce. Disruptor mines (section on weapons, later) are the one planned exception.
- **Speed is kept.** Releasing gas and brake keeps the current speed. Gas accelerates forward; brake decelerates, can bring the ship to a standstill, and can push it into reverse.
- **Gravity is real**, scaled by the map's gravity value. Only gas fights it, so staying in the air on a gravity 1 map means constant thrust. No lift or stall model.
- **Fuel.** Gas and brake burn fuel. Coasting does not. An empty tank means no thrust, so the ship falls under gravity.
- **Weight.** Carried fuel and ammo add weight, which reduces manoeuvrability.
- **Speed limit.** There is a top forward and top reverse speed. Approaching the limit, navigation becomes jittery and less accurate (applied by the server). The client may also blur the view, with blur strength as a setting.
- **Map edge**: wall (first build).

## 5. Drift

- Holding **gas and brake together** drifts: the ship keeps its trajectory while the nose turns freely.
- Drift lasts **as long as both are held**. Gravity keeps acting, which limits how long it is useful.
- On release, velocity **blends back** to the nose direction over a short time (kinder to netcode than snapping).
- A **cooldown** follows each drift. Speed is kept.

## 6. Damage and health

- A single **shield** takes every kind of damage: weapons, collisions, acid. It is measured in **hit points**, set per ship type (`SHIPS.md` section 4), and damage is in points, so a big ship shrugs off a knock that would hurt a small one.
- The shield **does not recharge on its own**. Repair kits (and docking on a carrier) restore it.
- **At zero the ship still flies, but the next hit of any kind destroys it**, however light. Even a crash big enough to take a full shield leaves the ship alive on zero.
- **Collisions** (terrain, walls, other ships): damage depends on the speed into the surface (speed times angle), from a small scratch to a total loss. What survives bounces back with equal force (velocity reflected off the surface). The bounce then follows the nose like any other motion: the reflected velocity becomes forward or reverse speed plus an up or down kick, so the pilot keeps control.
- **Water entry** uses the same rule with a much smaller damage multiplier. Ships can fly underwater, where water adds drag and acidity deals damage per second.

## 7. Weapons and items

Weapons are selected with the number keys or the cycle button and used with fire. **First build: bullets only.** Everything else is backlog.

| Weapon | Behaviour | Limited by |
|---|---|---|
| Bullets | Fast projectiles | Ammo |
| Missiles | Slower, heavier damage. Variants: unguided, heat-seeking, guided | Ammo |
| Cannon | Fast, heavy damage, causes recoil | Ammo |
| Laser | Immediate effect, but must be held on target for longer | Battery |
| Tractor beam | Pulls targets | Battery (shared with laser) |
| Cloak | Hides the ship. You can fire while cloaked; taking damage breaks the cloak | Battery |
| Mines (explosive) | Dropped behind the ship | Ammo |
| Mines (disruptor) | Disrupt a ship's thrust: throw it in a random direction or stop it entirely | Ammo |
| Fuel dump | Releases fuel that can then be exploded | Fuel |
| Repair kit | Restores health. Selected and used like a weapon, so healing means putting guns away | Kits carried |

Rules for all weapons:

- **Projectiles obey the map**: terrain stops them, water slows them, gravity applies.
- **Mines obey gravity**: on a gravity 0 map they stay where dropped; with gravity they fall, becoming bombs.
- The **battery** recharges over time.
- **Cloak and the network**: while a ship is cloaked, the server does not send its position to other players, so a modified client cannot reveal it. Its bullets are still visible and give its position away.

## 8. Pickups

Players collect resources placed on the map: fuel, weapons/ammo, and repair kits.

## 9. Scenarios and goals

Players pick a scenario from the list in the main menu. Bundled scenarios:

- **First flight**: open terrain with an acid lake; reach the golden beacon.
- **Hollow Core**: a zero-gravity tunnel maze: three levels of tunnels joined by vertical shafts, with dead ends; reach the glowing core.

Each scenario sets a map and one goal:

- **Reach a target** on the map. **First playable scenario** (single-player, no bots).
- **Laps** around a course.
- **Last one standing** (no respawn).
- **Most kills in a time limit** (with respawn). First multiplayer scenario.
- Single-player goals such as **destroy a specific enemy** or **survive for a set time**.

Respawn (kills mode): at a random point away from enemies, after about 3 s, with the starting loadout. **Kill credit** goes to the last player who damaged you within about 5 s, including when you then crash or die in acid.

## 10. Single-player and bots

- Single-player runs on the same server code (see `ARCHITECTURE.md` section 10).
- Enemies are **bots** that send the same per-seat controls as players. The same bots drive the headless server test (`ARCHITECTURE.md` section 12).

## 11. Instruments

Two spheres sit in the bottom corners of the screen. Both use the same frame: level with the horizon and turned with the ship's heading, so into the screen is where the ship is heading and up is always up. A tick marks north.

- **Thrust sphere (left)**: a small model of the ship in its current pitch and roll; the engines' thrust as a white arrow, split into its x (right), y (up) and z (forward) parts. The parts are drawn on fixed axes that don't slant with the view: x straight across the screen, y straight up, and z (into the screen) on a shortened diagonal, like an oblique drawing. A faint box joins the parts to the white arrow so the split is clear. Gravity is drawn straight down for comparison; and a **red glow on the side the ship was hit from**, fading over about 1.5 s. The server reports the direction of every hit.
- **Sonar sphere (right)**: a miniature, low-detail render of the area around the ship, which sits at the centre, turned with the ship's heading. The ground is a coarse solid copy of the terrain in the main view's colours, cut off where it leaves the range sphere; water, map walls and the ceiling show as see-through surfaces where they cross it; in a maze, the tunnel faces the sonar reached are drawn solid, with the walls nearest the viewer cut away. Other ships and projectiles (once weapons exist) are markers drawn over it.
  - **Range**: 10 times the ship's length (Vanguard: about 12 m, so about 120 m). Bigger ships see further.
  - **Line of sight**: sonar cannot see through anything solid. A ship behind a ridge or a wall is not shown, and in a maze no tunnel beyond the first surface is drawn. Water is shown but does not block. Open ground is the exception: the miniature shows all of it within range, since the pilot sees it out of the window anyway.
  - The rule lives in `sim` (`sim::sonar`), like every other rule. Today the client runs it on the snapshots it already has; when cloak arrives, the server stops sending hidden ships, so sonar cannot reveal them either.

## 12. Build order

1. **Walking skeleton**: one pilot-seat ship over generated terrain with gravity, fuel, drift, speed limit with jitter, collision damage and bounce, water, walled edge. Goal: reach a target.
2. Bullets, ammo, health, then **kills mode** in multiplayer with respawn and kill credit.
3. Bots for single-player.
4. Further weapons, pickups, weight, multi-crew ships and other scenarios, one at a time.

## 13. Ranks

Every player has a rank, shown on the main menu ("Welcome back, ensign"). Each rank opens
the next kind of mission:

| # | Rank | Flies |
|---|---|---|
| 1 | Cadet | Training |
| 2 | Ensign | Simple interceptor missions |
| 3 | Sub-lieutenant | Wingman (2-ship missions) |
| 4 | Lieutenant | Solo fighter missions |
| 5 | Commander | 2-person corvette |
| 6 | Captain | 4-person frigate or bomber |
| 7 | Commodore | 6-person carrier |
| 8 | Rear admiral | Leading 2+ ships |
| 9 | Admiral | Leading 4+ ships |
| 10 | Grand admiral | Leading 6+ ships |

Everyone starts as a cadet. How a promotion is earned is open (section 14); until the
campaign exists everyone stays a cadet. Ranks and stats are kept in the browser for now
(`ARCHITECTURE.md` section 8).

## 14. Open questions

- **Promotions**: what earns the next rank (for example, a set of missions at the current rank), and whether a rank can be lost.

- **Drift on gravity 0 maps** has nothing limiting it, so it becomes permanent free flight there. Accept, or cap its duration?
- **Semi-auto aim** (the ship steers toward a crosshair): deferred. If it aims better than manual flight, it needs balancing before multiplayer.
- **Numbers**: speeds, acceleration, roll rate, fuel burn, damage multipliers, drift cooldown, battery drain and recharge.
- **Starting loadout** per scenario, and how pickups respawn.
- **Turret limits**: how far each turret can rotate, and whether gunners share the ship's ammo.
- **Other edge behaviours** (wrap, lose thrust): exact rules.
- **Sonar range** of 10 ship lengths is under 1.5 s of flight at top speed for a Vanguard. Tune once there is combat.
