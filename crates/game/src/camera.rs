//! Chase camera behind the local ship, with underwater fog.

use bevy::math::DVec3;
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::*;

use crate::aircraft::LocalShip;
use crate::net::Net;
use crate::origin::WorldPos;

#[derive(Component)]
pub struct ChaseCamera {
    smoothed_up: Vec3,
}

/// Distances in metres, first guesses.
const BEHIND: f64 = 24.0;
const ABOVE: f64 = 7.0;
const LOOK_AHEAD: f64 = 30.0;

pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_camera).add_systems(Update, decay_shake).add_systems(
            PostUpdate,
            follow.after(crate::aircraft::PlaceShips).before(crate::origin::ApplyOrigin),
        );
    }
}

fn spawn_camera(mut commands: Commands, net: Res<Net>) {
    let spawn = DVec3::new(net.scenario.spawn[0], 120.0, net.scenario.spawn[1] + 60.0);
    commands.spawn((
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            fov: 70f32.to_radians(),
            far: 6000.0,
            ..default()
        }),
        ChaseCamera { smoothed_up: Vec3::Y },
        WorldPos(spawn),
        Transform::default(),
        sky_fog(),
        // The instrument spheres add cameras of their own; the HUD belongs here.
        IsDefaultUiCamera,
    ));
}

fn sky_fog() -> DistanceFog {
    DistanceFog {
        color: Color::srgb(0.62, 0.76, 0.92),
        falloff: FogFalloff::Linear { start: 900.0, end: 2600.0 },
        ..default()
    }
}

fn follow(
    net: Res<Net>,
    time: Res<Time>,
    ship: Query<(&WorldPos, &Transform), (With<LocalShip>, Without<ChaseCamera>)>,
    mut cam: Query<(&mut ChaseCamera, &mut WorldPos, &mut Transform, &mut DistanceFog)>,
) {
    let Ok((mut chase, mut pos, mut transform, mut fog)) = cam.single_mut() else { return };
    let Ok((ship_pos, ship_t)) = ship.single() else { return };
    let ship_pos = ship_pos.0;
    let rot = ship_t.rotation.as_dquat();
    let fwd = rot * DVec3::NEG_Z;
    // Keep the camera above the horizon-ish: blend ship up with world up.
    let dt = time.delta_secs();
    let target_up = (rot * DVec3::Y).as_vec3().lerp(Vec3::Y, 0.6).normalize();
    chase.smoothed_up = chase.smoothed_up.lerp(target_up, (dt * 4.0).min(1.0)).normalize();
    let up = chase.smoothed_up.as_dvec3();

    let desired = ship_pos - fwd * BEHIND + up * ABOVE;
    let k = 1.0 - (-8.0 * dt as f64).exp();
    pos.0 = pos.0.lerp(desired, k);

    // Small shake after impacts.
    let shake = (net.last_impact * 4.0).min(1.0);
    let t = time.elapsed_secs();
    let jitter = Vec3::new((t * 53.0).sin(), (t * 71.0).cos(), 0.0) * shake * 0.4;

    let look_at = (ship_pos + fwd * LOOK_AHEAD - pos.0).as_vec3();
    transform.rotation = Transform::IDENTITY
        .looking_to(look_at.normalize_or(Vec3::NEG_Z), chase.smoothed_up)
        .rotation
        * Quat::from_euler(EulerRot::XYZ, jitter.x * 0.02, jitter.y * 0.02, 0.0);

    // Underwater: murky fog, thinner with more transparent water.
    let water = net.scenario.map.water;
    match water {
        Some(w) if pos.0.y < w.height => {
            let vis = 20.0 + 180.0 * w.transparency as f32;
            fog.color = Color::srgb(0.05, 0.22, 0.3);
            fog.falloff = FogFalloff::Linear { start: 0.0, end: vis };
        }
        _ => *fog = sky_fog(),
    }
}

/// Decay impact shake over time.
fn decay_shake(mut net: ResMut<Net>, time: Res<Time>) {
    net.last_impact = (net.last_impact - time.delta_secs() * 0.6).max(0.0);
}
