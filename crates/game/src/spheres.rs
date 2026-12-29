//! The two instrument spheres in the bottom corners.
//!
//! - **Left, thrust sphere**: the engines' thrust as a vector split into
//!   its x, y and z parts on fixed axes (x across, y up, z into the screen
//!   on a diagonal), gravity for comparison, a small wireframe of the ship in
//!   its current attitude, and a red glow on the side the ship was hit from.
//! - **Right, sonar sphere**: the ship at the centre, with ground, wall,
//!   ceiling and water echoes and other ships (and later projectiles) within
//!   sonar range. What the sonar can sense is decided by `sim::sonar`.
//!
//! Both spheres share one frame: level with the horizon and turned with the
//! ship's heading, so "into the screen" is where the ship is going and "up"
//! is always up. Pitch and roll show on the little ship; a tick marks north.
//!
//! Each sphere is drawn with gizmos on its own render layer, seen by a small
//! camera whose viewport sits in the corner over a round UI backdrop.

use bevy::camera::Viewport;
use bevy::camera::visibility::RenderLayers;
use bevy::math::{DQuat, DVec3};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use phoenix_sim::flight_model::{G, MazeGeometry};
use phoenix_sim::sonar::{self, ContactKind, SonarObject, SonarScan, Surface};
use phoenix_sim::{TerrainGround, terrain_gen::Terrain};

use crate::net::Net;
use crate::state::AppState;
use crate::toon;

/// Gizmos drawn only by the sphere cameras.
#[derive(Default, Reflect, GizmoConfigGroup)]
pub struct SphereGizmos;

const LAYER: usize = 7;
/// Where each sphere lives in instrument space, far from each other so each
/// camera sees only its own.
const THRUST_CENTRE: Vec3 = Vec3::new(-1000.0, -1000.0, 0.0);
const SONAR_CENTRE: Vec3 = Vec3::new(1000.0, -1000.0, 0.0);
/// Camera offset from a sphere's centre: behind, to the right and above, so
/// forward (into the screen) still shows as a slanted line.
const EYE: Vec3 = Vec3::new(1.7, 1.5, 2.5);
/// Logical pixels between a sphere and the window edge.
const MARGIN: f32 = 16.0;
/// Seconds a hit glows for.
const HIT_GLOW: f32 = 1.5;
/// Seconds between sonar scans.
const SCAN_INTERVAL: f32 = 1.0 / 10.0;

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum Side {
    Thrust,
    Sonar,
}

#[derive(Component)]
struct SphereCamera(Side);

#[derive(Component)]
struct SpheresUi;

#[derive(Component)]
struct Backdrop(Side);

#[derive(Component)]
struct Label(Side);

#[derive(Resource, Default)]
struct Sonar {
    scan: SonarScan,
    since: f32,
}

pub struct SpheresPlugin;

impl Plugin for SpheresPlugin {
    fn build(&self, app: &mut App) {
        app.init_gizmo_group::<SphereGizmos>()
            .init_resource::<Sonar>()
            .add_systems(Startup, setup)
            .add_systems(
                Update,
                (layout, age_hits, scan_sonar, (draw_thrust, draw_sonar, update_labels)).chain(),
            );
    }
}

