//! The tunnel-maze scenario is sound: the grid fills the map, the spawn and
//! the target sit in open tunnel, a path joins them, and sonar cannot see
//! through the rock.

use std::collections::{HashSet, VecDeque};

use glam::DVec3;
use phoenix_flight_model::MazeGeometry;
use phoenix_protocol::{ClientMsg, PROTOCOL_VERSION};
use phoenix_sim::{SCENARIOS, Server, scenario, sonar::Surface};

fn joined() -> Server {
    let mut server = Server::new(scenario("hollow-core").expect("bundled"), 1);
    let c = server.connect();
    server.handle(c, ClientMsg::Hello { protocol: PROTOCOL_VERSION, name: "p".into(), ship: None });
    server
}

#[test]
fn every_bundled_scenario_loads_with_a_name_and_description() {
    for (id, _) in SCENARIOS {
        let s = scenario(id).unwrap();
        assert!(!s.name.is_empty() && !s.description.is_empty(), "{id}");
    }
}

#[test]
fn grid_fills_the_map_with_rows_of_equal_length() {
    let s = scenario("hollow-core").unwrap();
    let maze = s.map.maze.as_ref().expect("a maze");
    let [w, h, d] = maze.dims();
    for layer in &maze.layers {
        assert_eq!(layer.len(), d);
        assert!(layer.iter().all(|row| row.len() == w));
    }
    let cells = [w, h, d].map(|n| n as f64 * maze.cell_size);
    assert_eq!(cells, s.map.size);
}

#[test]
fn spawn_and_target_are_in_open_tunnel_and_joined_by_a_path() {
    let server = joined();
    let w = &server.world;
    let geo = MazeGeometry::of(&w.scenario.map).unwrap();
    let spawn = w.ships[&1].state.position;
    let r = w.tuning.hull_radius;
    assert!(geo.sphere_contact(spawn, r).is_none(), "spawn {spawn} touches rock");
    assert!(geo.sphere_contact(w.target, r).is_none(), "target {} touches rock", w.target);

    // Breadth-first search over open cells, faces only.
    let start = geo.cell(spawn);
    let goal = geo.cell(w.target);
    let mut seen = HashSet::from([start]);
    let mut queue = VecDeque::from([start]);
    while let Some(c) = queue.pop_front() {
        for d in [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]] {
            let n = [c[0] + d[0], c[1] + d[1], c[2] + d[2]];
            if geo.maze.open(n[0], n[1], n[2]) && seen.insert(n) {
                queue.push_back(n);
            }
        }
    }
    assert!(seen.contains(&goal), "no tunnel leads from the spawn to the target");
}

#[test]
fn coasting_from_the_spawn_stays_in_the_tunnel() {
    let mut server = joined();
    for _ in 0..(5 * phoenix_sim::TICK_HZ) {
        server.tick();
    }
    let ship = &server.world.ships[&1].state;
    assert!(!ship.destroyed);
    let geo = MazeGeometry::of(&server.world.scenario.map).unwrap();
    assert!(!geo.is_rock(ship.position), "{}", ship.position);
}

#[test]
fn sonar_does_not_see_through_rock() {
    let server = joined();
    let w = &server.world;
    let spawn = w.ships[&1].state.position;
    let scan = w.sonar(1).unwrap();
    // The spawn tunnel is 40 m across: walls echo well inside sonar range.
    let near_wall = scan
        .echoes
        .iter()
        .filter(|e| e.surface == Surface::Wall)
        .map(|e| e.position.distance(spawn))
        .fold(f64::MAX, f64::min);
    assert!(near_wall < 30.0, "nearest wall echo {near_wall} m away");
    let geo = MazeGeometry::of(&w.scenario.map).unwrap();
    // Two cells east of the spawn, and the parallel tunnel two cells south
    // of that, with a block of rock between them.
    let here = spawn + DVec3::new(80.0, 0.0, 0.0);
    let behind = here + DVec3::new(0.0, 0.0, 80.0);
    assert!(!geo.is_rock(here) && !geo.is_rock(behind));
    assert!(geo.is_rock(here + DVec3::new(0.0, 0.0, 40.0)));
    let ground = phoenix_sim::TerrainGround(&w.terrain);
    assert!(!phoenix_sim::sonar::line_of_sight(&w.scenario.map, &ground, here, behind));
}
