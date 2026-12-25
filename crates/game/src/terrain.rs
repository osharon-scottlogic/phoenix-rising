//! Terrain, water, walls, target and lighting.
//!
//! Chunks are generated a few per frame (time-sliced) while the app is in
//! `Loading`, from the same `terrain-gen` the server collides against. A map
//! with a maze draws its tunnels instead (see [`crate::maze`]). Everything
//! here belongs to the loaded scenario and is rebuilt when it changes.

use bevy::asset::RenderAssetUsages;
use bevy::math::DVec3;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use phoenix_protocol::Goal;
use phoenix_sim::flight_model::MazeGeometry;
use phoenix_terrain_gen::{Chunk, Terrain};

use crate::bridge::{Bridge, ShellEvent};
use crate::net::{Net, SwapScenario};
use crate::origin::WorldPos;
use crate::state::{AppState, LoadScenario, RestartFlight};

/// Cells per chunk side. With 8 m cells a chunk is 256 m across.
const CHUNK_CELLS: u32 = 32;
/// Chunks generated per frame while loading.
const CHUNKS_PER_FRAME: usize = 6;
/// Extra ring of chunks drawn outside the walls, for the view.
const OUTSIDE_RING: i32 = 1;

#[derive(Resource)]
struct ChunkQueue {
    terrain: Terrain,
    pending: Vec<(i32, i32)>,
    total: usize,
    material: Handle<StandardMaterial>,
    water_level: f64,
    /// Start flying once built, instead of returning to the menu.
    then_fly: bool,
}

/// Belongs to the loaded scenario: despawned when another one loads.
#[derive(Component)]
pub struct ScenarioEntity;

#[derive(Component)]
pub struct TerrainChunk;

#[derive(Component)]
pub struct WaterSurface;

#[derive(Component)]
pub struct TargetMarker;

pub struct TerrainPlugin;

impl Plugin for TerrainPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_world)
            // Chained so a fresh chunk queue is in place before it is built.
            .add_systems(
                Update,
                (rebuild_world, build_chunks.run_if(in_state(AppState::Loading)))
                    .chain()
                    .after(SwapScenario),
            )
            .add_systems(Update, pulse_target);
    }
}

fn setup_world(
    mut commands: Commands,
    net: Res<Net>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    build_world(&mut commands, &net, &mut meshes, &mut materials, false);
}

/// Tear down the old scenario's world and build the new one's.
fn rebuild_world(
    mut commands: Commands,
    mut load: MessageReader<LoadScenario>,
    net: Res<Net>,
    old: Query<Entity, With<ScenarioEntity>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Some(msg) = load.read().last() else { return };
    for entity in &old {
        commands.entity(entity).despawn();
    }
    build_world(&mut commands, &net, &mut meshes, &mut materials, msg.then_fly);
}