fn setup(mut commands: Commands, mut store: ResMut<GizmoConfigStore>) {
    let (config, _) = store.config_mut::<SphereGizmos>();
    config.render_layers = RenderLayers::layer(LAYER);
    config.line.width = 2.0;

    for (side, centre, order) in [(Side::Thrust, THRUST_CENTRE, 1), (Side::Sonar, SONAR_CENTRE, 2)]
    {
        commands.spawn((
            SphereCamera(side),
            Camera3d::default(),
            Camera {
                order,
                is_active: false,
                // Draw over the world, inside the round backdrop.
                clear_color: ClearColorConfig::None,
                ..default()
            },
            Projection::Perspective(PerspectiveProjection { fov: 40f32.to_radians(), ..default() }),
            Transform::from_translation(centre + EYE).looking_at(centre, Vec3::Y),
            RenderLayers::layer(LAYER),
            // Must match the main camera: cameras on one window share a depth
            // buffer, and WebGL2 can't read a multisampled one.
            Msaa::Off,
        ));
    }

    let font = TextFont::from_font_size(14.0);
    commands
        .spawn((
            SpheresUi,
            Node {
                width: percent(100),
                height: percent(100),
                position_type: PositionType::Absolute,
                ..default()
            },
            Visibility::Hidden,
        ))
        .with_children(|p| {
            for side in [Side::Thrust, Side::Sonar] {
                p.spawn((
                    Backdrop(side),
                    Node {
                        position_type: PositionType::Absolute,
                        bottom: px(MARGIN),
                        border_radius: BorderRadius::MAX,
                        border: UiRect::all(px(toon::PANEL_BORDER + 1.0)),
                        ..default()
                    },
                    // Dark glass, so the instrument lines stay readable,
                    // framed in the HUD colours.
                    BackgroundColor(toon::INK.with_alpha(0.85)),
                    BorderColor::all(match side {
                        Side::Thrust => toon::palette::BLUE,
                        Side::Sonar => toon::palette::MINT,
                    }),
                ));
                p.spawn((
                    Label(side),
                    Text::new(""),
                    font.clone(),
                    TextColor(toon::INK),
                    Node {
                        position_type: PositionType::Absolute,
                        padding: UiRect::axes(px(6), px(2)),
                        border: UiRect::all(px(2)),
                        border_radius: BorderRadius::all(px(4)),
                        ..default()
                    },
                    BackgroundColor(match side {
                        Side::Thrust => toon::palette::BLUE,
                        Side::Sonar => toon::palette::MINT,
                    }),
                    BorderColor::all(toon::INK),
                ));
            }
        });
}

/// Size the spheres to the window and place cameras and backdrops together.
fn layout(
    state: Res<State<AppState>>,
    window: Query<&Window, With<PrimaryWindow>>,
    mut cameras: Query<(&SphereCamera, &mut Camera)>,
    mut ui: Query<&mut Visibility, With<SpheresUi>>,
    mut backdrops: Query<(&Backdrop, &mut Node), Without<Label>>,
    mut labels: Query<(&Label, &mut Node), Without<Backdrop>>,
) {
    let Ok(window) = window.single() else { return };
    let flying = matches!(state.get(), AppState::Flying | AppState::Paused);
    let (w, h) = (window.width(), window.height());
    let size = (w.min(h) * 0.26).clamp(110.0, 230.0);
    // Leave room for both spheres and the label above them.
    let fits = w >= 2.0 * (size + MARGIN) + 40.0 && h >= size + 2.0 * MARGIN + 40.0;
    let visible = flying && fits;

    for mut v in &mut ui {
        let want = if visible { Visibility::Inherited } else { Visibility::Hidden };
        v.set_if_neq(want);
    }
    let sf = window.scale_factor();
    let phys = UVec2::new(window.physical_width(), window.physical_height());
    let side_px = (size * sf).round() as u32;
    let margin_px = (MARGIN * sf).round() as u32;
    for (cam, mut camera) in &mut cameras {
        camera.is_active = visible;
        if !visible || phys.x < side_px + margin_px || phys.y < side_px + margin_px {
            camera.is_active = false;
            continue;
        }
        let x = match cam.0 {
            Side::Thrust => margin_px,
            Side::Sonar => phys.x - margin_px - side_px,
        };
        let viewport = Viewport {
            physical_position: UVec2::new(x, phys.y - margin_px - side_px),
            physical_size: UVec2::splat(side_px),
            ..default()
        };
        if camera.viewport.as_ref().map(|v| (v.physical_position, v.physical_size))
            != Some((viewport.physical_position, viewport.physical_size))
        {
            camera.viewport = Some(viewport);
        }
    }
    for (b, mut node) in &mut backdrops {
        let (left, right) = match b.0 {
            Side::Thrust => (px(MARGIN), Val::Auto),
            Side::Sonar => (Val::Auto, px(MARGIN)),
        };
        if node.width != px(size) || node.left != left || node.right != right {
            node.width = px(size);
            node.height = px(size);
            node.left = left;
            node.right = right;
        }
    }
    for (l, mut node) in &mut labels {
        let (left, right) = match l.0 {
            Side::Thrust => (px(MARGIN), Val::Auto),
            Side::Sonar => (Val::Auto, px(MARGIN)),
        };
        let bottom = px(MARGIN + size + 4.0);
        if node.bottom != bottom || node.left != left || node.right != right {
            node.bottom = bottom;
            node.left = left;
            node.right = right;
        }
    }
}

