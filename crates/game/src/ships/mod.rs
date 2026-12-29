//! Procedural low-poly ship models, one per entry in `assets/ships`.
//!
//! Stand-in until each ship gets its own `.glb` (`SHIPS.md` section 8). The
//! meshes follow the same conventions: 1 unit = 1 m, +Y up, nose along -Z,
//! origin near the centre of mass, flat-shaded, one mesh per material slot,
//! turrets as separate nodes.

pub mod carrier;
pub mod corvette;
pub mod fighter;
pub mod frigate;
pub mod interceptor;
pub mod kit;

use bevy::asset::RenderAssetUsages;
use bevy::mesh::PrimitiveTopology;
use bevy::prelude::*;

pub use kit::{Build, Soup, TurretMount};

/// Build the model for a ship id (the file name in `assets/ships`).
pub fn build(id: &str) -> Option<Build> {
    let b = match id {
        "catamaran" => interceptor::catamaran(),
        "vector-y" => interceptor::vector_y(),
        "ghost-dart" => interceptor::ghost_dart(),
        "dragonfly" => interceptor::dragonfly(),
        "apex-strider" => interceptor::apex_strider(),
        "vanguard" => fighter::vanguard(),
        "scimitar" => fighter::scimitar(),
        "chariot" => fighter::chariot(),
        "raptor-strike" => fighter::raptor_strike(),
        "broadsword" => fighter::broadsword(),
        "sentinel" => corvette::sentinel(),
        "split-wing" => corvette::split_wing(),
        "stryker" => corvette::stryker(),
        "prowler" => corvette::prowler(),
        "quadstar" => corvette::quadstar(),
        "gunhawk" => frigate::gunhawk(),
        "retribution" => frigate::retribution(),
        "typhoon" => frigate::typhoon(),
        "twin-boom" => frigate::twin_boom(),
        "duskwing" => frigate::duskwing(),
        "catamaran-deck" => carrier::catamaran_deck(),
        "gateway" => carrier::gateway(),
        "ringhold" => carrier::ringhold(),
        "talon-claw" => carrier::talon_claw(),
        "aft-bay" => carrier::aft_bay(),
        _ => return None,
    };
    Some(b)
}

/// The turret that sits on every `turret_*` node, built pointing forward
/// (-Z) on a base facing +Y, `scale` 1 for a 1 m dome.
pub fn turret(scale: f32) -> (Soup, Soup) {
    let mut body = Soup::default();
    let mut barrels = Soup::default();
    let k = scale;
    body.loft(
        &[
            (Vec3::new(0.0, 0.0, -0.55 * k), 0.0, 0.0),
            (Vec3::new(0.0, 0.25 * k, -0.45 * k), 0.4 * k, 0.3 * k),
            (Vec3::new(0.0, 0.3 * k, 0.2 * k), 0.5 * k, 0.32 * k),
            (Vec3::new(0.0, 0.2 * k, 0.55 * k), 0.4 * k, 0.22 * k),
        ],
        6,
    );
    body.cylinder(Vec3::new(0.0, 0.1 * k, 0.0), 0.5 * k, 0.5 * k, 8);
    for s in [-1.0, 1.0] {
        let tip = Vec3::new(s * 0.18 * k, 0.32 * k, -1.6 * k);
        barrels
            .loft(&[(tip, 0.05 * k, 0.05 * k), (tip + Vec3::Z * 1.3 * k, 0.07 * k, 0.07 * k)], 5);
    }
    (body, barrels)
}

/// A soup as a flat-shaded Bevy mesh.
pub fn mesh(soup: &Soup) -> Mesh {
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, soup.positions());
    mesh.compute_flat_normals();
    mesh
}

#[cfg(test)]
mod tests;

/// Size of the turrets on a ship: a 1 m dome on a 20 m corvette, growing
/// with length up to 4 m.
pub fn turret_scale(b: &Build) -> f32 {
    let (lo, hi) = b
        .slots()
        .into_iter()
        .flat_map(|s| s.0.iter().flatten().copied())
        .fold((f32::MAX, f32::MIN), |(lo, hi), q| (lo.min(q.z), hi.max(q.z)));
    ((hi - lo) * 0.05).clamp(0.5, 4.0)
}
