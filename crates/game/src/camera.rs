//! Chase camera behind the local ship, with ink outlines and underwater fog.

use bevy::math::DVec3;
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::*;

use phoenix_sim::flight_model::MazeGeometry;

use crate::aircraft::LocalShip;
use crate::net::Net;
use crate::origin::WorldPos;

#[derive(Component)]
pub struct ChaseCamera;

/// The camera has been moved behind the ship for this frame.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct FollowShip;

/// Distances in metres, first guesses.
const BEHIND: f64 = 24.0;
const ABOVE: f64 = 7.0;
const LOOK_AHEAD: f64 = 30.0;
const NEAR: f32 = 0.1;

/// Camera position in the ship's own frame (the ship faces -Z).
const CAMERA_OFFSET: DVec3 = DVec3::new(0.0, ABOVE, BEHIND);

/// Camera rotation in the ship's own frame: looking from `CAMERA_OFFSET` at a
/// point `LOOK_AHEAD` in front of the ship, with the ship's up as up.
fn camera_tilt() -> Quat {
    let look = DVec3::new(0.0, 0.0, -LOOK_AHEAD) - CAMERA_OFFSET;
    Transform::IDENTITY.looking_to(look.as_vec3(), Vec3::Y).rotation
}

pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_camera).add_systems(Update, decay_shake).add_systems(
            PostUpdate,
            follow
                .in_set(FollowShip)
                .after(crate::aircraft::PlaceShips)
                .before(crate::origin::ApplyOrigin),
        );
    }
}

fn spawn_camera(mut commands: Commands, net: Res<Net>) {
    let spawn = DVec3::new(net.scenario.spawn[0], 120.0, net.scenario.spawn[1] + 60.0);
    commands.spawn((
        Projection::Perspective(PerspectiveProjection {
            fov: 70f32.to_radians(),
            near: NEAR,
            far: 6000.0,
            ..default()
        }),
        crate::toon::outlined_camera(NEAR),
        ChaseCamera,
        WorldPos(spawn),
        Transform::default(),
        sky_fog(),
        // The instrument spheres add cameras of their own; the HUD belongs here.
        IsDefaultUiCamera,
    ));
}

/// Above water there is no fog: the flat-colour look has no haze. The
/// component stays so the underwater fog can switch on.
fn sky_fog() -> DistanceFog {
    DistanceFog {
        color: Color::NONE,
        falloff: FogFalloff::Linear { start: 1.0e6, end: 2.0e6 },
        ..default()
    }
}

fn follow(
    net: Res<Net>,
    time: Res<Time>,
    ship: Query<(&WorldPos, &Transform), (With<LocalShip>, Without<ChaseCamera>)>,
    mut cam: Query<(&mut WorldPos, &mut Transform, &mut DistanceFog), With<ChaseCamera>>,
) {
    let Ok((mut pos, mut transform, mut fog)) = cam.single_mut() else { return };
    let Ok((ship_pos, ship_t)) = ship.single() else { return };
    let rot = ship_t.rotation.as_dquat();

    // Rigidly attached to the ship: the same offset and angle from the tail
    // whatever the ship does, so the ship never moves on screen. In a maze,
    // pull in along the boom rather than look out from inside the rock.
    // Bigger ships sit further away, so they fill the same part of the view.
    let boom = rot * CAMERA_OFFSET * (net.local_tuning().length / 12.0).max(0.6);
    let reach =
        MazeGeometry::of(&net.scenario.map).map_or(1.0, |m| clear_boom(&m, ship_pos.0, boom));
    pos.0 = ship_pos.0 + boom * reach;

    // Small shake after impacts.
    let shake = (net.last_impact * 4.0).min(1.0);
    let t = time.elapsed_secs();
    let jitter = Vec3::new((t * 53.0).sin(), (t * 71.0).cos(), 0.0) * shake * 0.4;

    transform.rotation = ship_t.rotation
        * camera_tilt()
        * Quat::from_euler(EulerRot::XYZ, jitter.x * 0.02, jitter.y * 0.02, 0.0);

    // Underwater: murky fog, thinner with more transparent water. In a
    // maze, a dark haze gives long tunnels some depth.
    let water = net.scenario.map.water;
    match water {
        Some(w) if pos.0.y < w.height => {
            let vis = 20.0 + 180.0 * w.transparency as f32;
            fog.color = Color::srgb(0.05, 0.22, 0.3);
            fog.falloff = FogFalloff::Linear { start: 0.0, end: vis };
        }
        _ if net.scenario.map.maze.is_some() => {
            fog.color = Color::srgb(0.02, 0.04, 0.06);
            fog.falloff = FogFalloff::Linear { start: 80.0, end: 520.0 };
        }
        _ => *fog = sky_fog(),
    }
}

/// How much of the camera boom (ship to camera) is clear of rock, 0..1,
/// keeping the camera a little off the surface.
fn clear_boom(maze: &MazeGeometry, ship: DVec3, boom: DVec3) -> f64 {
    const STEP: f64 = 0.5;
    const MARGIN: f64 = 1.5;
    let len = boom.length();
    let steps = (len / STEP).ceil() as usize;
    for i in 1..=steps {
        let t = (i as f64 * STEP).min(len);
        if maze.is_rock(ship + boom * (t / len)) {
            return ((t - STEP - MARGIN) / len).max(0.0);
        }
    }
    1.0
}

/// Decay impact shake over time.
fn decay_shake(mut net: ResMut<Net>, time: Res<Time>) {
    net.last_impact = (net.last_impact - time.delta_secs() * 0.6).max(0.0);
}