fn age_hits(mut net: ResMut<Net>, time: Res<Time>) {
    let dt = time.delta_secs();
    if net.hits.is_empty() {
        return;
    }
    for hit in &mut net.hits {
        hit.age += dt;
    }
    net.hits.retain(|h| h.age < HIT_GLOW);
}

/// Run the sonar rule from `sim` a few times a second.
fn scan_sonar(net: Res<Net>, time: Res<Time>, mut sonar: ResMut<Sonar>) {
    sonar.since += time.delta_secs();
    if sonar.since < SCAN_INTERVAL {
        return;
    }
    sonar.since = 0.0;
    let Some(me) = net.local_ship() else {
        sonar.scan = SonarScan::default();
        return;
    };
    let own_id = me.curr.id;
    let terrain = Terrain::new(net.scenario.map.terrain);
    let others =
        net.tracks.values().filter(|t| t.curr.id != own_id && !t.curr.destroyed).map(|t| {
            SonarObject {
                kind: ContactKind::Ship,
                id: t.curr.id,
                position: DVec3::from_array(t.curr.position),
            }
        });
    sonar.scan = sonar::scan(
        &net.scenario.map,
        &TerrainGround(&terrain),
        DVec3::from_array(me.curr.position),
        sonar::range(&net.local_tuning()),
        others,
    );
}

/// The shared display frame: level, turned with the ship's heading.
struct Frame {
    /// World to display.
    inv: DQuat,
    ship: DQuat,
    position: DVec3,
}

impl Frame {
    fn of(net: &Net, alpha: f64) -> Option<Frame> {
        let me = net.local_ship()?;
        let ship = me.rotation(alpha);
        let fwd = ship * DVec3::NEG_Z;
        // Nose straight up or down: fall back on where the belly faces.
        let flat = DVec3::new(fwd.x, 0.0, fwd.z);
        let flat = if flat.length() > 0.2 {
            flat
        } else {
            let up = ship * DVec3::Y;
            -DVec3::new(up.x, 0.0, up.z) * fwd.y.signum()
        };
        let yaw = (-flat.x).atan2(-flat.z);
        Some(Frame {
            inv: DQuat::from_rotation_y(yaw).inverse(),
            ship,
            position: me.position(alpha),
        })
    }

    fn dir(&self, world: DVec3) -> Vec3 {
        (self.inv * world).as_vec3()
    }
}

fn alpha(time: &Time<Fixed>) -> f64 {
    time.overstep_fraction_f64().clamp(0.0, 1.0)
}

/// Rotation that turns a gizmo circle (in the XY plane) to face the camera.
fn facing() -> Quat {
    Quat::from_rotation_arc(Vec3::Z, EYE.normalize())
}

fn shell(g: &mut Gizmos<SphereGizmos>, c: Vec3, colour: Color) {
    let dim = colour.with_alpha(0.25);
    g.circle(Isometry3d::new(c, facing()), 1.0, colour).resolution(64);
    // The horizon.
    g.circle(Isometry3d::new(c, Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)), 1.0, dim)
        .resolution(64);
    // Vertical rings along and across the heading.
    g.circle(Isometry3d::new(c, Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)), 1.0, dim)
        .resolution(48);
}

fn north_tick(g: &mut Gizmos<SphereGizmos>, c: Vec3, frame: &Frame) {
    let n = frame.dir(DVec3::NEG_Z);
    let n = Vec3::new(n.x, 0.0, n.z).normalize_or_zero();
    let white = Color::srgba(1.0, 1.0, 1.0, 0.8);
    g.line(c + n * 0.9, c + n * 1.1, white);
    // A little "N", in the plane facing the camera.
    let right = facing() * Vec3::X * 0.07;
    let up = facing() * Vec3::Y * 0.09;
    let at = c + n * 1.22;
    g.linestrip([at - right - up, at - right + up, at + right - up, at + right + up], white);
}

