//! Where the target is, drawn over the view.
//!
//! When the target is on screen it gets a red box with its distance above and,
//! if it has health, a health bar below. When it is off screen (or behind) an
//! arrow at the edge of the screen points the way, with the distance beside it.
//! Purely visual: the server decides what the target is and where.

use bevy::math::{DQuat, DVec3};
use bevy::prelude::*;
use phoenix_protocol::Goal;

use crate::camera::ChaseCamera;
use crate::instruments::Hud;
use crate::net::Net;
use crate::origin::WorldPos;

const RED: Color = Color::srgb(1.0, 0.15, 0.1);
/// Smallest box drawn around the target, in logical pixels.
const MIN_BOX: f32 = 28.0;
/// How far the edge arrow sits from the screen edge.
const EDGE_MARGIN: f32 = 36.0;
const ARROW: f32 = 26.0;
const LABEL_W: f32 = 90.0;
const LABEL_H: f32 = 22.0;
const BAR_H: f32 = 6.0;

/// What the HUD needs to know about the current target.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Objective {
    pub position: DVec3,
    /// Size of the target, for the box around it.
    pub radius: f64,
    /// Health as a fraction 0..1, when the target can be damaged.
    pub health: Option<f64>,
}

impl Objective {
    /// The scenario's target, as the client knows it.
    pub fn of(net: &Net) -> Objective {
        match net.scenario.goal {
            Goal::ReachTarget { radius, .. } => {
                Objective { position: net.target, radius, health: None }
            }
        }
    }
}

#[derive(Component)]
struct TargetBox;

#[derive(Component)]
struct TargetBoxLabel;

#[derive(Component)]
struct TargetHealth;

#[derive(Component)]
struct TargetHealthFill;

#[derive(Component)]
struct EdgeArrow;

#[derive(Component)]
struct EdgeLabel;

pub struct TargetHudPlugin;

impl Plugin for TargetHudPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Seen>().add_systems(Startup, spawn).add_systems(
            PostUpdate,
            (look, (draw_box, draw_edge_arrow))
                .chain()
                .after(crate::camera::FollowShip)
                .before(bevy::ui::UiSystems::Prepare),
        );
    }
}

fn label_text() -> impl Bundle {
    (
        Text::new(""),
        TextFont::from_font_size(16.0),
        TextColor(RED),
        TextLayout::justify(Justify::Center),
        // Keeps red text readable over bright terrain and sky.
        TextShadow { offset: Vec2::splat(1.5), color: Color::srgba(0.0, 0.0, 0.0, 0.8) },
    )
}

fn hidden_abs() -> Node {
    Node { position_type: PositionType::Absolute, ..default() }
}

fn spawn(mut commands: Commands) {
    commands
        .spawn((
            Hud,
            Node {
                width: percent(100),
                height: percent(100),
                position_type: PositionType::Absolute,
                ..default()
            },
            Visibility::Hidden,
        ))
        .with_children(|p| {
            // The box, with its distance above and health bar below.
            p.spawn((
                TargetBox,
                Node { border: UiRect::all(px(2)), ..hidden_abs() },
                BorderColor::all(RED),
                Visibility::Hidden,
            ))
            .with_children(|b| {
                b.spawn((
                    TargetBoxLabel,
                    Node {
                        width: px(LABEL_W),
                        left: percent(50),
                        margin: UiRect::left(px(-LABEL_W / 2.0)),
                        bottom: percent(100),
                        ..hidden_abs()
                    },
                    label_text(),
                ));
                b.spawn((
                    TargetHealth,
                    Node {
                        width: percent(100),
                        height: px(BAR_H),
                        top: percent(100),
                        margin: UiRect::top(px(4)),
                        border: UiRect::all(px(1)),
                        ..hidden_abs()
                    },
                    BorderColor::all(RED),
                    BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.5)),
                    Visibility::Hidden,
                ))
                .with_child((
                    TargetHealthFill,
                    Node { height: percent(100), width: percent(100), ..default() },
                    BackgroundColor(RED),
                ));
            });

            // Off-screen: a chevron at the edge, and the distance next to it.
            p.spawn((
                EdgeArrow,
                Node {
                    width: px(ARROW),
                    height: px(ARROW),
                    border: UiRect { top: px(5), right: px(5), ..default() },
                    ..hidden_abs()
                },
                BorderColor::all(RED),
                UiTransform::IDENTITY,
                Visibility::Hidden,
            ));
            p.spawn((
                EdgeLabel,
                Node { width: px(LABEL_W), height: px(LABEL_H), ..hidden_abs() },
                label_text(),
                Visibility::Hidden,
            ));
        });
}

pub fn format_distance(metres: f64) -> String {
    if metres >= 1000.0 { format!("{:.1} km", metres / 1000.0) } else { format!("{metres:.0} m") }
}

