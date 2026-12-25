//! Drawing a map's maze: rock faces wherever an open cell meets rock, tiled
//! in a two-tone checker so motion reads in a long tunnel, with glowing seams
//! along every face edge. Collisions live in `flight-model`; this is looks.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use phoenix_sim::flight_model::MazeGeometry;

use crate::origin::WorldPos;
use crate::terrain::ScenarioEntity;

/// Tiles per face side, for the checker.
const TILES: usize = 2;
/// Seams sit this far off the rock, towards the open cell, so they never
/// fight with the face for depth.
const SEAM_OFFSET: f32 = 0.05;

/// The six faces of a cell: the direction out of the open cell into the rock,
/// and two in-plane axes whose cross product points back into the open cell,
/// so faces wind counter-clockwise seen from inside the tunnel.
const FACES: [([i64; 3], Vec3, Vec3); 6] = [
    ([1, 0, 0], Vec3::Z, Vec3::Y),
    ([-1, 0, 0], Vec3::Y, Vec3::Z),
    ([0, 1, 0], Vec3::X, Vec3::Z),
    ([0, -1, 0], Vec3::Z, Vec3::X),
    ([0, 0, 1], Vec3::Y, Vec3::X),
    ([0, 0, -1], Vec3::X, Vec3::Y),
];

pub fn spawn_maze(
    commands: &mut Commands,
    maze: &MazeGeometry,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let (rock, seams) = maze_meshes(maze);
    commands.spawn((
        ScenarioEntity,
        Mesh3d(meshes.add(rock)),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::WHITE,
            perceptual_roughness: 0.85,
            metallic: 0.15,
            ..default()
        })),
        WorldPos(maze.origin),
        Transform::default(),
        Visibility::default(),
    ));
    commands.spawn((
        ScenarioEntity,
        Mesh3d(meshes.add(seams)),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.25, 0.95, 0.85),
            unlit: true,
            ..default()
        })),
        WorldPos(maze.origin),
        Transform::default(),
        Visibility::default(),
    ));
    // Underground: no sun. A cool key light from above and a warm fill from
    // below keep floors, walls and ceilings apart.
    commands.spawn((
        ScenarioEntity,
        DirectionalLight { illuminance: 3_500.0, shadow_maps_enabled: false, ..default() },
        Transform::from_rotation(Quat::from_euler(EulerRot::YXZ, 0.4, -1.1, 0.0)),
    ));
    commands.spawn((
        ScenarioEntity,
        DirectionalLight {
            color: Color::srgb(1.0, 0.7, 0.45),
            illuminance: 1_200.0,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_rotation(Quat::from_euler(EulerRot::YXZ, 2.5, 1.2, 0.0)),
    ));
    commands.insert_resource(GlobalAmbientLight {
        color: Color::srgb(0.55, 0.65, 0.8),
        brightness: 400.0,
        ..default()
    });
}

/// The rock faces (triangles) and their seams (lines), in metres from the
/// maze origin.
fn maze_meshes(maze: &MazeGeometry) -> (Mesh, Mesh) {
    let s = maze.maze.cell_size as f32;
    let [w, h, d] = maze.maze.dims().map(|n| n as i64);
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut colors = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    let mut seams = Vec::new();
    for y in 0..h {
        for z in 0..d {
            for x in 0..w {
                if !maze.maze.open(x, y, z) {
                    continue;
                }
                let base = Vec3::new(x as f32, y as f32, z as f32) * s;
                for (dir, u, v) in FACES {
                    if maze.maze.open(x + dir[0], y + dir[1], z + dir[2]) {
                        continue;
                    }
                    let out = Vec3::new(dir[0] as f32, dir[1] as f32, dir[2] as f32);
                    // The face lies on the cell's side towards `dir`; its
                    // corner is where u and v both start.
                    let centre = base + Vec3::splat(s / 2.0) + out * (s / 2.0);
                    let corner = centre - (u + v) * (s / 2.0);
                    let normal = -out; // facing into the open cell
                    let tile = s / TILES as f32;
                    for i in 0..TILES {
                        for j in 0..TILES {
                            let p0 = corner + u * (i as f32 * tile) + v * (j as f32 * tile);
                            let first = positions.len() as u32;
                            for p in [p0, p0 + u * tile, p0 + u * tile + v * tile, p0 + v * tile] {
                                positions.push(p.to_array());
                                normals.push(normal.to_array());
                                colors.push(face_colour(dir, y, (i + j) % 2 == 0));
                            }
                            indices.extend_from_slice(&[
                                first,
                                first + 1,
                                first + 2,
                                first,
                                first + 2,
                                first + 3,
                            ]);
                        }
                    }
                    let lift = normal * SEAM_OFFSET;
                    let c = [corner, corner + u * s, corner + u * s + v * s, corner + v * s];
                    for k in 0..4 {
                        seams.push((c[k] + lift).to_array());
                        seams.push((c[(k + 1) % 4] + lift).to_array());
                    }
                }
            }
        }
    }
    let rock = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(indices));
    let seam_normals = vec![[0.0, 1.0, 0.0]; seams.len()];
    let seams = Mesh::new(PrimitiveTopology::LineList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, seams)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, seam_normals);
    (rock, seams)
}

/// Floors rust-brown, ceilings slate, walls blue-grey; each layer up is a
/// little warmer so the levels of the mine are told apart.
fn face_colour(dir: [i64; 3], layer: i64, light: bool) -> [f32; 4] {
    let c: [f32; 3] = match dir {
        [0, -1, 0] => [0.45, 0.30, 0.22],
        [0, 1, 0] => [0.30, 0.32, 0.36],
        _ => [0.38, 0.42, 0.48],
    };
    let warm = layer as f32 * 0.04;
    let shade = if light { 1.0 } else { 0.78 };
    let lin = |v: f32| (v * shade).clamp(0.0, 1.0).powf(2.2);
    [lin(c[0] + warm), lin(c[1]), lin(c[2] - warm * 0.5), 1.0]
}