const AXIS_X: Color = Color::srgb(1.0, 0.3, 0.3);
const AXIS_Y: Color = Color::srgb(0.3, 1.0, 0.4);
const AXIS_Z: Color = Color::srgb(0.35, 0.6, 1.0);
/// How long the depth axis is drawn, against the other two. Like an oblique
/// drawing, depth is shortened so it reads as going into the screen.
const DEPTH_SCALE: f32 = 0.6;

/// The thrust sphere's axes, drawn on the plane through its centre that
/// faces the camera: x exactly across the screen, y exactly up, and z (into
/// the screen) on a fixed diagonal up and to the right. They don't move with
/// the camera's slant, so a part never looks like another axis.
struct ThrustAxes {
    centre: Vec3,
    right: Vec3,
    up: Vec3,
    depth: Vec3,
}

impl ThrustAxes {
    fn new(centre: Vec3) -> Self {
        // The sphere camera's own right and up (as `looking_at` builds
        // them), so the axes are level and upright on screen.
        let back = EYE.normalize();
        let right = Vec3::Y.cross(back).normalize();
        let up = back.cross(right);
        let depth = (right + up).normalize() * DEPTH_SCALE;
        ThrustAxes { centre, right, up, depth }
    }

    fn x(&self, v: f32) -> Vec3 {
        self.right * v
    }

    fn y(&self, v: f32) -> Vec3 {
        self.up * v
    }

    fn z(&self, v: f32) -> Vec3 {
        self.depth * v
    }

    /// Faint axis lines through the centre, with a letter at each positive
    /// end.
    fn guides(&self, g: &mut Gizmos<SphereGizmos>) {
        let c = self.centre;
        for (axis, colour) in [(self.right, AXIS_X), (self.up, AXIS_Y), (self.depth, AXIS_Z)] {
            g.line(c - axis * 0.9, c + axis * 0.9, colour.with_alpha(0.3));
        }
        let (r, u) = (self.right * 0.05, self.up * 0.065);
        let colour = |c: Color| c.with_alpha(0.8);
        // X, past the right end.
        let at = c + self.right * 1.0;
        g.line(at - r - u, at + r + u, colour(AXIS_X));
        g.line(at - r + u, at + r - u, colour(AXIS_X));
        // Y, above the top end.
        let at = c + self.up * 1.0;
        g.line(at - u * 0.2, at - u, colour(AXIS_Y));
        g.line(at - u * 0.2, at - r + u, colour(AXIS_Y));
        g.line(at - u * 0.2, at + r + u, colour(AXIS_Y));
        // Z, past the far end of the depth axis.
        let at = c + self.depth / DEPTH_SCALE * 0.72;
        g.linestrip([at - r + u, at + r + u, at - r - u, at + r - u], colour(AXIS_Z));
    }
}

