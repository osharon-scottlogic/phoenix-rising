//! Ship visuals, interpolated between the last two fixed ticks so high-refresh
//! displays don't stutter.

use bevy::prelude::*;
use phoenix_protocol::ShipId;

use crate::net::Net;
use crate::origin::{WorldOrigin, WorldPos};
use crate::ship_model::dragonfly;
use crate::toon::{self, palette};

#[derive(Component)]
pub struct ShipVisual(pub ShipId);

/// Marks the local player's ship.
#[derive(Component)]
pub struct LocalShip;

#[derive(Component)]
struct Exhaust;

#[derive(Resource)]
struct ShipAssets {
    /// One mesh and material per slot of the ship model.
    parts: Vec<(Handle<Mesh>, Handle<StandardMaterial>)>,
    exhausts: Vec<Vec3>,
    flame: Handle<Mesh>,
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
    let model = dragonfly();
    // Flat colours with banded light painted on from above and to the left,
    // in the ship's own frame (it moves with the ship, like cel shading).
    let light = Vec3::new(-0.45, 0.85, -0.3).normalize();
    let mut part = |mesh: Mesh, colour: Color| {
        (meshes.add(toon::bake_bands(mesh, light)), materials.add(toon::flat(colour)))
    };
    let parts = vec![
        part(model.hull, palette::HULL),
        // The `paint` slot. Per-player tint comes later (SHIPS.md section 8).
        part(model.paint, palette::LILAC),
        part(model.cockpit, palette::CANOPY),
        part(model.glow, palette::FLAME),
    ];
    let (flame, flame_mat) =
        part(Cone::new(0.16, 1.4).mesh().resolution(6).build(), palette::FLAME);
    commands.insert_resource(ShipAssets { parts, exhausts: model.exhausts, flame, flame_mat });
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
            for (mesh, material) in &assets.parts {
                p.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(material.clone())));
            }
            for &at in &assets.exhausts {
                p.spawn((
                    Exhaust,
                    Mesh3d(assets.flame.clone()),
                    MeshMaterial3d(assets.flame_mat.clone()),
                    // Cone points +Y; aim it out of the tail (+Z), its base
                    // on the nozzle.
                    Transform::from_translation(at + Vec3::Z * 0.7)
                        .with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
                    Visibility::Hidden,
                ));
            }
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
