//! Ship visuals, interpolated between the last two fixed ticks so high-refresh
//! displays don't stutter.

use bevy::prelude::*;
use phoenix_protocol::ShipId;

use crate::net::Net;
use crate::origin::{WorldOrigin, WorldPos};

#[derive(Component)]
pub struct ShipVisual(pub ShipId);

/// Marks the local player's ship.
#[derive(Component)]
pub struct LocalShip;

#[derive(Component)]
struct Exhaust;

#[derive(Resource)]
struct ShipAssets {
    hull: Handle<Mesh>,
    wing: Handle<Mesh>,
    fin: Handle<Mesh>,
    flame: Handle<Mesh>,
    hull_mat: Handle<StandardMaterial>,
    trim_mat: Handle<StandardMaterial>,
    flame_mat: Handle<StandardMaterial>,
}

/// Runs in PostUpdate before the origin is applied.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct PlaceShips;

pub struct AircraftPlugin;

impl Plugin for AircraftPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, load_assets)
            .configure_sets(PostUpdate, PlaceShips.before(crate::origin::ApplyOrigin))
            .add_systems(PostUpdate, (sync_ships, place_ships).chain().in_set(PlaceShips));
    }
}

fn load_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(ShipAssets {
        hull: meshes.add(Capsule3d::new(0.9, 5.0)),
        wing: meshes.add(Cuboid::new(9.0, 0.25, 2.2)),
        fin: meshes.add(Cuboid::new(0.25, 1.8, 1.6)),
        flame: meshes.add(Cone::new(0.6, 2.4)),
        hull_mat: materials.add(StandardMaterial {
            base_color: Color::srgb(0.85, 0.32, 0.12),
            metallic: 0.4,
            perceptual_roughness: 0.4,
            ..default()
        }),
        trim_mat: materials.add(StandardMaterial {
            base_color: Color::srgb(0.95, 0.85, 0.5),
            metallic: 0.6,
            perceptual_roughness: 0.3,
            ..default()
        }),
        flame_mat: materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.7, 0.2),
            emissive: LinearRgba::rgb(8.0, 3.0, 0.5),
            unlit: true,
            ..default()
        }),
    });
}

/// Spawn a visual for every ship the server reports; remove the rest.
fn sync_ships(
    mut commands: Commands,
    net: Res<Net>,
    assets: Res<ShipAssets>,
    existing: Query<(Entity, &ShipVisual)>,
) {
    for (entity, visual) in &existing {
        if !net.tracks.contains_key(&visual.0) {
            commands.entity(entity).despawn();
        }
    }
    let local = net.seat.map(|s| s.ship);
    for id in net.tracks.keys() {
        if existing.iter().any(|(_, v)| v.0 == *id) {
            continue;
        }
        let mut ship = commands.spawn((
            ShipVisual(*id),
            WorldPos::default(),
            Transform::default(),
            Visibility::default(),
        ));
        if Some(*id) == local {
            ship.insert(LocalShip);
        }
        ship.with_children(|p| {
            // The capsule is built along Y; lay it along the nose (-Z).
            p.spawn((
                Mesh3d(assets.hull.clone()),
                MeshMaterial3d(assets.hull_mat.clone()),
                Transform::from_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
            ));
            p.spawn((
                Mesh3d(assets.wing.clone()),
                MeshMaterial3d(assets.trim_mat.clone()),
                Transform::from_xyz(0.0, -0.2, 0.8),
            ));
            p.spawn((
                Mesh3d(assets.fin.clone()),
                MeshMaterial3d(assets.trim_mat.clone()),
                Transform::from_xyz(0.0, 1.0, 2.4),
            ));
            p.spawn((
                Exhaust,
                Mesh3d(assets.flame.clone()),
                MeshMaterial3d(assets.flame_mat.clone()),
                // Cone points +Y; aim it out of the tail (+Z).
                Transform::from_xyz(0.0, 0.0, 4.4)
                    .with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
                Visibility::Hidden,
            ));
        });
    }
}

fn place_ships(
    net: Res<Net>,
    time: Res<Time<Fixed>>,
    mut origin: ResMut<WorldOrigin>,
    controls: Res<crate::input::LocalControls>,
    mut ships: Query<(&ShipVisual, &mut WorldPos, &mut Transform, &mut Visibility, &Children)>,
    mut flames: Query<&mut Visibility, (With<Exhaust>, Without<ShipVisual>)>,
) {
    let alpha = time.overstep_fraction_f64().clamp(0.0, 1.0);
    if let Some(local) = net.local_ship() {
        origin.follow(local.position(alpha));
    }
    let local_id = net.seat.map(|s| s.ship);
    for (visual, mut pos, mut transform, mut vis, children) in &mut ships {
        let Some(track) = net.tracks.get(&visual.0) else { continue };
        pos.0 = track.position(alpha);
        transform.rotation = track.rotation(alpha).as_quat();
        *vis = if track.curr.destroyed { Visibility::Hidden } else { Visibility::Inherited };
        let thrusting = Some(visual.0) == local_id
            && controls.0.gas != controls.0.brake
            && track.curr.fuel > 0.0;
        for child in children.iter() {
            if let Ok(mut flame) = flames.get_mut(child) {
                *flame = if thrusting { Visibility::Inherited } else { Visibility::Hidden };
            }
        }
    }
}
