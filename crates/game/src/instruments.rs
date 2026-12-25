//! In-world instruments, drawn by Rust: speed, height, fuel, shield, drift
//! and the way to the target.

use bevy::math::{DQuat, DVec3};
use bevy::prelude::*;
use phoenix_terrain_gen::Terrain;

use crate::net::Net;
use crate::state::AppState;
use crate::toon::{INK, PANEL_BORDER, PANEL_RADIUS, palette, panel};

/// Root of every HUD overlay; shown only while flying.
#[derive(Component)]
pub(crate) struct Hud;

#[derive(Component)]
struct HudReadout;

#[derive(Component)]
struct HudTarget;

pub struct InstrumentsPlugin;

impl Plugin for InstrumentsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_hud).add_systems(Update, (show_hud, update_hud));
    }
}

fn spawn_hud(mut commands: Commands) {
    let font = TextFont::from_font_size(18.0);
    commands
        .spawn((
            Hud,
            Node {
                width: percent(100),
                height: percent(100),
                position_type: PositionType::Absolute,
                justify_content: JustifyContent::SpaceBetween,
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(px(16)),
                ..default()
            },
            Visibility::Hidden,
        ))
        .with_children(|p| {
            p.spawn((
                HudReadout,
                Text::new(""),
                font.clone(),
                TextColor(INK),
                Node {
                    padding: UiRect::all(px(10)),
                    align_self: AlignSelf::FlexStart,
                    border: UiRect::all(px(PANEL_BORDER)),
                    border_radius: BorderRadius::all(px(PANEL_RADIUS)),
                    ..default()
                },
                panel(palette::YELLOW),
            ));
            p.spawn((
                HudTarget,
                Text::new(""),
                font,
                TextColor(Color::WHITE),
                Node {
                    padding: UiRect::all(px(10)),
                    align_self: AlignSelf::Center,
                    border: UiRect::all(px(PANEL_BORDER)),
                    border_radius: BorderRadius::all(px(PANEL_RADIUS)),
                    ..default()
                },
                panel(palette::PINK),
            ));
        });
}

fn show_hud(state: Res<State<AppState>>, mut hud: Query<&mut Visibility, With<Hud>>) {
    if !state.is_changed() {
        return;
    }
    let visible = matches!(state.get(), AppState::Flying | AppState::Paused);
    for mut v in &mut hud {
        *v = if visible { Visibility::Inherited } else { Visibility::Hidden };
    }
}

fn bar(fraction: f64) -> String {
    let filled = (fraction.clamp(0.0, 1.0) * 10.0).round() as usize;
    format!("[{}{}] {:>3.0}%", "#".repeat(filled), "-".repeat(10 - filled), fraction * 100.0)
}

fn update_hud(
    net: Res<Net>,
    mut readout: Query<&mut Text, (With<HudReadout>, Without<HudTarget>)>,
    mut target: Query<&mut Text, (With<HudTarget>, Without<HudReadout>)>,
) {
    let Some(track) = net.local_ship() else { return };
    let s = &track.curr;
    // Cheap to make, and always the loaded scenario's.
    let terrain = Terrain::new(net.scenario.map.terrain);
    let pos = DVec3::from_array(s.position);
    let vel = DVec3::from_array(s.velocity);
    let rot = DQuat::from_array(s.rotation);
    let ground = terrain.height_at(pos.x, pos.z);
    let tuning = phoenix_sim::flight_model::Tuning::default();

    let drift = if s.drifting {
        "DRIFTING".to_string()
    } else if s.drift_cooldown > 0.0 {
        format!("cooldown {:.1}s", s.drift_cooldown)
    } else {
        "ready".to_string()
    };
    let speed = vel.length();
    let warn = if speed > tuning.max_speed * tuning.jitter_start { "  !! OVERSPEED" } else { "" };
    let mut lines = vec![
        format!("SPEED  {:>5.0} m/s{warn}", speed),
        format!("CLIMB  {:>+5.0} m/s", vel.y),
        format!("HEIGHT {:>5.0} m", pos.y - ground),
        format!("FUEL   {}", bar(s.fuel)),
        format!("SHIELD {}", bar(s.health)),
        format!("DRIFT  {drift}"),
    ];
    if s.underwater {
        lines.push("UNDERWATER: acid!".into());
    }
    if s.fuel <= 0.0 {
        lines.push("TANK EMPTY".into());
    }
    // The ceiling and walls are hard; warn before the pilot meets them. In a
    // maze they are all around, all the time, so the warning would be noise.
    let size = net.scenario.map.size;
    let open_sky = net.scenario.map.maze.is_none();
    let to_ceiling = size[1] - pos.y;
    let to_wall = (size[0] / 2.0 - pos.x.abs()).min(size[2] / 2.0 - pos.z.abs());
    if open_sky && to_ceiling < 80.0 {
        lines.push(format!("CEILING {to_ceiling:.0} m"));
    }
    if open_sky && to_wall < 150.0 {
        lines.push(format!("WALL {to_wall:.0} m"));
    }
    if let Ok(mut t) = readout.single_mut() {
        t.0 = lines.join("\n");
    }

    // Bearing to target relative to the nose, in the horizontal plane.
    let to = net.target - pos;
    let fwd = rot * DVec3::NEG_Z;
    let flat_fwd = DVec3::new(fwd.x, 0.0, fwd.z).normalize_or_zero();
    let flat_to = DVec3::new(to.x, 0.0, to.z).normalize_or_zero();
    let angle = flat_fwd.x * flat_to.z - flat_fwd.z * flat_to.x; // sin of signed angle
    let deg = flat_fwd.dot(flat_to).clamp(-1.0, 1.0).acos().to_degrees();
    let side = if deg < 5.0 {
        "dead ahead".to_string()
    } else if angle > 0.0 {
        format!("{deg:.0} deg right >>")
    } else {
        format!("<< {deg:.0} deg left")
    };
    let height = if to.y > 15.0 {
        "climb"
    } else if to.y < -15.0 {
        "descend"
    } else {
        "level"
    };
    if let Ok(mut t) = target.single_mut() {
        t.0 = format!("TARGET {:.0} m   {side}   {height}", to.length());
    }
}
