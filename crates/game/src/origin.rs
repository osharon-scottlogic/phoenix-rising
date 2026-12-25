//! Floating origin. Everything in the world has an `f64` [`WorldPos`]; each
//! frame the renderer's `Transform` is set relative to [`WorldOrigin`], which
//! follows the local ship, so `f32` precision never runs out.

use bevy::math::DVec3;
use bevy::prelude::*;

/// World-space position in metres (`f64`).
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct WorldPos(pub DVec3);

/// The world point drawn at (0, 0, 0).
#[derive(Resource, Debug, Clone, Copy, Default)]
pub struct WorldOrigin(pub DVec3);

/// Grid the origin snaps to, so it moves in steps instead of every frame.
const ORIGIN_STEP: f64 = 128.0;

impl WorldOrigin {
    pub fn follow(&mut self, focus: DVec3) {
        let snapped = (focus / ORIGIN_STEP).round() * ORIGIN_STEP;
        if snapped != self.0 {
            self.0 = snapped;
        }
    }

    pub fn to_render(&self, world: DVec3) -> Vec3 {
        (world - self.0).as_vec3()
    }
}

/// Runs before transform propagation; writes render-space translations.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct ApplyOrigin;

pub struct OriginPlugin;

impl Plugin for OriginPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<WorldOrigin>()
            .configure_sets(PostUpdate, ApplyOrigin.before(TransformSystems::Propagate))
            .add_systems(PostUpdate, apply_origin.in_set(ApplyOrigin));
    }
}

fn apply_origin(origin: Res<WorldOrigin>, mut q: Query<(&WorldPos, &mut Transform)>) {
    for (pos, mut t) in &mut q {
        let render = origin.to_render(pos.0);
        if t.translation != render {
            t.translation = render;
        }
    }
}
