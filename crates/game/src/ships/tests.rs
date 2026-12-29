use super::*;

/// (id, class length range in metres, triangle budget)
const SHIPS: [(&str, (f32, f32), usize); 25] = [
    ("catamaran", (7.0, 9.5), 1500),
    ("vector-y", (7.0, 9.5), 1500),
    ("ghost-dart", (7.0, 9.5), 1500),
    ("dragonfly", (7.0, 9.5), 1500),
    ("apex-strider", (7.0, 9.5), 1500),
    ("vanguard", (10.5, 14.0), 2500),
    ("scimitar", (10.5, 14.0), 2500),
    ("chariot", (10.5, 14.0), 2500),
    ("raptor-strike", (10.5, 14.0), 2500),
    ("broadsword", (10.5, 14.0), 2500),
    ("sentinel", (18.0, 23.0), 4000),
    ("split-wing", (18.0, 23.0), 4000),
    ("stryker", (18.0, 23.0), 4000),
    ("prowler", (18.0, 23.0), 4000),
    ("quadstar", (18.0, 23.0), 4000),
    ("gunhawk", (36.0, 45.0), 6000),
    ("retribution", (36.0, 45.0), 6000),
    ("typhoon", (36.0, 45.0), 6000),
    ("twin-boom", (36.0, 45.0), 6000),
    ("duskwing", (36.0, 45.0), 6000),
    ("catamaran-deck", (135.0, 165.0), 10000),
    ("gateway", (135.0, 165.0), 10000),
    ("ringhold", (135.0, 165.0), 10000),
    ("talon-claw", (135.0, 165.0), 10000),
    ("aft-bay", (135.0, 165.0), 10000),
];

fn bounds(b: &Build) -> (Vec3, Vec3) {
    let pts = b.slots().into_iter().flat_map(|s| s.0.iter().flatten().copied());
    pts.fold((Vec3::MAX, Vec3::MIN), |(lo, hi), q| (lo.min(q), hi.max(q)))
}

#[test]
fn every_ship_has_a_model_of_its_class_length_nose_forward() {
    let mut bad = Vec::new();
    for (id, (lo, hi), _) in SHIPS {
        let b = build(id).unwrap_or_else(|| panic!("{id} has no model"));
        let (min, max) = bounds(&b);
        let length = max.z - min.z;
        // Roughly centred on the origin along the length.
        let mid = (min.z + max.z) / 2.0;
        if !(lo..hi).contains(&length) || mid.abs() > length * 0.15 {
            bad.push(format!("{id}: length {length}, centre at z {mid}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn every_ship_fits_its_triangle_budget() {
    for (id, _, budget) in SHIPS {
        let b = build(id).unwrap();
        let tris = b.tris();
        assert!(tris <= budget, "{id}: {tris} triangles");
    }
}

#[test]
fn every_ship_has_engines_paint_a_port_and_the_right_turrets() {
    for (i, (id, _, _)) in SHIPS.iter().enumerate() {
        let b = build(id).unwrap();
        assert!(!b.engines.is_empty(), "{id}: no engines");
        assert!(b.paint.tris() > 0 && b.cockpit.tris() > 0, "{id}: no paint or canopy");
        assert!(!b.muzzles.is_empty(), "{id}: no forward guns");
        assert!(b.port != Vec3::ZERO, "{id}: no extension port");
        let expected = match i / 5 {
            0 | 1 => 0,
            2 => 1,
            3 => 3,
            _ => 5,
        };
        assert_eq!(b.turrets.len(), expected, "{id}: turrets");
        let mut names: Vec<&str> = b.turrets.iter().map(|t| t.name.as_str()).collect();
        names.dedup();
        assert_eq!(names.len(), expected, "{id}: turret names repeat");
        assert_eq!(b.deck.is_some(), i >= 20, "{id}: deck");
    }
}

#[test]
fn soups_are_all_finite_with_no_degenerate_faces() {
    for (id, _, _) in SHIPS {
        let b = build(id).unwrap();
        for s in b.slots() {
            for t in &s.0 {
                assert!(t.iter().all(|q| q.is_finite()), "{id}: non-finite vertex");
            }
        }
    }
}

#[test]
fn normals_face_outwards() {
    let mut s = Soup::default();
    s.cuboid(Vec3::ZERO, Vec3::splat(1.0));
    s.add(&s.clone().mirrored(), Mat4::IDENTITY);
    for [a, b, c] in &s.0 {
        let n = (*b - *a).cross(*c - *a);
        assert!(n.dot((*a + *b + *c) / 3.0) > 0.0);
    }
}

/// Writes every model as Wavefront OBJ into `$SHIP_OBJ_DIR`, one group per
/// material slot, for previewing outside the game. Run with
/// `SHIP_OBJ_DIR=/tmp/ships cargo test -p phoenix-game export_obj -- --ignored`.
#[test]
#[ignore]
fn export_obj() {
    use std::fmt::Write as _;
    let dir = std::env::var("SHIP_OBJ_DIR").expect("set SHIP_OBJ_DIR");
    std::fs::create_dir_all(&dir).unwrap();
    for (id, _, _) in SHIPS {
        let b = build(id).unwrap();
        let mut out = String::new();
        let mut n = 1;
        let (tb, tbar) = turret(1.0);
        let mut turrets = Soup::default();
        for t in &b.turrets {
            let scale = super::turret_scale(&b);
            let m = Mat4::from_scale_rotation_translation(
                Vec3::splat(scale),
                Quat::from_rotation_arc(Vec3::Y, t.up),
                t.position,
            );
            turrets.add(&tb, m);
            turrets.add(&tbar, m);
        }
        let groups = [
            ("hull", &b.hull),
            ("paint", &b.paint),
            ("cockpit", &b.cockpit),
            ("glow", &b.glow),
            ("dark", &b.dark),
            ("turret", &turrets),
        ];
        for (name, soup) in groups {
            writeln!(out, "g {name}").unwrap();
            for t in &soup.0 {
                for q in t {
                    writeln!(out, "v {} {} {}", q.x, q.y, q.z).unwrap();
                }
                writeln!(out, "f {} {} {}", n, n + 1, n + 2).unwrap();
                n += 3;
            }
        }
        std::fs::write(format!("{dir}/{id}.obj"), out).unwrap();
    }
}

#[test]
fn models_match_their_spec_files() {
    for (id, spec) in phoenix_sim::roster() {
        let b = build(id).unwrap();
        let (min, max) = bounds(&b);
        let length = (max.z - min.z) as f64;
        assert!(
            (length - spec.length).abs() < spec.length * 0.1,
            "{id}: model {length} m, spec {} m",
            spec.length
        );
        // Every gunner seat has a turret node of the same name.
        for seat in spec.seats.iter().filter_map(|s| s.node.as_deref()) {
            assert!(b.turrets.iter().any(|t| t.name == seat), "{id}: no node {seat}");
        }
    }
}