fn draw_thrust(net: Res<Net>, time: Res<Time<Fixed>>, mut g: Gizmos<SphereGizmos>) {
    let Some(frame) = Frame::of(&net, alpha(&time)) else { return };
    let Some(me) = net.local_ship() else { return };
    let c = THRUST_CENTRE;
    shell(&mut g, c, Color::srgb(0.6, 0.85, 1.0));
    north_tick(&mut g, c, &frame);

    // The ship, small, in its attitude relative to the frame.
    let rot = (frame.inv * frame.ship).as_quat();
    let s = 0.5;
    let p = |v: Vec3| c + rot * (v * s);
    let (nose, tail) = (Vec3::new(0.0, 0.0, -0.9), Vec3::new(0.0, 0.0, 0.55));
    let (lw, rw) = (Vec3::new(-0.8, -0.05, 0.3), Vec3::new(0.8, -0.05, 0.3));
    let fin = Vec3::new(0.0, 0.35, 0.55);
    let hull = Color::srgb(1.0, 0.55, 0.25);
    g.linestrip([p(nose), p(lw), p(tail), p(rw), p(nose)], hull);
    g.line(p(nose), p(tail), hull);
    g.linestrip([p(tail), p(fin), p(Vec3::new(0.0, 0.0, 0.2))], Color::srgb(1.0, 0.9, 0.5));

    // Thrust and its parts, scaled so full thrust reaches the shell, drawn
    // flat on the screen so each axis always points the same way.
    let tuning = net.local_tuning();
    let full = tuning.thrust.max(tuning.brake) as f32 / 0.95;
    let t = frame.dir(DVec3::from_array(me.curr.thrust)) / full;
    // Forward is -z in the display frame; the axes use +z for forward.
    let t = Vec3::new(t.x, t.y, -t.z);
    let flat = ThrustAxes::new(c);
    flat.guides(&mut g);
    if t.length() > 1e-3 {
        let (x, y, z) = (flat.x(t.x), flat.y(t.y), flat.z(t.z));
        // Faint box from the parts to the real thrust, so the split reads.
        let guide = Color::srgba(1.0, 1.0, 1.0, 0.3);
        for (from, to) in [(x, x + z), (z, x + z), (x + z, x + y + z), (y, y + z), (z, y + z)] {
            g.line(c + from, c + to, guide);
        }
        for (part, colour) in [(x, AXIS_X), (y, AXIS_Y), (z, AXIS_Z)] {
            if part.length() > 0.02 {
                g.arrow(c, c + part, colour).with_tip_length(0.08);
            }
        }
        g.arrow(c, c + x + y + z, Color::WHITE).with_tip_length(0.12);
    }
    // Gravity, for comparison with the upward part.
    let gravity = (G * net.scenario.map.gravity) as f32 / full;
    if gravity > 0.0 {
        g.arrow(c, c + flat.y(-gravity), Color::srgba(0.7, 0.7, 0.7, 0.6)).with_tip_length(0.08);
    }

    // Hits glow red on the side they came from, fading out.
    for hit in &net.hits {
        let d = frame.dir(hit.from).normalize_or_zero();
        if d == Vec3::ZERO {
            continue;
        }
        let fade = 1.0 - hit.age / HIT_GLOW;
        let strength = (0.45 + hit.damage as f32 * 6.0).min(1.0) * fade;
        let rot = Quat::from_rotation_arc(Vec3::Z, d);
        for i in 0..9 {
            let angle = 0.04 + i as f32 * 0.06;
            let a = strength * (1.0 - i as f32 * 0.1);
            g.circle(
                Isometry3d::new(c + d * angle.cos(), rot),
                angle.sin(),
                Color::srgba(1.0, 0.1, 0.05, a),
            )
            .resolution(32);
        }
    }
}

