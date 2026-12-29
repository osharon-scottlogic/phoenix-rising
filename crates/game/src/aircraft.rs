//! Ship visuals, interpolated between the last two fixed ticks so high-refresh
//! displays don't stutter.

use bevy::prelude::*;
use phoenix_protocol::{ShipId, ShipType};

use crate::net::Net;
use crate::origin::{WorldOrigin, WorldPos};
use crate::ships;
use crate::toon::{self, palette};

#[derive(Component)]
pub struct ShipVisual(pub ShipId, pub ShipType);

/// Marks the local player's ship.
#[derive(Component)]
pub struct LocalShip;

#[derive(Component)]
struct Exhaust;

/// One ship type's meshes and attachment points.
struct ShipLook {
    /// One mesh and material per slot of the ship model.
    parts: Vec<(Handle<Mesh>, Handle<StandardMaterial>)>,
    /// Nozzle centres and radii.
    engines: Vec<(Vec3, f32)>,
    turrets: Vec<ships::TurretMount>,
    turret_scale: f32,
}

#[derive(Resource)]
struct ShipAssets {
    /// By ship type (roster index).
    looks: Vec<ShipLook>,
    /// Turret body and barrels, 1 m dome, built along -Z on a +Y base.
    turret: Vec<(Handle<Mesh>, Handle<StandardMaterial>)>,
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
    // Flat colours with banded light painted on from above and to the left,
    // in the ship's own frame (it moves with the ship, like cel shading).
    let light = Vec3::new(-0.45, 0.85, -0.3).normalize();
    // One material per slot, shared by every ship.
    let slot_colours = [
        palette::HULL,
        // The `paint` slot. Per-player tint comes later (SHIPS.md section 8).
        palette::LILAC,
        palette::CANOPY,
        palette::FLAME,
        palette::GUNMETAL,
    ];
    let mats: Vec<Handle<StandardMaterial>> =
        slot_colours.iter().map(|&c| materials.add(toon::flat(c))).collect();
    let mut mesh = |soup: &ships::Soup| meshes.add(toon::bake_bands(ships::mesh(soup), light));
    let looks = phoenix_sim::roster()
        .iter()
        .map(|(id, _)| {
            let model = ships::build(id).unwrap_or_else(|| panic!("no model for ship {id}"));
            let parts = model
                .slots()
                .iter()
                .zip(&mats)
                .filter(|(soup, _)| soup.tris() > 0)
                .map(|(soup, mat)| (mesh(soup), mat.clone()))
                .collect();
            ShipLook {
                parts,
                engines: model.engines.clone(),
                turrets: model.turrets.clone(),
                turret_scale: ships::turret_scale(&model),
            }
        })
        .collect();
    let (body, barrels) = ships::turret(1.0);
    let turret = vec![(mesh(&body), mats[0].clone()), (mesh(&barrels), mats[4].clone())];
    let flame = mesh_cone(&mut meshes, light);
    let flame_mat = mats[3].clone();
    commands.insert_resource(ShipAssets { looks, turret, flame, flame_mat });
}

/// Exhaust flame for a 1 m nozzle, 7 m long, pointing +Y.
fn mesh_cone(meshes: &mut Assets<Mesh>, light: Vec3) -> Handle<Mesh> {
    meshes.add(toon::bake_bands(Cone::new(1.0, 7.0).mesh().resolution(6).build(), light))
}

/// Spawn a visual for every ship the server reports; remove the rest, and
/// any whose ship type changed on respawn.
fn sync_ships(
    mut commands: Commands,
    net: Res<Net>,
    assets: Res<ShipAssets>,
    existing: Query<(Entity, &ShipVisual)>,
) {
    for (entity, visual) in &existing {
        let current = net.tracks.get(&visual.0).map(|t| t.curr.ship_type);
        if current != Some(visual.1) {
            commands.entity(entity).despawn();
        }
    }
    let local = net.seat.map(|s| s.ship);
    for (id, track) in &net.tracks {
        let ship_type = track.curr.ship_type;
        if existing.iter().any(|(_, v)| v.0 == *id && v.1 == ship_type) {
            continue;
        }
        let Some(look) = assets.looks.get(ship_type as usize) else { continue };
        let mut ship = commands.spawn((
            ShipVisual(*id, ship_type),
            WorldPos::default(),
            Transform::default(),
            Visibility::default(),
        ));
        if Some(*id) == local {
            ship.insert(LocalShip);
        }
        ship.with_children(|p| {
            for (mesh, material) in &look.parts {
                p.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(material.clone())));
            }
            // Turrets are their own nodes so they can turn later.
            for mount in &look.turrets {
                p.spawn((
                    Name::new(mount.name.clone()),
                    Transform::from_translation(mount.position)
                        .with_rotation(Quat::from_rotation_arc(Vec3::Y, mount.up))
                        .with_scale(Vec3::splat(look.turret_scale)),
                    Visibility::default(),
                ))
                .with_children(|t| {
                    for (mesh, material) in &assets.turret {
                        t.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(material.clone())));
                    }
                });
            }
            for &(at, radius) in &look.engines {
                let len = 7.0 * radius * 0.8;
                p.spawn((
                    Exhaust,
                    Mesh3d(assets.flame.clone()),
                    MeshMaterial3d(assets.flame_mat.clone()),
                    // Cone points +Y; aim it out of the tail (+Z), its base
                    // on the nozzle.
                    Transform::from_translation(at + Vec3::Z * len / 2.0)
                        .with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2))
                        .with_scale(Vec3::splat(radius * 0.8)),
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