fn build_world(
    commands: &mut Commands,
    net: &Net,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    then_fly: bool,
) {
    let map = &net.scenario.map;
    let terrain = Terrain::new(map.terrain);
    let chunk_size = map.terrain.cell_size * CHUNK_CELLS as f64;
    let reach_x = (map.size[0] / 2.0 / chunk_size).ceil() as i32 + OUTSIDE_RING;
    let reach_z = (map.size[2] / 2.0 / chunk_size).ceil() as i32 + OUTSIDE_RING;
    let mut pending: Vec<(i32, i32)> = Vec::new();
    // Inside a maze the ground is never seen: the tunnels have floors.
    if map.maze.is_none() {
        for cz in -reach_z..reach_z {
            for cx in -reach_x..reach_x {
                pending.push((cx, cz));
            }
        }
    }
    // Generate from the spawn outwards so the first view fills in first.
    let spawn = DVec3::new(net.scenario.spawn[0], 0.0, net.scenario.spawn[1]);
    pending.sort_by(|a, b| {
        let d = |c: &(i32, i32)| {
            let centre =
                DVec3::new((c.0 as f64 + 0.5) * chunk_size, 0.0, (c.1 as f64 + 0.5) * chunk_size);
            centre.distance_squared(spawn)
        };
        d(b).total_cmp(&d(a)) // popped from the back: nearest first
    });
    let water_level = map.water.map(|w| w.height).unwrap_or(f64::MIN);
    commands.insert_resource(ChunkQueue {
        terrain,
        total: pending.len(),
        pending,
        material: materials.add(StandardMaterial {
            base_color: Color::WHITE,
            perceptual_roughness: 0.95,
            ..default()
        }),
        water_level,
        then_fly,
    });

    if let Some(maze) = MazeGeometry::of(map) {
        crate::maze::spawn_maze(commands, &maze, meshes, materials);
    } else {
        // Sun and sky light.
        commands.spawn((
            ScenarioEntity,
            DirectionalLight { illuminance: 12_000.0, shadow_maps_enabled: false, ..default() },
            Transform::from_rotation(Quat::from_euler(EulerRot::YXZ, 0.6, -0.9, 0.0)),
        ));
        commands.insert_resource(GlobalAmbientLight {
            color: Color::srgb(0.75, 0.85, 1.0),
            brightness: 900.0,
            ..default()
        });
    }

    // Water: one big translucent sheet.
    if let Some(w) = map.water {
        let extent = (map.size[0].max(map.size[2]) + 2.0 * OUTSIDE_RING as f64 * chunk_size) as f32;
        commands.spawn((
            ScenarioEntity,
            WaterSurface,
            Mesh3d(meshes.add(Plane3d::default().mesh().size(extent, extent))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::srgba(0.1, 0.35, 0.5, 1.0 - 0.6 * w.transparency as f32),
                perceptual_roughness: 0.15,
                metallic: 0.1,
                alpha_mode: AlphaMode::Blend,
                cull_mode: None,
                ..default()
            })),
            WorldPos(DVec3::new(0.0, w.height, 0.0)),
            Transform::default(),
        ));
    }

    // Walls: a thin see-through net on the map edge, over a faint tint so
    // the wall still reads as a surface between the lines.
    let wall_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(1.0, 0.35, 0.2, 0.06),
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        unlit: true,
        ..default()
    });
    let net_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(1.0, 0.55, 0.3, 0.45),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let (sx, sy, sz) = (map.size[0], map.size[1], map.size[2]);
    let walls = [
        (
            DVec3::new(sx / 2.0, sy / 2.0, 0.0),
            Vec2::new(sz as f32, sy as f32),
            Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
        ),
        (
            DVec3::new(-sx / 2.0, sy / 2.0, 0.0),
            Vec2::new(sz as f32, sy as f32),
            Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
        ),
        (DVec3::new(0.0, sy / 2.0, sz / 2.0), Vec2::new(sx as f32, sy as f32), Quat::IDENTITY),
        (DVec3::new(0.0, sy / 2.0, -sz / 2.0), Vec2::new(sx as f32, sy as f32), Quat::IDENTITY),
    ];
    // A maze's own rock walls sit on the map edge; no net is needed there.
    let walls = if map.maze.is_some() { &walls[..0] } else { &walls[..] };
    for &(pos, size, rot) in walls {
        commands
            .spawn((
                ScenarioEntity,
                Mesh3d(meshes.add(Rectangle::new(size.x, size.y))),
                MeshMaterial3d(wall_mat.clone()),
                WorldPos(pos),
                Transform::from_rotation(rot),
                Visibility::default(),
            ))
            .with_child((
                Mesh3d(meshes.add(grid_lines(size, WALL_NET_SPACING))),
                MeshMaterial3d(net_mat.clone()),
                Transform::default(),
            ));
    }

    // Target: a glowing sphere with a beacon reaching to the sky.
    let Goal::ReachTarget { radius, .. } = net.scenario.goal;
    let glow = materials.add(StandardMaterial {
        base_color: Color::srgba(1.0, 0.85, 0.2, 0.55),
        emissive: LinearRgba::rgb(6.0, 4.0, 0.6),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let beacon_h = (map.size[1] - net.target.y).max(10.0) as f32;
    let mut target = commands.spawn((
        ScenarioEntity,
        TargetMarker,
        Mesh3d(meshes.add(Sphere::new(radius as f32))),
        MeshMaterial3d(glow.clone()),
        WorldPos(net.target),
        Transform::default(),
        Visibility::default(),
    ));
    if map.maze.is_none() {
        // The beacon reaches to the sky; in a maze it would cut through rock.
        target.with_child((
            Mesh3d(meshes.add(Cylinder::new(1.5, beacon_h))),
            MeshMaterial3d(glow),
            Transform::from_xyz(0.0, beacon_h / 2.0, 0.0),
        ));
    }
}

fn build_chunks(
    mut commands: Commands,
    mut queue: ResMut<ChunkQueue>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut next: ResMut<NextState<AppState>>,
    mut restart: MessageWriter<RestartFlight>,
    bridge: Res<Bridge>,
) {
    for _ in 0..CHUNKS_PER_FRAME {
        let Some((cx, cz)) = queue.pending.pop() else { break };
        let chunk = queue.terrain.chunk(cx, cz, CHUNK_CELLS);
        let mesh = chunk_mesh(&queue.terrain, &chunk, queue.water_level);
        commands.spawn((
            ScenarioEntity,
            TerrainChunk,
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(queue.material.clone()),
            WorldPos(DVec3::new(chunk.origin[0], 0.0, chunk.origin[1])),
            Transform::default(),
        ));
    }
    let done = queue.total - queue.pending.len();
    let fraction = if queue.total == 0 { 1.0 } else { done as f32 / queue.total as f32 };
    bridge.emit(ShellEvent::LoadingProgress { fraction });
    if queue.pending.is_empty() {
        if queue.then_fly {
            restart.write(RestartFlight);
            next.set(AppState::Flying);
        } else {
            next.set(AppState::Menu);
        }
    }
}

/// Two triangles per cell, split along the (x+1, z)-(x, z+1) diagonal to
/// match `Terrain::height_at`. Vertices are relative to the chunk origin.
/// Metres between the lines of the net drawn on the map walls.
const WALL_NET_SPACING: f32 = 32.0;

/// A grid of lines covering a `size` rectangle centred on the origin in the
/// XY plane, like `Rectangle`.
fn grid_lines(size: Vec2, spacing: f32) -> Mesh {
    let half = size / 2.0;
    let mut positions = Vec::new();
    let columns = (size.x / spacing).round().max(1.0) as u32;
    for i in 0..=columns {
        let x = -half.x + size.x * i as f32 / columns as f32;
        positions.push([x, -half.y, 0.0]);
        positions.push([x, half.y, 0.0]);
    }
    let rows = (size.y / spacing).round().max(1.0) as u32;
    for i in 0..=rows {
        let y = -half.y + size.y * i as f32 / rows as f32;
        positions.push([-half.x, y, 0.0]);
        positions.push([half.x, y, 0.0]);
    }
    let normals = vec![[0.0, 0.0, 1.0]; positions.len()];
    Mesh::new(PrimitiveTopology::LineList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
}

fn chunk_mesh(terrain: &Terrain, chunk: &Chunk, water_level: f64) -> Mesh {
    let side = chunk.side();
    let s = chunk.cell_size;
    let mut positions = Vec::with_capacity(side * side);
    let mut normals = Vec::with_capacity(side * side);
    let mut colors = Vec::with_capacity(side * side);
    let base_ix = chunk.cx as i64 * chunk.cells as i64;
    let base_iz = chunk.cz as i64 * chunk.cells as i64;
    let amplitude = terrain.params.amplitude;
    for iz in 0..side {
        for ix in 0..side {
            let h = chunk.height(ix, iz);
            positions.push([(ix as f64 * s) as f32, h as f32, (iz as f64 * s) as f32]);
            // Smooth normal from neighbouring samples (may lie in other chunks).
            let gx = base_ix + ix as i64;
            let gz = base_iz + iz as i64;
            let dx = terrain.sample(gx + 1, gz) - terrain.sample(gx - 1, gz);
            let dz = terrain.sample(gx, gz + 1) - terrain.sample(gx, gz - 1);
            let n = Vec3::new(-dx as f32, (2.0 * s) as f32, -dz as f32).normalize();
            normals.push(n.to_array());
            colors.push(ground_colour(h, n.y, water_level, amplitude));
        }
    }
    let mut indices = Vec::with_capacity(chunk.cells as usize * chunk.cells as usize * 6);
    let side_u = side as u32;
    for iz in 0..chunk.cells {
        for ix in 0..chunk.cells {
            let a = iz * side_u + ix;
            let b = a + 1;
            let c = a + side_u;
            let d = c + 1;
            // Counter-clockwise seen from above (+Y).
            indices.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(indices))
}

fn ground_colour(h: f64, up: f32, water: f64, amplitude: f64) -> [f32; 4] {
    let rel = (h / amplitude) as f32;
    let c = if h < water + 3.0 {
        [0.76, 0.70, 0.50] // sand / lake bed
    } else if up < 0.75 {
        [0.42, 0.38, 0.34] // steep rock
    } else if rel > 0.72 {
        [0.92, 0.94, 0.97] // snow
    } else if rel > 0.45 {
        [0.36, 0.42, 0.26] // high grass
    } else {
        [0.28, 0.50, 0.22] // meadow
    };
    // Linear colour for the vertex attribute.
    let lin = |v: f32| v.powf(2.2);
    [lin(c[0]), lin(c[1]), lin(c[2]), 1.0]
}

fn pulse_target(time: Res<Time>, mut q: Query<&mut Transform, With<TargetMarker>>) {
    let s = 1.0 + 0.06 * (time.elapsed_secs() * 3.0).sin();
    for mut t in &mut q {
        t.scale = Vec3::splat(s);
    }
}