fn draw_sonar(
    net: Res<Net>,
    time: Res<Time<Fixed>>,
    sonar: Res<Sonar>,
    mut g: Gizmos<SphereGizmos>,
    mut neighbours: Local<Option<Vec<Vec<usize>>>>,
) {
    let alpha = alpha(&time);
    let Some(frame) = Frame::of(&net, alpha) else { return };
    let c = SONAR_CENTRE;
    let range = sonar::range(&net.local_tuning());
    shell(&mut g, c, Color::srgb(0.5, 1.0, 0.7));
    north_tick(&mut g, c, &frame);
    // Range rings on the horizon plane at a third and two thirds.
    let level = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    for r in [1.0 / 3.0, 2.0 / 3.0] {
        g.circle(Isometry3d::new(c, level), r, Color::srgba(0.5, 1.0, 0.7, 0.15)).resolution(48);
    }
    // Our ship at the centre, nose and all.
    let nose = frame.dir(frame.ship * DVec3::NEG_Z) * 0.12;
    g.line(c - nose * 0.5, c + nose, Color::WHITE);

    // Echoes are kept in world space, so they stay put as we fly between
    // scans. Each echo is joined to the echoes of the neighbouring rays, so
    // surfaces read as a wire mesh rather than loose dots.
    // In a maze, each tunnel face the sonar touched is drawn as a square,
    // like the tunnels in the main view.
    if let Some(maze) = MazeGeometry::of(&net.scenario.map) {
        draw_tunnel_faces(&mut g, c, &frame, range, &maze, &sonar.scan.echoes);
    } else {
        let neighbours = neighbours.get_or_insert_with(sonar::ray_neighbours);
        let mut solid = vec![None; sonar::RAYS];
        let mut water = vec![None; sonar::RAYS];
        for echo in &sonar.scan.echoes {
            let d = frame.dir(echo.position - frame.position) / range as f32;
            let n = frame.dir(echo.normal);
            let slot = if echo.surface == Surface::Water { &mut water } else { &mut solid };
            slot[echo.ray] = Some((d, n, echo_colour(echo.surface, d.length(), n)));
        }
        // An edge longer than this (relative to its distance from the ship) spans
        // a drop or a gap between separate surfaces, and is left out.
        let spacing = (4.0 * std::f32::consts::PI / sonar::RAYS as f32).sqrt();
        for layer in [&solid, &water] {
            for (i, list) in neighbours.iter().enumerate() {
                let Some((a, na, ca)) = layer[i] else { continue };
                for &j in list {
                    let Some((b, nb, cb)) = layer[j] else { continue };
                    if a.length() > 1.0 || b.length() > 1.0 {
                        continue;
                    }
                    if a.distance(b) > spacing * 2.5 * a.length().max(b.length()) + 0.04 {
                        continue;
                    }
                    // Only join echoes on the same face: a tunnel wall and the
                    // floor, or a near wall and a far one, stay apart.
                    if !same_face(a, na, b, nb) {
                        continue;
                    }
                    g.line_gradient(c + a, c + b, ca, cb);
                }
            }
        }
    }

    // Contacts: the latest positions of whatever the last scan could see.
    for contact in &sonar.scan.contacts {
        let position = match contact.kind {
            ContactKind::Ship => match net.tracks.get(&contact.id) {
                Some(t) => t.position(alpha),
                None => continue,
            },
            ContactKind::Projectile => contact.position,
        };
        let d = frame.dir(position - frame.position) / range as f32;
        if d.length() > 1.0 {
            continue;
        }
        let (colour, size) = match contact.kind {
            ContactKind::Ship => (Color::srgb(1.0, 0.45, 0.2), 0.07),
            ContactKind::Projectile => (Color::srgb(1.0, 1.0, 0.3), 0.03),
        };
        g.circle(Isometry3d::new(c + d, facing()), size, colour).resolution(16);
        // A stalk to the horizon plane makes height above/below readable.
        let foot = Vec3::new(d.x, 0.0, d.z);
        g.line(c + d, c + foot, colour.with_alpha(0.5));
        g.circle(Isometry3d::new(c + foot, level), size * 0.5, colour.with_alpha(0.5))
            .resolution(12);
    }
}

/// Outline every rock face that an echo landed on, clipped to the sonar
/// range. Maze walls are flat squares on a grid, so this draws exactly what
/// is there instead of a mesh stretched between scattered echoes.
fn draw_tunnel_faces(
    g: &mut Gizmos<SphereGizmos>,
    c: Vec3,
    frame: &Frame,
    range: f64,
    maze: &MazeGeometry,
    echoes: &[sonar::Echo],
) {
    let s = maze.maze.cell_size;
    let mut faces: Vec<([i64; 3], usize, bool, Surface)> = Vec::new();
    for echo in echoes.iter().filter(|e| e.surface != Surface::Water) {
        let n = echo.normal;
        let Some(axis) = (0..3).find(|&i| n[i].abs() > 0.99) else { continue };
        // The rock cell just behind the echo owns the face.
        let cell = maze.cell(echo.position - n * 0.05);
        let face = (cell, axis, n[axis] > 0.0, echo.surface);
        if !faces.iter().any(|f| f.0 == face.0 && f.1 == face.1 && f.2 == face.2) {
            faces.push(face);
        }
    }
    for (cell, axis, positive, surface) in faces {
        let min = maze.origin + DVec3::new(cell[0] as f64, cell[1] as f64, cell[2] as f64) * s;
        let mut normal = DVec3::ZERO;
        normal[axis] = if positive { 1.0 } else { -1.0 };
        let mut base = min;
        if positive {
            base[axis] += s;
        }
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        let (mut du, mut dv) = (DVec3::ZERO, DVec3::ZERO);
        du[u] = s;
        dv[v] = s;
        let corners = [base, base + du, base + du + dv, base + dv];
        let n = frame.dir(normal);
        for k in 0..4 {
            let (a, b) = (corners[k], corners[(k + 1) % 4]);
            // Split each edge so the part outside the range can be dropped.
            const PARTS: usize = 8;
            for p in 0..PARTS {
                let pa = a.lerp(b, p as f64 / PARTS as f64);
                let pb = a.lerp(b, (p + 1) as f64 / PARTS as f64);
                let da = frame.dir(pa - frame.position) / range as f32;
                let db = frame.dir(pb - frame.position) / range as f32;
                if da.length() > 1.0 || db.length() > 1.0 {
                    continue;
                }
                g.line_gradient(
                    c + da,
                    c + db,
                    echo_colour(surface, da.length(), n),
                    echo_colour(surface, db.length(), n),
                );
            }
        }
    }
}

