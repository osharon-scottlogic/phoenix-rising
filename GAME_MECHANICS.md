# Phoenix Rising: Game Mechanics

Status: agreed design, implemented in the Bevy version and being carried over unchanged to the Godot version. Companion to `ARCHITECTURE.md`. Numbers (speeds, damage, cooldowns) are deliberately left open and will be tuned in play.

## 1. Principles

- **The server decides everything.** Every rule below runs in the authoritative simulation (`godot/core/` and `godot/sim/`), never only on the client. Anything purely visual is a setting, not a rule.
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

- **Inputs (pilot)**: aim up/down, aim left/right, gas, brake, fire, switch weapon (cycle), number keys (select a weapon directly), pause (single-player only).
- **Crosshair.** A small crosshair sits in the centre of the screen: it is where the ship is heading. Up/down/left/right move the crosshair (aim pitch is limited to ±85°), not the ship. The chase camera looks along the crosshair, so it stays centred while the ship swings round to follow it. The aim is part of the ship's state on the server.
- **No manual roll.** The pilot never tilts or rolls the ship. An **autopilot** in the flight model works out, every tick, the thrust needed to fly toward the crosshair at the chosen speed (and to hold the ship up against gravity), then turns the ship, at its own turn rate, so its engine points that way. The ship banks into turns by itself.
- **Real momentum.** Motion comes from thrust: the ship accelerates in the direction its active engine pushes, so a fast ship turns wide and can slide while it swings round. The autopilot steers that motion back onto the crosshair.
- **Speed is kept.** Gas raises the chosen speed toward the crosshair, brake lowers it, and releasing both keeps it. With neither held the autopilot still holds the speed and the height.
- **Gravity is real**, scaled by the map's gravity value. The autopilot always fights it, so hovering and level flight burn fuel. No lift or stall model.
- **Fuel.** Engines burn fuel in proportion to the thrust they give, so hovering and climbing cost more than coasting in zero gravity. An empty tank means no thrust, so the ship falls under gravity.
- **Weight.** Carried fuel and ammo add weight, which reduces manoeuvrability.
- **Speed limit.** Each ship has a top speed (`SHIPS.md` section 4). Approaching it, navigation becomes jittery and less accurate (applied by the server). The client may also blur the view, with blur strength as a setting.
- **Map edge**: wall (first build).

### Engines

Every ship has two engines:

| Engine | Pushes | Works between |
|---|---|---|
| **Engine 1, lift** | Down out of the belly, like a helicopter: thrust along the ship's up axis | Standstill and its own top speed (the **lift top speed**) |
| **Engine 2, forward** | Out of the tail, like an aeroplane: thrust along the nose | Its **minimum speed** and the ship's top speed |

- **Taking off.** A ship at a standstill flies on engine 1. To move forward it tilts so part of the lift points the way it wants to go, so it rises first and then leans forward, as a helicopter does.
- **Switching up.** When the pilot asks for more than the lift top speed and the ship is moving at least at engine 2's minimum speed, it changes to engine 2: the nose swings round to point along the thrust. On engine 2 a single-engine ship holds its height by raising the nose a little.
- **Switching down.** When the chosen speed drops below engine 2's minimum speed, the ship changes back to engine 1.
- **Change-over gap.** Ships that run one engine at a time take a moment (about 0.5 s) to change over, with no thrust, so they sag a little. The **Phoenix** is the only ship that can run both engines at once: it has no gap, and on engine 2 it keeps engine 1 lifting, so it doesn't need to raise its nose and is the best ship in gravity.
- **Reverse.** Engine 1 can back the ship up slowly (to its top reverse speed). Engine 2 cannot push backwards.
- **Braking on engine 2.** A gentle brake slows the ship with air brakes until it is slow enough to change back to engine 1. Braking **hard at high speed** (above 60% of top speed) **flips** the ship end over end, in under a second, so engine 2 faces the other way and brakes at full thrust. Once the ship is slower than the lift top speed it flips back and changes to engine 1. Gas during a flip cancels it. The camera and crosshair stay pointed where the ship is travelling during the flip.
- **HUD.** The speed readout marks the switch speed and a label shows what the engines are doing: **LIFT**, **FWD**, **BOTH** (Phoenix), **SWITCH** (changing over) or **FLIP**.

## 5. Drift

- Holding **gas and brake together** drifts: the engines cut out, the ship keeps its trajectory, and the crosshair can swing freely.
- Drift lasts **as long as both are held**. Gravity keeps acting, which limits how long it is useful.
- On release, the autopilot steers the motion back toward the crosshair at the ship's normal rate.
- A **cooldown** follows each drift. Speed is kept.

## 6. Damage and health

- A single **health bar** (shown as shield) takes every kind of damage: weapons, collisions, acid. It can be repaired with repair kits.
- **Collisions** (terrain, walls, other ships): damage depends on the speed into the surface (speed times angle), from a small scratch to a total loss. What survives bounces back (velocity reflected off the surface), and the autopilot then steers the ship back toward the crosshair, so the pilot keeps control.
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
- Enemies are **bots** that send the same per-seat controls as players. The same bots drive the headless server test (`ARCHITECTURE.md` section 14).

## 11. Instruments

Two spheres sit in the bottom corners of the screen. Both use the same frame: level with the horizon and turned with the ship's heading, so into the screen is where the ship is heading and up is always up. A tick marks north.

- **Thrust sphere (left)**: a small model of the ship in its current pitch and roll; each engine's thrust as its own arrow (lift and forward), their total as an arrow split into its x (right), y (up) and z (forward) parts, with gravity drawn for comparison; and a **red glow on the side the ship was hit from**, fading over about 1.5 s. The server reports the direction of every hit.
- **Sonar sphere (right)**: a 3D view around the ship, which sits at the centre. It shows other ships, projectiles (once weapons exist), and echoes from the ground, map walls, ceiling and water surface. Neighbouring echoes are joined into a wire mesh so surfaces read as surfaces.
  - **Range**: 10 times the ship's length (Hornet: 12 m, so 120 m). Bigger ships see further.
  - **Line of sight**: sonar cannot see through anything solid. A ship behind a ridge or a wall is not shown, and nothing beyond the first surface echoes. Water is shown but does not block.
  - The rule lives in `godot/core/sonar.gd`, like every other rule, and the server applies it. Today the client runs it on the snapshots it already has; when cloak arrives, the server stops sending hidden ships, so sonar cannot reveal them either.

## 12. Build order

1. **Walking skeleton**: one pilot-seat ship over generated terrain with gravity, fuel, drift, speed limit with jitter, collision damage and bounce, water, walled edge. Goal: reach a target.
2. Bullets, ammo, health, then **kills mode** in multiplayer with respawn and kill credit.
3. Bots for single-player.
4. Further weapons, pickups, weight, multi-crew ships and other scenarios, one at a time.

## 13. Open questions

- **Drift on gravity 0 maps** has nothing limiting it, so it becomes permanent free flight there. Accept, or cap its duration?
- **Crosshair aim and weapons**: the ship now steers toward the crosshair (section 4). Once weapons exist, decide whether guns fire along the nose or along the crosshair.
- **Numbers**: speeds, engine thresholds, acceleration, turn rate, fuel burn, damage multipliers, drift cooldown, battery drain and recharge.
- **Starting loadout** per scenario, and how pickups respawn.
- **Turret limits**: how far each turret can rotate, and whether gunners share the ship's ammo.
- **Other edge behaviours** (wrap, lose thrust): exact rules.
- **Sonar range** of 10 ship lengths is under 1.5 s of flight at top speed for a Hornet. Tune once there is combat.