/// Where the edge arrow goes: the point where a ray from the screen centre in
/// direction `dir` (screen pixels, y down) meets the screen rectangle shrunk
/// by `margin`.
pub fn edge_point(size: Vec2, dir: Vec2, margin: f32) -> Vec2 {
    let half = (size / 2.0 - Vec2::splat(margin)).max(Vec2::ZERO);
    let dir = dir.try_normalize().unwrap_or(Vec2::Y);
    let tx = if dir.x.abs() > 1e-6 { half.x / dir.x.abs() } else { f32::INFINITY };
    let ty = if dir.y.abs() > 1e-6 { half.y / dir.y.abs() } else { f32::INFINITY };
    size / 2.0 + dir * tx.min(ty)
}

/// Where the target appears to the camera.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Sighting {
    /// In view: centre in screen pixels and half the box size.
    OnScreen { centre: Vec2, half: f32 },
    /// Out of view: unit direction from the screen centre (pixels, y down).
    OffScreen { dir: Vec2 },
}

/// Project a target at `to` (camera-relative, world axes) through a camera
/// with rotation `cam_rot`, projection `clip_from_view` and a viewport `size`.
pub fn sight(to: DVec3, radius: f64, cam_rot: DQuat, clip_from_view: Mat4, size: Vec2) -> Sighting {
    // View space: the camera looks down -Z, +Y is up.
    let view = (cam_rot.inverse() * to).as_vec3();
    let mut dir = Vec2::new(view.x, -view.y);
    if dir.length_squared() < 1e-6 {
        dir = Vec2::Y;
    }
    let dir = dir.normalize();
    if view.z >= -0.1 {
        return Sighting::OffScreen { dir };
    }
    let ndc = clip_from_view.project_point3(view);
    let centre = Vec2::new((ndc.x + 1.0) / 2.0 * size.x, (1.0 - ndc.y) / 2.0 * size.y);
    let inside = centre.x >= 0.0 && centre.x <= size.x && centre.y >= 0.0 && centre.y <= size.y;
    if !inside {
        return Sighting::OffScreen { dir };
    }
    // Pixels per metre at that depth, from the vertical focal length.
    let focal = clip_from_view.y_axis.y * size.y / 2.0;
    let half = (radius as f32 * focal / -view.z).clamp(MIN_BOX / 2.0, size.y / 2.0);
    Sighting::OnScreen { centre, half }
}

fn set_vis(v: &mut Visibility, show: bool) {
    let want = if show { Visibility::Inherited } else { Visibility::Hidden };
    if *v != want {
        *v = want;
    }
}

/// This frame's view of the target, shared by the box and the edge arrow.
#[derive(Resource, Default)]
struct Seen(Option<SeenTarget>);

struct SeenTarget {
    sighting: Sighting,
    size: Vec2,
    distance: String,
    health: Option<f64>,
}

fn look(
    net: Res<Net>,
    cam: Query<(&Camera, &WorldPos, &Transform), With<ChaseCamera>>,
    mut seen: ResMut<Seen>,
) {
    seen.0 = (|| {
        net.local_ship()?;
        let (camera, pos, transform) = cam.single().ok()?;
        let size = camera.logical_viewport_size()?;
        let target = Objective::of(&net);
        let to = target.position - pos.0;
        let rot = transform.rotation.as_dquat();
        Some(SeenTarget {
            sighting: sight(to, target.radius, rot, camera.clip_from_view(), size),
            size,
            distance: format_distance(to.length()),
            health: target.health,
        })
    })();
}

fn set_text(text: &mut Text, value: &str) {
    if text.0 != value {
        text.0 = value.to_string();
    }
}

fn draw_box(
    seen: Res<Seen>,
    mut boxes: Query<(&mut Node, &mut Visibility), With<TargetBox>>,
    mut label: Query<&mut Text, With<TargetBoxLabel>>,
    mut health: Query<&mut Visibility, (With<TargetHealth>, Without<TargetBox>)>,
    mut fill: Query<
        (&mut Node, &mut BackgroundColor),
        (With<TargetHealthFill>, Without<TargetBox>),
    >,
) {
    let (Ok((mut bx, mut vis)), Ok(mut text), Ok(mut hp_vis), Ok((mut hp, mut hp_colour))) =
        (boxes.single_mut(), label.single_mut(), health.single_mut(), fill.single_mut())
    else {
        return;
    };
    let Some(SeenTarget {
        sighting: Sighting::OnScreen { centre, half }, distance, health, ..
    }) = &seen.0
    else {
        set_vis(&mut vis, false);
        return;
    };
    set_vis(&mut vis, true);
    bx.left = px(centre.x - half);
    bx.top = px(centre.y - half);
    bx.width = px(half * 2.0);
    bx.height = px(half * 2.0);
    set_text(&mut text, distance);
    set_vis(&mut hp_vis, health.is_some());
    if let Some(h) = health {
        let h = h.clamp(0.0, 1.0) as f32;
        hp.width = percent(h * 100.0);
        // Green when healthy, through yellow to red.
        hp_colour.0 = Color::srgb((2.0 * (1.0 - h)).min(1.0), (2.0 * h).min(1.0), 0.1);
    }
}