/// True when two echoes (positions and normals in the display frame) lie on
/// one face: facing the same way, and in roughly the same plane, which allows
/// for rolling terrain.
fn same_face(a: Vec3, na: Vec3, b: Vec3, nb: Vec3) -> bool {
    let off_plane = (b - a).dot(na).abs().max((a - b).dot(nb).abs());
    na.dot(nb) > 0.9 && off_plane < 0.25 * a.distance(b) + 0.01
}

/// Echo colour by surface, shaded by which way the face points (so floors,
/// walls and ceilings of a tunnel read apart) and fading towards the edge of
/// the range.
fn echo_colour(surface: Surface, distance: f32, normal: Vec3) -> Color {
    let fade = (1.15 - distance).clamp(0.25, 1.0);
    let light = Vec3::new(0.35, 1.0, 0.55).normalize();
    let shade = 0.55 + 0.45 * normal.dot(light).max(0.0);
    let (r, g, b, a) = match surface {
        Surface::Ground => (0.4, 1.0, 0.45, 0.9),
        Surface::Wall | Surface::Ceiling => (1.0, 0.75, 0.3, 0.95),
        Surface::Water => (0.3, 0.6, 1.0, 0.7),
    };
    Color::srgba(r * shade, g * shade, b * shade, a * fade)
}

fn update_labels(
    net: Res<Net>,
    time: Res<Time<Fixed>>,
    sonar: Res<Sonar>,
    mut labels: Query<(&Label, &mut Text)>,
) {
    let Some(frame) = Frame::of(&net, alpha(&time)) else { return };
    let Some(me) = net.local_ship() else { return };
    let t = frame.dir(DVec3::from_array(me.curr.thrust));
    let range = sonar::range(&net.local_tuning());
    let ships = sonar.scan.contacts.iter().filter(|c| c.kind == ContactKind::Ship).count();
    let nearest = sonar
        .scan
        .echoes
        .iter()
        .filter(|e| e.surface != Surface::Water)
        .map(|e| e.position.distance(frame.position))
        .fold(f64::INFINITY, f64::min);
    for (label, mut text) in &mut labels {
        let s = match label.0 {
            // Display x is right, y up and -z forward; show forward as +z.
            Side::Thrust => {
                format!("THRUST m/s2\nx {:+5.1}  y {:+5.1}  z {:+5.1}", t.x, t.y, -t.z)
            }
            Side::Sonar => {
                let near = if nearest.is_finite() {
                    format!("surface {nearest:.0} m")
                } else {
                    "clear".to_string()
                };
                format!("SONAR {range:.0} m\n{ships} ship(s)  {near}")
            }
        };
        if text.0 != s {
            text.0 = s;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn echoes_join_only_on_the_same_face() {
        // Two points on a floor.
        assert!(same_face(Vec3::new(0.0, -0.2, 0.0), Vec3::Y, Vec3::new(0.1, -0.2, 0.0), Vec3::Y));
        // Floor and wall meeting in a corner.
        assert!(!same_face(
            Vec3::new(0.2, -0.2, 0.0),
            Vec3::Y,
            Vec3::new(0.2, -0.1, 0.0),
            Vec3::NEG_X
        ));
        // Two parallel walls at different depths: same way, different planes.
        assert!(!same_face(
            Vec3::new(0.2, 0.0, 0.0),
            Vec3::NEG_X,
            Vec3::new(0.6, 0.0, 0.05),
            Vec3::NEG_X
        ));
    }
}