fn draw_edge_arrow(
    seen: Res<Seen>,
    mut arrow: Query<(&mut Node, &mut UiTransform, &mut Visibility), With<EdgeArrow>>,
    mut label: Query<
        (&mut Node, &mut Text, &mut Visibility),
        (With<EdgeLabel>, Without<EdgeArrow>),
    >,
) {
    let (Ok((mut ar, mut turn, mut ar_vis)), Ok((mut lb, mut text, mut lb_vis))) =
        (arrow.single_mut(), label.single_mut())
    else {
        return;
    };
    let Some(SeenTarget { sighting: Sighting::OffScreen { dir }, size, distance, .. }) = &seen.0
    else {
        set_vis(&mut ar_vis, false);
        set_vis(&mut lb_vis, false);
        return;
    };
    set_vis(&mut ar_vis, true);
    set_vis(&mut lb_vis, true);
    let tip = edge_point(*size, *dir, EDGE_MARGIN);
    ar.left = px(tip.x - ARROW / 2.0);
    ar.top = px(tip.y - ARROW / 2.0);
    // The chevron's corner points up-right (-45 deg on screen) before turning;
    // UI rotation is clockwise on screen.
    turn.rotation = Rot2::radians(dir.y.atan2(dir.x) + std::f32::consts::FRAC_PI_4);
    // The distance sits just inside the arrow, towards the centre.
    let at = tip - *dir * (ARROW + LABEL_H);
    lb.left = px(at.x - LABEL_W / 2.0);
    lb.top = px(at.y - LABEL_H / 2.0);
    set_text(&mut text, distance);
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: Vec2 = Vec2::new(1600.0, 900.0);

    fn proj() -> Mat4 {
        use bevy::camera::CameraProjection;
        PerspectiveProjection {
            fov: 70f32.to_radians(),
            aspect_ratio: SIZE.x / SIZE.y,
            ..default()
        }
        .get_clip_from_view()
    }

    #[test]
    fn edge_point_hits_the_right_side() {
        let p = edge_point(SIZE, Vec2::X, 10.0);
        assert_eq!(p, Vec2::new(1590.0, 450.0));
        let p = edge_point(SIZE, Vec2::NEG_Y, 10.0);
        assert_eq!(p, Vec2::new(800.0, 10.0));
        let p = edge_point(SIZE, Vec2::new(1.0, 1.0), 0.0);
        assert!((p.y - 900.0).abs() < 1e-3 && p.x < 1600.0);
    }

    #[test]
    fn target_ahead_is_boxed_at_the_centre() {
        let s = sight(DVec3::new(0.0, 0.0, -500.0), 10.0, DQuat::IDENTITY, proj(), SIZE);
        let Sighting::OnScreen { centre, half } = s else { panic!("{s:?}") };
        assert!(centre.distance(SIZE / 2.0) < 1e-2);
        assert!(half >= MIN_BOX / 2.0);
    }

    #[test]
    fn closer_targets_get_bigger_boxes() {
        let half =
            |d: f64| match sight(DVec3::new(0.0, 0.0, -d), 20.0, DQuat::IDENTITY, proj(), SIZE) {
                Sighting::OnScreen { half, .. } => half,
                s => panic!("{s:?}"),
            };
        assert!(half(50.0) > half(200.0));
    }

    #[test]
    fn target_behind_and_left_points_left() {
        let s = sight(DVec3::new(-100.0, 0.0, 300.0), 10.0, DQuat::IDENTITY, proj(), SIZE);
        let Sighting::OffScreen { dir } = s else { panic!("{s:?}") };
        assert!(dir.x < -0.99);
    }

    #[test]
    fn target_above_the_view_points_up() {
        let s = sight(DVec3::new(0.0, 1000.0, -100.0), 10.0, DQuat::IDENTITY, proj(), SIZE);
        let Sighting::OffScreen { dir } = s else { panic!("{s:?}") };
        assert!(dir.y < -0.99);
    }

    #[test]
    fn camera_turned_right_sees_target_on_the_left() {
        // Yaw the camera 30 deg to the right (clockwise seen from above).
        let rot = DQuat::from_rotation_y(-30f64.to_radians());
        let s = sight(DVec3::new(0.0, 0.0, -500.0), 10.0, rot, proj(), SIZE);
        let Sighting::OnScreen { centre, .. } = s else { panic!("{s:?}") };
        assert!(centre.x < SIZE.x / 2.0 - 100.0);
    }

    #[test]
    fn distances_read_well() {
        assert_eq!(format_distance(42.4), "42 m");
        assert_eq!(format_distance(2345.0), "2.3 km");
    }
}
